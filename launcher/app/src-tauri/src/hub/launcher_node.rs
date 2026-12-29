use super::{InstanceControls, InstanceEntry, LaunchReply, LauncherPort};
use amml_hub::LocalNode;
use amml_hub_protocol::{
    BodyEncoding, CallBody, CallFailure, CallReply, CallRequest, ControlState, ModCatalog, NodeCatalog, RouteMethod,
    RouteReply, RouteSpec, ToolContent, ToolReply, ToolSpec,
};
use amml_launcher_bridge::BridgeError;
use amml_launcher_core::{LaunchState, LauncherError};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

// The launcher's module in the hub: it lists the instances and launches one, as tools, as routes and as controls.
pub struct LauncherNode<P: LauncherPort> {
    port: Arc<P>,
    controls: Arc<InstanceControls<P>>,
}

impl<P: LauncherPort> LauncherNode<P> {
    pub const MODULE: &'static str = "launcher";
    const INSTANCES_TOOL: &'static str = "launcher_instances";
    const LAUNCH_TOOL: &'static str = "launcher_launch";
    const INSTANCES_PATH: &'static str = "/instances";
    const LAUNCH_PATH: &'static str = "/instances/{name}/launch";
    const LAUNCH_WAIT_MS: u64 = 120_000;
    const LAUNCH_MAX_MS: u64 = 300_000;
    const LIST_WAIT_MS: u64 = 10_000;

    pub fn new(port: Arc<P>) -> LauncherNode<P> {
        let controls = InstanceControls::new_shared(Arc::clone(&port));
        LauncherNode { port, controls }
    }

    pub fn new_shared(port: Arc<P>) -> Arc<LauncherNode<P>> {
        Arc::new(Self::new(port))
    }

