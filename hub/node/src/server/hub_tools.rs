use std::sync::Arc;
use std::time::Duration;

use amml_hub_protocol::{CallBody, CallReply, CallRequest, CallTimeout, ToolSpec};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, Implementation, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerInfo, Tool,
};
use rmcp::service::{NotificationContext, RequestContext};
use rmcp::{RoleServer, ServerHandler};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::{InstancePick, ToolOffer, ToolOffers, ToolOutcome};
use crate::members::Forwarder;
use crate::node::InstanceId;

// The MCP handler of the hub. Its tool list is `list_instances` and the union of the tools of every instance, each
// with an `instance` argument. A call goes to the instance it names (or the only one that has the tool) and the
// `instance` argument is removed first. One handler serves one MCP session.
#[derive(Clone)]
pub struct HubTools {
    forwarder: Arc<Forwarder>,
    changes: watch::Receiver<Vec<String>>,
    stop: CancellationToken,
}

impl HubTools {
    pub const SERVER: &'static str = "amml-hub";
    pub const INSTANCE_ARG: &'static str = "instance";
    // how often a session without changes looks whether its client has gone
    const SESSION_CHECK: Duration = Duration::from_secs(5);

    // `changes` is a receiver of `ToolWatch::subscribe`; `stop` ends the session tasks
    pub fn new(forwarder: Arc<Forwarder>, changes: watch::Receiver<Vec<String>>, stop: CancellationToken) -> Self {
        Self { forwarder, changes, stop }
    }

    fn list_instances_tool() -> Tool {
        let schema: JsonObject = json!({ "type": "object", "properties": {} }).as_object().cloned().unwrap_or_default();
        Tool::new(
            ToolOffers::LIST_INSTANCES,
            "The running game instances the hub serves: id, process id, whether it is the hub, and each tool with its name, description and input schema.",
            Arc::new(schema),
        )
    }

    fn call_tool_tool() -> Tool {
        let schema: JsonObject = json!({
            "type": "object",
            "properties": {
                "instance": {
                    "type": "string",
                    "description": "The instance to run the tool on, or \"*\" for every instance that has it. Optional when only one instance has the tool."
                },
                "tool": { "type": "string", "description": "The name of the tool to run." },
                "arguments": { "type": "object", "description": "The arguments of that tool." }
            },
            "required": ["tool"]
        })
        .as_object()
        .cloned()
        .unwrap_or_default();
        Tool::new(
            ToolOffers::CALL_TOOL,
            "Runs a tool of an instance by name, as if it had been called directly. Use it for tools that \"list_instances\" shows but the tool list does not.",
            Arc::new(schema),
        )
    }

    // the input schema of a catalog tool with the `instance` property added
    fn with_instance(schema: &Value) -> Arc<JsonObject> {
        let mut schema = schema.as_object().cloned().unwrap_or_default();
        schema.entry("type").or_insert_with(|| json!("object"));
        let property = json!({
            "type": "string",
            "description": "The instance to run the tool on, or \"*\" for every instance that has it. Optional when only one instance has the tool."
        });
        let properties = schema.entry("properties").or_insert_with(|| json!({}));
        if let Some(properties) = properties.as_object_mut() {
            properties.insert(Self::INSTANCE_ARG.to_owned(), property);
        }
        Arc::new(schema)
    }

