use super::fake_launcher_port::FakeLauncherPort;
use amml_hub::LocalNode;
use amml_hub_protocol::{
    BodyEncoding, CallBody, CallFailure, CallReply, CallRequest, RouteMethod, RouteReply, RouteRequest, ToolContent,
    ToolReply,
};
use amml_launcher_app_lib::hub::LauncherNode;
use amml_launcher_bridge::BridgeError;
use amml_launcher_core::LaunchState;
use serde_json::{Value, json};
use std::sync::Arc;

fn launcher(result: Result<LaunchState, BridgeError>) -> (LauncherNode<FakeLauncherPort>, Arc<FakeLauncherPort>) {
    let port = Arc::new(FakeLauncherPort::new(
        vec![
            FakeLauncherPort::view("Play", "C:\\x\\1.26.70.03-test", true),
            FakeLauncherPort::view("Other", "C:\\x\\other", false),
        ],
        result,
    ));
    (LauncherNode::new(Arc::clone(&port)), port)
}

fn tool(name: &str, args: Value) -> CallRequest {
    CallRequest { module: "launcher".to_owned(), name: name.to_owned(), body: CallBody::Tool(args), deadline_ms: 0 }
}

fn route(method: RouteMethod, path: &str) -> CallRequest {
    CallRequest {
        module: "launcher".to_owned(),
        name: String::new(),
        body: CallBody::Route(RouteRequest {
            method,
            path: path.to_owned(),
            query: String::new(),
            headers: Vec::new(),
            body: String::new(),
            body_encoding: BodyEncoding::Utf8,
        }),
        deadline_ms: 0,
    }
}

fn tool_json(reply: CallReply) -> (bool, Value) {
    let CallReply::Tool(ToolReply { content, is_error }) = reply else { panic!("not a tool reply: {reply:?}") };
    let ToolContent::Text { text } = &content[0] else { panic!("not text") };
    (is_error, serde_json::from_str(text).unwrap_or(Value::String(text.clone())))
}

fn route_reply(reply: CallReply) -> RouteReply {
    let CallReply::Route(route) = reply else { panic!("not a route reply: {reply:?}") };
    route
}

#[test]
fn catalog_has_two_tools_and_two_routes() {
    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let catalog = node.catalog();

    assert_eq!(catalog.mods.len(), 1);
    let module = &catalog.mods[0];
    assert_eq!(module.module, LauncherNode::<FakeLauncherPort>::MODULE);
    let tools: Vec<&str> = module.tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(tools, ["launcher_instances", "launcher_launch"]);
    let routes: Vec<(RouteMethod, &str)> = module.routes.iter().map(|r| (r.method, r.path.as_str())).collect();
    assert_eq!(routes, [(RouteMethod::Get, "/instances"), (RouteMethod::Post, "/instances/{name}/launch")]);
}

#[test]
fn instances_tool_lists_hub_ids() {
    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let (is_error, body) = tool_json(node.call(tool("launcher_instances", json!({}))));

    assert!(!is_error);
    assert_eq!(
        body[0],
        json!({"name": "Play", "hubId": "1.26.70.03-test", "game": "1.26.70.03", "ammlInstalled": true, "modCount": 3, "running": true})
    );
    assert_eq!(body[1]["hubId"], "other");
    assert_eq!(body[1]["running"], false);
}

#[test]
fn instances_route_lists_hub_ids() {
    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let reply = route_reply(node.call(route(RouteMethod::Get, "/instances")));

    assert_eq!(reply.status, 200);
    let body: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body[0]["hubId"], "1.26.70.03-test");
}

#[test]
fn launch_tool_reports_window_open() {
    let (node, port) = launcher(Ok(LaunchState::Window { pid: 1, seconds: 4 }));
    let (is_error, body) = tool_json(node.call(tool("launcher_launch", json!({"name": "Play"}))));
    assert!(!is_error);
    assert_eq!(body, json!({"name": "Play", "hubId": "1.26.70.03-test", "windowOpen": true}));
    assert_eq!(port.launched(), ["Play"]);

    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));
    let (is_error, body) = tool_json(node.call(tool("launcher_launch", json!({"name": "Play"}))));
    assert!(!is_error);
    assert_eq!(body["windowOpen"], false);
}

