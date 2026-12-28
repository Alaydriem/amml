//! `HubTools` over a real hub: the tool list, instance routing, `"*"`, and `list_changed`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rmcp::ClientHandler;
use rmcp::RoleClient;
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientInfo};
use rmcp::service::NotificationContext;
use serde_json::{Value, json};

use amml_hub_protocol::{ModCatalog, NodeCatalog, ToolSpec};

use crate::support::{Eventually, FakeNode, Harness};

// counts `notifications/tools/list_changed`
#[derive(Clone, Default)]
struct ChangeCounter {
    seen: Arc<AtomicUsize>,
}

impl ClientHandler for ChangeCounter {
    fn get_info(&self) -> ClientInfo {
        ClientInfo::default()
    }

    async fn on_tool_list_changed(&self, _context: NotificationContext<RoleClient>) {
        self.seen.fetch_add(1, Ordering::SeqCst);
    }
}

fn is_error(result: &CallToolResult) -> bool {
    result.is_error == Some(true)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tool_list_is_union_with_instance_field() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping", "fake_alpha"])).await;
    let beta = hub.join("beta", Arc::new(FakeNode::with_tools(&["fake_ping", "fake_beta"]))).await;

    let client = hub.client().await;
    let tools = client.list_all_tools().await.expect("tools");
    let mut names: Vec<String> = tools.iter().map(|tool| tool.name.to_string()).collect();
    names.sort();
    assert_eq!(names, ["call_tool", "fake_alpha", "fake_beta", "fake_ping", "list_instances"]);
    for tool in tools.iter().filter(|tool| tool.name.starts_with("fake_")) {
        let instance = tool.input_schema.get("properties").and_then(|properties| properties.get("instance"));
        assert_eq!(instance.and_then(|instance| instance.get("type")), Some(&json!("string")), "{}", tool.name);
    }
    assert_eq!(
        client.peer_info().and_then(|info| info.server_info.as_ref().map(|server| server.name.clone())),
        Some("amml-hub".to_owned())
    );

    let _ = client.cancel().await;
    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_instance_needs_no_instance_arg() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;

    let plain = hub.call("fake_ping", json!({"value": 1})).await;
    assert!(!is_error(&plain));
    assert_eq!(Harness::text(&plain), "fake_ping");
    let named = hub.call("fake_ping", json!({"instance": "alpha", "value": 2})).await;
    assert_eq!(Harness::text(&named), "fake_ping");

    assert_eq!(hub.fake.bodies(), [json!({"value": 1}), json!({"value": 2})]);
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_instances_without_instance_lists_them() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_ping"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;

    let result = hub.call("fake_ping", json!({})).await;
    assert!(is_error(&result));
    let text = Harness::text(&result);
    assert!(text.contains("alpha") && text.contains("beta"), "{text}");
    assert!(hub.fake.calls().is_empty() && beta_fake.calls().is_empty());

    let named = hub.call("fake_ping", json!({"instance": "beta"})).await;
    assert!(!is_error(&named));
    assert_eq!(beta_fake.calls(), ["fake_ping"]);
    assert!(hub.fake.calls().is_empty());

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn star_runs_on_every_instance_with_that_tool() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping", "fake_only_alpha"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_ping"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;
    let gamma_fake = Arc::new(FakeNode::with_tools(&["fake_other"]));
    let gamma = hub.join("gamma", Arc::clone(&gamma_fake)).await;

    let result = hub.call("fake_ping", json!({"instance": "*", "n": 3})).await;
    assert!(!is_error(&result));
    let results: Value = serde_json::from_str(&Harness::text(&result)).expect("a JSON array");
    let results = results.as_array().expect("an array");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["instance"], "alpha");
    assert_eq!(results[1]["instance"], "beta");
    for entry in results {
        assert_eq!(entry["result"]["content"][0]["text"], "fake_ping");
        assert_eq!(entry["result"]["isError"], false);
    }
    assert_eq!(hub.fake.bodies(), [json!({"n": 3})]);
    assert_eq!(beta_fake.bodies(), [json!({"n": 3})]);
    assert!(gamma_fake.calls().is_empty());

    Harness::stop_node(gamma).await;
    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn instance_without_tool_is_an_error() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_only_alpha"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_other"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;

    let result = hub.call("fake_only_alpha", json!({"instance": "beta"})).await;
    assert!(is_error(&result));
    assert!(Harness::text(&result).contains("beta"), "{}", Harness::text(&result));
    assert!(hub.fake.calls().is_empty() && beta_fake.calls().is_empty());

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failing_tool_is_a_tool_error_not_a_protocol_error() {
    let hub = Harness::start(FakeNode::panicking()).await;

    let result = hub.call("fake_ping", json!({})).await;
    assert!(is_error(&result));
    assert!(!Harness::text(&result).is_empty());

    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_instances_names_every_instance_and_its_tools() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let beta = hub.join("beta", Arc::new(FakeNode::with_tools(&["fake_b", "fake_a"]))).await;

    let result = hub.call("list_instances", json!({})).await;
    let list: Value = serde_json::from_str(&Harness::text(&result)).expect("a JSON array");
    assert_eq!(list[0]["id"], "alpha");
    assert_eq!(list[0]["hub"], true);
    assert_eq!(list[0]["tools"][0]["name"], "fake_ping");
    assert_eq!(list[1]["id"], "beta");
    assert_eq!(list[1]["hub"], false);
    assert_eq!(list[1]["tools"][0]["name"], "fake_a");
    assert_eq!(list[1]["tools"][1]["name"], "fake_b");
    assert!(list[1]["pid"].is_u64());

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_changed_sent_when_a_member_registers() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let counter = ChangeCounter::default();
    let client = hub.client_with(counter.clone()).await;
    assert_eq!(counter.seen.load(Ordering::SeqCst), 0);

    let beta = hub.join("beta", Arc::new(FakeNode::with_tools(&["fake_beta_only"]))).await;
    assert!(
        Eventually::wait(Harness::WAIT, || counter.seen.load(Ordering::SeqCst) >= 1).await,
        "no list_changed notification"
    );
    let names: Vec<String> = client.list_all_tools().await.unwrap().iter().map(|tool| tool.name.to_string()).collect();
    assert!(names.contains(&"fake_beta_only".to_owned()), "{names:?}");

    let _ = client.cancel().await;
    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_changed_sent_when_a_member_leaves_and_when_a_catalog_changes() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let counter = ChangeCounter::default();
    let client = hub.client_with(counter.clone()).await;

    // the first notification shows that the session's stream is open
    let beta = hub.join("beta", Arc::new(FakeNode::with_tools(&["fake_beta_only"]))).await;
    assert!(Eventually::wait(Harness::WAIT, || counter.seen.load(Ordering::SeqCst) >= 1).await, "no notification");

    Harness::stop_node(beta).await;
    assert!(
        Eventually::wait(Harness::WAIT, || counter.seen.load(Ordering::SeqCst) >= 2).await,
        "no list_changed notification after the member left"
    );

    hub.fake.change_catalog(FakeNode::catalog(&["fake_ping", "fake_new"]));
    assert!(
        Eventually::wait(Harness::WAIT, || counter.seen.load(Ordering::SeqCst) >= 3).await,
        "no list_changed notification after the catalog changed"
    );

    let _ = client.cancel().await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tool_that_owns_an_instance_argument_is_left_out_and_refused_on_call() {
    let spec = |name: &str, schema: Value| ToolSpec {
        name: name.to_owned(),
        description: String::new(),
        input_schema: schema,
        default_timeout_ms: 5_000,
        max_timeout_ms: 10_000,
        timeout_field: None,
    };
    let catalog = NodeCatalog {
        mods: vec![ModCatalog {
            module: "fake".to_owned(),
            tools: vec![
                spec("fake_ok", json!({"type": "object", "properties": {"n": {"type": "integer"}}})),
                spec("fake_has_instance", json!({"type": "object", "properties": {"instance": {"type": "integer"}}})),
                spec("fake_bad_properties", json!({"type": "object", "properties": "none"})),
            ],
            routes: Vec::new(),
        }],
        controls: Vec::new(),
    };
    let hub = Harness::start(FakeNode::with_catalog(catalog)).await;

    let client = hub.client().await;
    let names: Vec<String> = client.list_all_tools().await.unwrap().iter().map(|tool| tool.name.to_string()).collect();
    assert_eq!(names, ["list_instances", "call_tool", "fake_ok"]);

    for name in ["fake_has_instance", "fake_bad_properties"] {
        let result = hub.call(name, json!({})).await;
        assert!(is_error(&result), "{name}");
        assert!(Harness::text(&result).contains(name), "{}", Harness::text(&result));
    }
    assert!(hub.fake.calls().is_empty());

    let _ = client.cancel().await;
    hub.stop().await;
}

// each deadline must lie `wait_ms` after the moment the call was made
struct Deadline;

impl Deadline {
    fn assert_after(deadline: u64, before: u64, after: u64, wait_ms: u64) {
        assert!(
            deadline >= before + wait_ms && deadline <= after + wait_ms,
            "deadline {deadline} is not {wait_ms} ms after the call (made between {before} and {after})"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tool_call_forwarded_to_a_member_carries_the_resolved_deadline() {
    let hub = Harness::start(FakeNode::plain()).await;
    let beta_fake = Arc::new(FakeNode::with_timeout_tools());
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;
    let cases = [
        ("fake_wait", json!({"instance": "beta"}), 5_000),
        ("fake_wait", json!({"instance": "beta", "wait_ms": 2_000}), 2_000),
        ("fake_wait", json!({"instance": "beta", "wait_ms": 99_999}), 10_000),
        ("fake_long", json!({"instance": "beta"}), 900_000),
    ];
    for (name, args, wait_ms) in cases {
        let before = amml_hub::Forwarder::now_ms();
        let result = hub.call(name, args).await;
        let after = amml_hub::Forwarder::now_ms();
        assert!(!is_error(&result), "{name}: {}", Harness::text(&result));
        let deadline = beta_fake.deadlines().pop().expect("the member got the call");
        Deadline::assert_after(deadline, before, after, wait_ms);
    }
    assert_eq!(beta_fake.deadlines().len(), 4);

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_instances_gives_input_schemas() {
    let schema = json!({"type": "object", "properties": {"n": {"type": "integer"}}, "required": ["n"]});
    let catalog = NodeCatalog {
        mods: vec![ModCatalog {
            module: "fake".to_owned(),
            tools: vec![ToolSpec {
                name: "fake_typed".to_owned(),
                description: "a typed tool".to_owned(),
                input_schema: schema.clone(),
                default_timeout_ms: 5_000,
                max_timeout_ms: 10_000,
                timeout_field: None,
            }],
            routes: Vec::new(),
        }],
        controls: Vec::new(),
    };
    let hub = Harness::start(FakeNode::with_catalog(catalog)).await;

    let result = hub.call("list_instances", json!({})).await;
    let list: Value = serde_json::from_str(&Harness::text(&result)).expect("a JSON array");
    let tool = &list[0]["tools"][0];
    assert_eq!(tool["name"], "fake_typed");
    assert_eq!(tool["description"], "a typed tool");
    assert_eq!(tool["inputSchema"], schema);

    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn call_tool_runs_named_tool_on_instance() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_ping"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;

    let result = hub.call("call_tool", json!({"instance": "beta", "tool": "fake_ping", "arguments": {"n": 4}})).await;
    assert!(!is_error(&result), "{}", Harness::text(&result));
    assert_eq!(Harness::text(&result), "fake_ping");
    assert_eq!(beta_fake.bodies(), [json!({"n": 4})]);
    assert!(hub.fake.calls().is_empty());

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn call_tool_needs_instance_when_ambiguous() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_ping"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;

    let direct = hub.call("fake_ping", json!({})).await;
    let indirect = hub.call("call_tool", json!({"tool": "fake_ping"})).await;
    assert!(is_error(&direct) && is_error(&indirect));
    assert_eq!(Harness::text(&direct), Harness::text(&indirect));
    assert!(hub.fake.calls().is_empty() && beta_fake.calls().is_empty());

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn call_tool_unknown_tool_is_error() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;

    let client = hub.client().await;
    let direct = client.call_tool(CallToolRequestParams::new("fake_missing")).await;
    let params = CallToolRequestParams::new("call_tool")
        .with_arguments(json!({"tool": "fake_missing"}).as_object().cloned().unwrap_or_default());
    let indirect = client.call_tool(params).await;
    assert!(direct.is_err() && indirect.is_err());
    assert_eq!(direct.unwrap_err().to_string(), indirect.unwrap_err().to_string());

    let missing_name = hub.call("call_tool", json!({})).await;
    assert!(is_error(&missing_name));
    let itself = hub.call("call_tool", json!({"tool": "call_tool"})).await;
    assert!(is_error(&itself));
    assert!(hub.fake.calls().is_empty());

    let _ = client.cancel().await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn call_tool_star_runs_on_every_instance() {
    let hub = Harness::start(FakeNode::with_tools(&["fake_ping"])).await;
    let beta_fake = Arc::new(FakeNode::with_tools(&["fake_ping"]));
    let beta = hub.join("beta", Arc::clone(&beta_fake)).await;

    let result = hub.call("call_tool", json!({"instance": "*", "tool": "fake_ping", "arguments": {"n": 3}})).await;
    assert!(!is_error(&result), "{}", Harness::text(&result));
    let results: Value = serde_json::from_str(&Harness::text(&result)).expect("a JSON array");
    assert_eq!(results.as_array().map(Vec::len), Some(2));
    assert_eq!(results[0]["instance"], "alpha");
    assert_eq!(results[1]["instance"], "beta");
    assert_eq!(hub.fake.bodies(), [json!({"n": 3})]);
    assert_eq!(beta_fake.bodies(), [json!({"n": 3})]);

    Harness::stop_node(beta).await;
    hub.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mod_tool_named_call_tool_is_refused() {
    let hub = Harness::start(FakeNode::with_tools(&["call_tool", "fake_ping"])).await;

    let client = hub.client().await;
    let tools = client.list_all_tools().await.unwrap();
    let own: Vec<_> = tools.iter().filter(|tool| tool.name == "call_tool").collect();
    assert_eq!(own.len(), 1);
    assert!(own[0].input_schema.get("properties").and_then(|properties| properties.get("tool")).is_some());

    let result = hub.call("call_tool", json!({"tool": "fake_ping"})).await;
    assert!(!is_error(&result), "{}", Harness::text(&result));
    assert_eq!(hub.fake.calls(), ["fake_ping"]);

    let _ = client.cancel().await;
    hub.stop().await;
}