    fn list_instances(&self) -> rmcp::model::CallToolResult {
        let instances: Vec<Value> = self
            .forwarder
            .registry()
            .list()
            .into_iter()
            .map(|member| {
                let mut specs: Vec<&ToolSpec> =
                    member.catalog.mods.iter().flat_map(|module| module.tools.iter()).collect();
                specs.sort_by(|left, right| left.name.cmp(&right.name));
                let tools: Vec<Value> = specs
                    .into_iter()
                    .map(|spec| {
                        json!({ "name": spec.name, "description": spec.description, "inputSchema": spec.input_schema })
                    })
                    .collect();
                json!({ "id": member.id.as_str(), "pid": member.pid, "hub": member.local, "tools": tools })
            })
            .collect();
        rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text(Value::Array(instances).to_string())])
    }

    // runs the tool on each target at the same time; the replies come in the order of `targets`
    async fn run(&self, offers: &[ToolOffer], targets: &[InstanceId], args: Value) -> Vec<(InstanceId, CallReply)> {
        let mut running = JoinSet::new();
        for (position, target) in targets.iter().enumerate() {
            let Some(offer) = offers.iter().find(|offer| &offer.instance == target) else {
                continue;
            };
            let request = CallRequest {
                module: offer.module.clone(),
                name: offer.spec.name.clone(),
                body: CallBody::Tool(args.clone()),
                deadline_ms: CallTimeout::resolve(&offer.spec, &args, Forwarder::now_ms()),
            };
            let forwarder = Arc::clone(&self.forwarder);
            let target = target.clone();
            running.spawn(async move {
                let reply = forwarder.send(&target, request).await;
                (position, target, reply)
            });
        }
        let mut replies = Vec::with_capacity(targets.len());
        while let Some(done) = running.join_next().await {
            match done {
                Ok(reply) => replies.push(reply),
                Err(error) => curia::error!("a hub call task ended early", { error: error.to_string() }),
            }
        }
        replies.sort_by_key(|(position, _, _)| *position);
        replies.into_iter().map(|(_, target, reply)| (target, reply)).collect()
    }
    // runs the tool `name` with `args` as a direct call would: `list_instances`, or the catalog tool on the instance
    // that `args` names
    async fn route(&self, name: &str, mut args: JsonObject) -> Result<CallToolResponse, ErrorData> {
        if name == ToolOffers::LIST_INSTANCES {
            return Ok(self.list_instances().into());
        }
        let all = ToolOffers::from_registry(self.forwarder.registry());
        let offers = all.for_tool(name);
        if offers.is_empty() {
            if let Some(reason) = all.refusal(name) {
                return Ok(ToolOutcome::error(reason).into());
            }
            return Err(ErrorData::invalid_params(format!("unknown tool: {name}"), None));
        }
        let instance = match args.remove(Self::INSTANCE_ARG) {
            None | Some(Value::Null) => None,
            Some(Value::String(instance)) => Some(instance),
            Some(_) => return Ok(ToolOutcome::error("\"instance\" must be a string").into()),
        };
        let candidates: Vec<InstanceId> = offers.iter().map(|offer| offer.instance.clone()).collect();
        let targets = match InstancePick::resolve(instance.as_deref(), &candidates, true) {
            Ok(targets) => targets,
            Err(failure) => return Ok(ToolOutcome::error(ToolOutcome::reason(&failure)).into()),
        };
        let mut replies = self.run(&offers, &targets, Value::Object(args)).await;
        if instance.as_deref() == Some(InstancePick::ALL) {
            return Ok(ToolOutcome::all(replies).into());
        }
        match replies.pop() {
            Some((_, reply)) => Ok(ToolOutcome::single(reply).into()),
            None => Ok(ToolOutcome::error("the call did not run").into()),
        }
    }
}

impl ServerHandler for HubTools {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().enable_tool_list_changed().build())
            .with_server_info(Implementation::new(Self::SERVER, env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Tools of every running game instance. Name the instance with the \"instance\" argument when more \
                 than one instance has the tool; \"list_instances\" shows them.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let offers = ToolOffers::from_registry(self.forwarder.registry());
        let mut tools = vec![Self::list_instances_tool(), Self::call_tool_tool()];
        for spec in offers.specs() {
            tools.push(Tool::new(spec.name.clone(), spec.description.clone(), Self::with_instance(&spec.input_schema)));
        }
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name != ToolOffers::CALL_TOOL {
            return self.route(&request.name, request.arguments.unwrap_or_default()).await;
        }
        let mut outer = request.arguments.unwrap_or_default();
        let Some(Value::String(tool)) = outer.remove("tool") else {
            return Ok(ToolOutcome::error("\"tool\" must be the name of a tool").into());
        };
        if tool == ToolOffers::CALL_TOOL {
            return Ok(ToolOutcome::error("\"call_tool\" cannot run itself").into());
        }
        let mut args = match outer.remove("arguments") {
            None | Some(Value::Null) => JsonObject::new(),
            Some(Value::Object(args)) => args,
            Some(_) => return Ok(ToolOutcome::error("\"arguments\" must be an object").into()),
        };
        if let Some(instance) = outer.remove(Self::INSTANCE_ARG) {
            args.insert(Self::INSTANCE_ARG.to_owned(), instance);
        }
        self.route(&tool, args).await
    }

    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        let mut changes = self.changes.clone();
        let stop = self.stop.clone();
        let peer = context.peer;
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    changed = changes.changed() => {
                        if changed.is_err() || peer.notify_tool_list_changed().await.is_err() {
                            break;
                        }
                    }
                    _ = tokio::time::sleep(Self::SESSION_CHECK) => {
                        if peer.is_transport_closed() {
                            break;
                        }
                    }
                }
            }
        });
    }
}
