use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use amml_hub::{Forwarder, LocalNode};
use amml_hub_protocol::{
    BodyEncoding, CallBody, CallFailure, CallReply, CallRequest, ControlGroup, ControlKind, ControlPress, ControlSpec,
    ControlState, ModCatalog, NodeCatalog, RouteMethod, RouteReply, RouteRequest, RouteSpec, ToolContent, ToolReply,
    ToolSpec,
};
use serde_json::{Value, json};

// A node that records each call and answers it with the name of the call as text. It can answer late or panic, and its
// catalog can change.
pub struct FakeNode {
    catalog: Mutex<NodeCatalog>,
    version: AtomicU64,
    states: Mutex<Vec<ControlState>>,
    state_version: AtomicU64,
    calls: Mutex<Vec<String>>,
    bodies: Mutex<Vec<Value>>,
    deadlines: Mutex<Vec<u64>>,
    received: Mutex<Vec<RouteRequest>>,
    presses: Mutex<Vec<(String, String, ControlPress)>>,
    reply: Option<RouteReply>,
    delay: Duration,
    panics: bool,
}

impl FakeNode {
    pub fn plain() -> Self {
        Self::build(Self::catalog(&["fake_ping"]), Duration::ZERO, false)
    }

    // each call takes `delay` before it answers
    pub fn slow(delay: Duration) -> Self {
        Self::build(Self::catalog(&["fake_ping"]), delay, false)
    }

    pub fn panicking() -> Self {
        Self::build(Self::catalog(&["fake_ping"]), Duration::ZERO, true)
    }

    pub fn with_tools(names: &[&str]) -> Self {
        Self::build(Self::catalog(names), Duration::ZERO, false)
    }

    // a node with the route `POST /echo` in mod `fake`: `timeout_ms` is the wait the hub gives it, `delay` how long it
    // takes to answer. It answers with the path and the body it got.
    pub fn with_route(timeout_ms: u64, delay: Duration) -> Self {
        Self::route_node("/echo", timeout_ms, delay, None)
    }

    // a node with the route `POST path` that answers each call with `reply`
    pub fn with_route_reply(path: &str, reply: RouteReply) -> Self {
        Self::route_node(path, 5_000, Duration::ZERO, Some(reply))
    }

    fn route_node(path: &str, timeout_ms: u64, delay: Duration, reply: Option<RouteReply>) -> Self {
        let route = RouteSpec {
            method: RouteMethod::Post,
            path: path.to_owned(),
            tag: "fake".to_owned(),
            operation_id: "fake_echo".to_owned(),
            summary: "Echo the body".to_owned(),
            timeout_ms,
            request_schema: Some(json!({"type": "object"})),
            response_schema: Some(json!({"type": "object"})),
        };
        let catalog = NodeCatalog {
            mods: vec![ModCatalog { module: "fake".to_owned(), tools: Vec::new(), routes: vec![route] }],
            controls: Vec::new(),
        };
        let mut node = Self::build(catalog, delay, false);
        node.reply = reply;
        node
    }

    pub fn with_catalog(catalog: NodeCatalog) -> Self {
        Self::build(catalog, Duration::ZERO, false)
    }

    // a catalog with one mod `fake` that has the tools `names`
    pub fn catalog(names: &[&str]) -> NodeCatalog {
        let tools = names
            .iter()
            .map(|name| ToolSpec {
                name: (*name).to_owned(),
                description: String::new(),
                input_schema: json!({"type": "object"}),
                default_timeout_ms: 5_000,
                max_timeout_ms: 10_000,
                timeout_field: None,
            })
            .collect();
        let routes: Vec<RouteSpec> = Vec::new();
        NodeCatalog { mods: vec![ModCatalog { module: "fake".to_owned(), tools, routes }], controls: Vec::new() }
    }

    // the mod `fake` with the controls `ids`, each of the given kind, and no tools
    pub fn controls(controls: &[(&str, ControlKind)]) -> NodeCatalog {
        let controls = controls.iter().map(|(id, kind)| Self::spec(id, *kind)).collect();
        let group = ControlGroup { mod_id: "fake".to_owned(), name: "Fake".to_owned(), icon_png: None, controls };
        NodeCatalog { mods: Vec::new(), controls: vec![group] }
    }

    pub fn spec(id: &str, kind: ControlKind) -> ControlSpec {
        ControlSpec {
            id: id.to_owned(),
            label: id.to_owned(),
            kind,
            icon: None,
            icon_on: None,
            accent: None,
            target: None,
        }
    }

    // each press the node got, in order: the module and name of the call, and its body
    pub fn presses(&self) -> Vec<(String, String, ControlPress)> {
        self.presses.lock().unwrap().clone()
    }

    // a tool call of `name` that is due `wait_ms` from now
    pub fn request(name: &str, wait_ms: u64) -> CallRequest {
        CallRequest {
            module: "fake".to_owned(),
            name: name.to_owned(),
            body: CallBody::Tool(json!({})),
            deadline_ms: Forwarder::now_ms() + wait_ms,
        }
    }

