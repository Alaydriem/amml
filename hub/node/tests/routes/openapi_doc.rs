//! The OpenAPI document and the docs page.

use amml_hub::{DocsPage, InstanceId, OpenApiDoc};
use amml_hub_protocol::{ModCatalog, NodeCatalog, RouteMethod, RouteSpec};
use serde_json::{Value, json};

use crate::support::FakeNode;

#[test]
fn openapi_lists_route_with_tag_and_header() {
    let alpha = FakeNode::with_route(5_000, std::time::Duration::ZERO);
    let bravo = FakeNode::with_route(5_000, std::time::Duration::ZERO);
    let catalogs = [
        (InstanceId::new("alpha"), amml_hub::LocalNode::catalog(&alpha)),
        (InstanceId::new("bravo"), amml_hub::LocalNode::catalog(&bravo)),
    ];

    let doc = OpenApiDoc::build(&catalogs);

    assert_eq!(doc["openapi"], "3.1.0");
    let operation = &doc["paths"]["/mods/fake/echo"]["post"];
    assert_eq!(operation["operationId"], "fake_echo");
    assert_eq!(operation["tags"], json!(["fake"]));
    let header = &operation["parameters"][0];
    assert_eq!(header["name"], "AMML-Instance");
    assert_eq!(header["in"], "header");
    assert_eq!(header["schema"]["enum"], json!(["alpha", "bravo"]));
    assert_eq!(
        operation["responses"]["default"]["content"]["application/problem+json"]["schema"]["$ref"],
        "#/components/schemas/Problem"
    );
    assert!(operation["requestBody"]["content"]["application/json"].is_object());
}

#[test]
fn docs_page_points_at_openapi_json() {
    let html = DocsPage::html();

    assert!(html.contains(r#"data-url="/openapi.json""#));
    assert!(html.contains("@scalar/api-reference"));
}

struct Doc;

impl Doc {
    fn route(path: &str, operation_id: &str, response: Option<Value>) -> RouteSpec {
        RouteSpec {
            method: RouteMethod::Post,
            path: path.to_owned(),
            tag: "fake".to_owned(),
            operation_id: operation_id.to_owned(),
            summary: String::new(),
            timeout_ms: 5_000,
            request_schema: None,
            response_schema: response,
        }
    }

    fn build(routes: Vec<RouteSpec>) -> Value {
        let catalog = NodeCatalog {
            mods: vec![ModCatalog { module: "fake".to_owned(), tools: Vec::new(), routes }],
            controls: Vec::new(),
        };
        OpenApiDoc::build(&[(InstanceId::new("alpha"), catalog)])
    }

    // every `$ref` found in `value`
    fn refs(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(reference)) = map.get("$ref") {
                    found.push(reference.clone());
                }
                map.values().for_each(|inner| Self::refs(inner, found));
            }
            Value::Array(items) => items.iter().for_each(|inner| Self::refs(inner, found)),
            _ => {}
        }
    }

    fn schemars_roster() -> Value {
        json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Roster",
            "type": "object",
            "properties": { "players": { "type": "array", "items": { "$ref": "#/$defs/Player" } } },
            "$defs": {
                "Player": { "type": "object", "properties": { "team": { "$ref": "#/$defs/Team" } } },
                "Team": { "type": "string", "enum": ["red", "blue"] }
            }
        })
    }
}

#[test]
fn nested_types_move_to_components_and_every_ref_resolves() {
    let doc = Doc::build(vec![Doc::route("/roster", "fake_roster", Some(Doc::schemars_roster()))]);

    let mut refs = Vec::new();
    Doc::refs(&doc, &mut refs);
    assert!(refs.len() >= 3, "{refs:?}");
    for reference in &refs {
        let pointer = reference.strip_prefix('#').expect("a local ref");
        assert!(doc.pointer(pointer).is_some(), "{reference} does not resolve in the document");
    }
    let schema =
        &doc["paths"]["/mods/fake/roster"]["post"]["responses"]["200"]["content"]["application/json"]["schema"];
    assert_eq!(schema["properties"]["players"]["items"]["$ref"], "#/components/schemas/fake_Player");
    assert!(schema.get("$defs").is_none() && schema.get("$schema").is_none(), "{schema}");
    assert_eq!(
        doc["components"]["schemas"]["fake_Player"]["properties"]["team"]["$ref"],
        "#/components/schemas/fake_Team"
    );
    assert!(doc["components"]["schemas"]["Problem"].is_object());
}

#[test]
fn two_types_of_one_name_and_different_shape_both_stay() {
    let other = json!({
        "type": "object",
        "properties": { "n": { "$ref": "#/$defs/Player" } },
        "$defs": { "Player": { "type": "integer" } }
    });
    let doc = Doc::build(vec![
        Doc::route("/roster", "fake_roster", Some(Doc::schemars_roster())),
        Doc::route("/count", "fake_count", Some(other)),
    ]);

    let count = &doc["paths"]["/mods/fake/count"]["post"]["responses"]["200"]["content"]["application/json"]["schema"];
    assert_eq!(count["properties"]["n"]["$ref"], "#/components/schemas/fake_Player_2");
    assert_eq!(doc["components"]["schemas"]["fake_Player_2"]["type"], "integer");
    assert_eq!(doc["components"]["schemas"]["fake_Player"]["type"], "object");
}

#[test]
fn operation_ids_are_unique_in_the_document() {
    let doc = Doc::build(vec![
        Doc::route("/a-b", "fake_a_b", None),
        Doc::route("/a_b", "fake_a_b", None),
        Doc::route("/a_b_2", "fake_a_b", None),
    ]);

    let mut ids: Vec<String> = ["/mods/fake/a-b", "/mods/fake/a_b", "/mods/fake/a_b_2"]
        .iter()
        .map(|path| doc["paths"][*path]["post"]["operationId"].as_str().expect("an id").to_owned())
        .collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3, "{ids:?}");
}