#[test]
fn launch_tool_needs_name() {
    let (node, port) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let (is_error, _) = tool_json(node.call(tool("launcher_launch", json!({}))));
    let (number_error, _) = tool_json(node.call(tool("launcher_launch", json!({"name": 4}))));

    assert!(is_error);
    assert!(number_error);
    assert!(port.launched().is_empty());
}

#[test]
fn launch_tool_reports_busy_as_error() {
    let (node, _) = launcher(Err(BridgeError::Busy));

    let (is_error, _) = tool_json(node.call(tool("launcher_launch", json!({"name": "Play"}))));

    assert!(is_error);
}

#[test]
fn launch_route_reports_window_open() {
    let (node, _) = launcher(Ok(LaunchState::Window { pid: 1, seconds: 4 }));

    let reply = route_reply(node.call(route(RouteMethod::Post, "/instances/Play/launch")));

    assert_eq!(reply.status, 200);
    let body: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(body, json!({"name": "Play", "hubId": "1.26.70.03-test", "windowOpen": true}));
}

#[test]
fn launch_route_maps_busy_to_409() {
    let (node, _) = launcher(Err(BridgeError::Busy));

    let reply = route_reply(node.call(route(RouteMethod::Post, "/instances/Play/launch")));

    assert_eq!(reply.status, 409);
}

#[test]
fn launch_route_maps_exit_to_500_with_code() {
    let (node, _) = launcher(Err(BridgeError::GameExited(Some(7))));

    let reply = route_reply(node.call(route(RouteMethod::Post, "/instances/Play/launch")));

    assert_eq!(reply.status, 500);
    assert_eq!(reply.content_type, "application/problem+json");
    let problem: Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(problem["status"], 500);
    assert_eq!(problem["type"], "about:blank");
    assert_eq!(problem["title"], "The game ended at once");
    assert!(problem["detail"].as_str().unwrap().contains('7'), "{problem}");
}

#[test]
fn launch_tool_descriptions_point_to_list_instances_and_call_tool() {
    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let catalog = node.catalog();

    let launch = catalog.mods[0].tools.iter().find(|tool| tool.name == "launcher_launch").unwrap();
    assert!(launch.description.contains("list_instances") && launch.description.contains("call_tool"));
    assert!(launch.description.contains("hubId"));
    let instances = catalog.mods[0].tools.iter().find(|tool| tool.name == "launcher_instances").unwrap();
    assert!(instances.description.contains("hubId") && instances.description.contains("call_tool"));
}

#[test]
fn launch_route_maps_unknown_instance_to_404() {
    let (node, port) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let reply = route_reply(node.call(route(RouteMethod::Post, "/instances/Missing/launch")));

    assert_eq!(reply.status, 404);
    assert!(port.launched().is_empty());
}

#[test]
fn launch_refuses_path_like_name() {
    let (node, port) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let dots = route_reply(node.call(route(RouteMethod::Post, "/instances/..\\x/launch")));
    let slash = route_reply(node.call(route(RouteMethod::Post, "/instances/a%2Fb/launch")));
    let (dots_tool_error, _) = tool_json(node.call(tool("launcher_launch", json!({"name": "..\\x"}))));
    let (slash_tool_error, _) = tool_json(node.call(tool("launcher_launch", json!({"name": "a/b"}))));

    assert_eq!(dots.status, 404);
    assert_eq!(slash.status, 404);
    assert!(dots_tool_error);
    assert!(slash_tool_error);
    assert!(port.launched().is_empty());
}

#[test]
fn unknown_call_fails_not_found() {
    let (node, _) = launcher(Ok(LaunchState::NoWindow { pid: 1 }));

    let reply = node.call(tool("launcher_nothing", json!({})));

    assert_eq!(reply, CallReply::Failed(CallFailure::NotFound));
}