    // the text of a tool reply
    pub fn text(reply: &CallReply) -> String {
        match reply {
            CallReply::Tool(ToolReply { content, .. }) => content
                .iter()
                .filter_map(|block| match block {
                    ToolContent::Text { text } => Some(text.clone()),
                    ToolContent::Image { .. } => None,
                })
                .collect(),
            other => format!("{other:?}"),
        }
    }

    // swaps the catalog and moves the version
    pub fn change_catalog(&self, catalog: NodeCatalog) {
        *self.catalog.lock().unwrap() = catalog;
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    // one state of the mod `fake`: the control `control`, switched on, with `text`
    pub fn state(control: &str, text: &str) -> ControlState {
        ControlState {
            mod_id: "fake".to_owned(),
            control: control.to_owned(),
            on: true,
            text: Some(text.to_owned()),
            available: true,
        }
    }

    // swaps the control states and moves their version
    pub fn change_states(&self, states: Vec<ControlState>) {
        *self.states.lock().unwrap() = states;
        self.state_version.fetch_add(1, Ordering::SeqCst);
    }

    // each route request the node got, in order
    pub fn route_requests(&self) -> Vec<RouteRequest> {
        self.received.lock().unwrap().clone()
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    // the deadline each call carried, in order
    pub fn deadlines(&self) -> Vec<u64> {
        self.deadlines.lock().unwrap().clone()
    }

    // a node with the tools `fake_wait` (5 s by default, 10 s at most, the `wait_ms` argument sets the wait) and
    // `fake_long` (2000 s by default and at most)
    pub fn with_timeout_tools() -> Self {
        let tool = |name: &str, default_timeout_ms: u64, max_timeout_ms: u64, timeout_field: Option<&str>| ToolSpec {
            name: name.to_owned(),
            description: String::new(),
            input_schema: json!({"type": "object"}),
            default_timeout_ms,
            max_timeout_ms,
            timeout_field: timeout_field.map(str::to_owned),
        };
        let tools =
            vec![tool("fake_wait", 5_000, 10_000, Some("wait_ms")), tool("fake_long", 2_000_000, 2_000_000, None)];
        let catalog = NodeCatalog {
            mods: vec![ModCatalog { module: "fake".to_owned(), tools, routes: Vec::new() }],
            controls: Vec::new(),
        };
        Self::build(catalog, Duration::ZERO, false)
    }

    // the arguments of each tool call, in order
    pub fn bodies(&self) -> Vec<Value> {
        self.bodies.lock().unwrap().clone()
    }

    fn build(catalog: NodeCatalog, delay: Duration, panics: bool) -> Self {
        Self {
            catalog: Mutex::new(catalog),
            version: AtomicU64::new(1),
            states: Mutex::new(Vec::new()),
            state_version: AtomicU64::new(0),
            calls: Mutex::new(Vec::new()),
            bodies: Mutex::new(Vec::new()),
            deadlines: Mutex::new(Vec::new()),
            received: Mutex::new(Vec::new()),
            presses: Mutex::new(Vec::new()),
            reply: None,
            delay,
            panics,
        }
    }
}

impl LocalNode for FakeNode {
    fn catalog(&self) -> NodeCatalog {
        self.catalog.lock().unwrap().clone()
    }

    fn catalog_version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    fn control_states(&self) -> Vec<ControlState> {
        self.states.lock().unwrap().clone()
    }

    fn control_version(&self) -> u64 {
        self.state_version.load(Ordering::SeqCst)
    }

    fn call(&self, request: CallRequest) -> CallReply {
        assert!(!self.panics, "the fake node panics on purpose");
        self.calls.lock().unwrap().push(request.name.clone());
        self.deadlines.lock().unwrap().push(request.deadline_ms);
        if let CallBody::Tool(args) = &request.body {
            self.bodies.lock().unwrap().push(args.clone());
        }
        if let CallBody::Control(press) = &request.body {
            self.presses.lock().unwrap().push((request.module.clone(), request.name.clone(), press.clone()));
        }
        std::thread::sleep(self.delay);
        if let CallBody::Control(press) = &request.body {
            // the control `broken` is one the node does not take
            return match press.control.as_str() {
                "broken" => CallReply::Failed(CallFailure::NotFound),
                _ => CallReply::Done,
            };
        }
        if let CallBody::Route(route) = &request.body {
            self.received.lock().unwrap().push(route.clone());
            if let Some(reply) = &self.reply {
                return CallReply::Route(reply.clone());
            }
            return CallReply::Route(RouteReply {
                status: 200,
                content_type: "text/plain".to_owned(),
                body: format!("{} {}", route.path, route.body),
                body_encoding: BodyEncoding::Utf8,
            });
        }
        CallReply::Tool(ToolReply { content: vec![ToolContent::Text { text: request.name }], is_error: false })
    }
}