    fn entry_schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "hubId": {"type": "string"},
                "game": {"type": "string"},
                "ammlInstalled": {"type": "boolean"},
                "modCount": {"type": "integer"},
                "running": {"type": "boolean"}
            }
        })
    }

    fn launch_schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "hubId": {"type": "string"},
                "windowOpen": {"type": "boolean"}
            }
        })
    }

    // a name that could reach outside the instances folder is not an instance
    fn refuse_name(name: &str) -> Option<LauncherError> {
        let path_like = name.is_empty() || name.contains(['/', '\\']) || name.contains("..");
        path_like.then(|| LauncherError::NotAnInstance(PathBuf::from(name)))
    }

    fn launch(&self, name: &str) -> Result<LaunchReply, BridgeError> {
        if let Some(error) = Self::refuse_name(name) {
            return Err(BridgeError::Launcher(error));
        }
        let hub_id = self
            .port
            .instances()?
            .iter()
            .find(|view| view.name == name)
            .map(InstanceEntry::hub_id)
            .ok_or_else(|| BridgeError::Launcher(LauncherError::NotAnInstance(PathBuf::from(name))))?;
        let state = self.port.launch(name)?;
        Ok(LaunchReply::new(name, hub_id, matches!(state, LaunchState::Window { .. })))
    }

    fn entries(&self) -> Result<Vec<InstanceEntry>, BridgeError> {
        Ok(self.port.instances()?.iter().map(InstanceEntry::new).collect())
    }

    fn tool_text<T: Serialize>(result: Result<T, BridgeError>) -> CallReply {
        let (text, is_error) = match result {
            Ok(value) => (serde_json::to_string(&value).unwrap_or_default(), false),
            Err(error) => (Self::error_text(&error), true),
        };
        CallReply::Tool(ToolReply { content: vec![ToolContent::Text { text }], is_error })
    }

    fn error_text(error: &BridgeError) -> String {
        error.to_string()
    }

    fn route_json<T: Serialize>(result: Result<T, BridgeError>) -> CallReply {
        let (status, body) = match result {
            Ok(value) => (200, serde_json::to_string(&value).unwrap_or_default()),
            Err(error) => (
                Self::status(&error),
                json!({
                    "type": "about:blank",
                    "title": Self::title(&error),
                    "status": Self::status(&error),
                    "detail": Self::error_text(&error)
                })
                .to_string(),
            ),
        };
        let content_type = if status == 200 { "application/json" } else { "application/problem+json" };
        CallReply::Route(RouteReply {
            status,
            content_type: content_type.to_owned(),
            body,
            body_encoding: BodyEncoding::Utf8,
        })
    }

    fn status(error: &BridgeError) -> u16 {
        match error {
            BridgeError::Launcher(LauncherError::NotAnInstance(_)) => 404,
            BridgeError::Busy => 409,
            _ => 500,
        }
    }

    fn title(error: &BridgeError) -> &'static str {
        match error {
            BridgeError::Launcher(LauncherError::NotAnInstance(_)) => "Not an instance",
            BridgeError::Busy => "Launcher is busy",
            BridgeError::GameExited(_) => "The game ended at once",
            _ => "Launch failed",
        }
    }

    fn call_tool(&self, name: &str, arguments: &Value) -> CallReply {
        match name {
            Self::INSTANCES_TOOL => Self::tool_text(self.entries()),
            Self::LAUNCH_TOOL => match arguments.get("name").and_then(Value::as_str) {
                Some(instance) => Self::tool_text(self.launch(instance)),
                None => CallReply::Tool(ToolReply {
                    content: vec![ToolContent::Text { text: "name is needed: the name of an instance".to_owned() }],
                    is_error: true,
                }),
            },
            _ => CallReply::Failed(CallFailure::NotFound),
        }
    }

    // the instance name of `/instances/<name>/launch`; the segment may be percent-encoded
    fn launch_name(path: &str) -> Option<String> {
        let name = path.strip_prefix("/instances/")?.strip_suffix("/launch")?;
        Some(Self::decode(name))
    }

    fn decode(segment: &str) -> String {
        let bytes = segment.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while at < bytes.len() {
            let hex = bytes.get(at + 1..at + 3).and_then(|pair| std::str::from_utf8(pair).ok());
            match (bytes[at], hex.and_then(|pair| u8::from_str_radix(pair, 16).ok())) {
                (b'%', Some(value)) => {
                    out.push(value);
                    at += 3;
                }
                (byte, _) => {
                    out.push(byte);
                    at += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn call_route(&self, method: RouteMethod, path: &str) -> CallReply {
        match (method, path) {
            (RouteMethod::Get, Self::INSTANCES_PATH) => Self::route_json(self.entries()),
            (RouteMethod::Post, _) => match Self::launch_name(path) {
                Some(name) => Self::route_json(self.launch(&name)),
                None => CallReply::Failed(CallFailure::NotFound),
            },
            _ => CallReply::Failed(CallFailure::NotFound),
        }
    }
}

impl<P: LauncherPort> LocalNode for LauncherNode<P> {
    fn catalog(&self) -> NodeCatalog {
        let tools = vec![
            ToolSpec {
                name: Self::INSTANCES_TOOL.to_owned(),
                description: "List the game instances of the launcher. hubId is the id the game uses in the hub once it runs: find it in list_instances, and call its tools through call_tool."
                    .to_owned(),
                input_schema: json!({"type": "object", "properties": {}}),
                default_timeout_ms: Self::LIST_WAIT_MS,
                max_timeout_ms: Self::LIST_WAIT_MS,
                timeout_field: None,
            },
            ToolSpec {
                name: Self::LAUNCH_TOOL.to_owned(),
                description:
                    "Start a game instance and wait for its window. windowOpen is false when no window showed in time. The game's own tools are not listed at once: poll list_instances until the instance's hubId is listed, then call its tools through call_tool."
                        .to_owned(),
                input_schema: json!({
                    "type": "object",
                    "properties": {"name": {"type": "string", "description": "the name of the instance"}},
                    "required": ["name"]
                }),
                default_timeout_ms: Self::LAUNCH_WAIT_MS,
                max_timeout_ms: Self::LAUNCH_MAX_MS,
                timeout_field: None,
            },
        ];
        let route = |method, path: &str, id: &str, summary: &str, wait, response: Value| RouteSpec {
            method,
            path: path.to_owned(),
            tag: Self::MODULE.to_owned(),
            operation_id: id.to_owned(),
            summary: summary.to_owned(),
            timeout_ms: wait,
            request_schema: None,
            response_schema: Some(response),
        };
        let routes = vec![
            route(
                RouteMethod::Get,
                Self::INSTANCES_PATH,
                "launcher_instances",
                "List the game instances",
                Self::LIST_WAIT_MS,
                json!({"type": "array", "items": Self::entry_schema()}),
            ),
            route(
                RouteMethod::Post,
                Self::LAUNCH_PATH,
                "launcher_launch",
                "Start a game instance",
                Self::LAUNCH_WAIT_MS,
                Self::launch_schema(),
            ),
        ];
        NodeCatalog {
            mods: vec![ModCatalog { module: Self::MODULE.to_owned(), tools, routes }],
            controls: vec![self.controls.group(Self::MODULE)],
        }
    }

    // the tools and routes never change, so the version is that of the controls
    fn catalog_version(&self) -> u64 {
        self.controls.catalog_version()
    }

    fn control_states(&self) -> Vec<ControlState> {
        self.controls.states(Self::MODULE)
    }

    fn control_version(&self) -> u64 {
        self.controls.state_version()
    }

    fn call(&self, request: CallRequest) -> CallReply {
        if request.module != Self::MODULE {
            return CallReply::Failed(CallFailure::NotFound);
        }
        match request.body {
            CallBody::Tool(arguments) => self.call_tool(&request.name, &arguments),
            CallBody::Route(route) => self.call_route(route.method, &route.path),
            CallBody::Control(press) if press.mod_id == Self::MODULE => self.controls.press(&press.control),
            CallBody::Control(_) => CallReply::Failed(CallFailure::NotFound),
        }
    }
}
