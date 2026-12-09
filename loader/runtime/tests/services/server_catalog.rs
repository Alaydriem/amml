use amml_runtime::{CatalogItems, CatalogRefusal, ServerCatalog, ServerListRoute};
use serde_json::{Value, json};

fn answer(ids: &[&str]) -> Vec<u8> {
    let items: Vec<Value> = ids.iter().map(|id| json!({"Id": id, "Type": "catalogItem"})).collect();
    let data = json!({"Count": ids.len(), "ConfigurationName": "DEFAULT", "Items": items});
    serde_json::to_vec(&json!({"status": "OK", "code": 200, "data": data})).unwrap()
}

fn ids_of(merged: &[u8]) -> (u64, Vec<String>) {
    let root: Value = serde_json::from_slice(merged).unwrap();
    let ids = root["data"]["Items"].as_array().unwrap().iter().map(|i| i["Id"].as_str().unwrap().to_string()).collect();
    (root["data"]["Count"].as_u64().unwrap(), ids)
}

#[test]
fn items_are_added_after_the_games_own_and_the_count_grows() {
    let items = CatalogItems::parse(r#"[{"Id":"s0","Title":{"NEUTRAL":""}},{"Id":"s1"}]"#).unwrap();
    let merged = items.merge_into(&answer(&["ms-a", "ms-b"])).unwrap();
    let (count, ids) = ids_of(&merged);
    assert_eq!(count, 4);
    assert_eq!(ids, ["ms-a", "ms-b", "s0", "s1"]);
    let root: Value = serde_json::from_slice(&merged).unwrap();
    assert_eq!(root["status"], "OK");
    assert_eq!(root["data"]["ConfigurationName"], "DEFAULT");
}

#[test]
fn an_id_the_answer_already_lists_is_not_added_twice() {
    let items = CatalogItems::parse(r#"[{"Id":"ms-a"},{"Id":"s0"},{"Id":"s0"}]"#).unwrap();
    assert_eq!(items.len(), 2);
    let (count, ids) = ids_of(&items.merge_into(&answer(&["ms-a"])).unwrap());
    assert_eq!(count, 2);
    assert_eq!(ids, ["ms-a", "s0"]);
}

#[test]
fn an_answer_that_is_not_a_catalog_is_left_to_the_caller() {
    let items = CatalogItems::parse(r#"[{"Id":"s0"}]"#).unwrap();
    assert!(items.merge_into(b"not json").is_none());
    assert!(items.merge_into(br#"{"status":"OK"}"#).is_none());
    assert!(items.merge_into(br#"{"data":{"Items":{}}}"#).is_none());
    assert!(items.merge_into(b"").is_none());
}

#[test]
fn items_without_an_id_or_not_an_array_or_too_many_are_refused() {
    for bad in ["{}", "[1]", r#"[{"Title":"x"}]"#, r#"[{"Id":""}]"#, r#"[{"Id":7}]"#, "nope"] {
        assert_eq!(CatalogItems::parse(bad), Err(CatalogRefusal::BadItems), "{bad}");
    }
    let many: Vec<Value> = (0..=CatalogItems::MAX_ITEMS).map(|n| json!({"Id": n.to_string()})).collect();
    assert_eq!(CatalogItems::parse(&Value::Array(many).to_string()), Err(CatalogRefusal::BadItems));
    let long = format!(r#"[{{"Id":"a","x":"{}"}}]"#, "x".repeat(CatalogItems::MAX_TEXT));
    assert_eq!(CatalogItems::parse(&long), Err(CatalogRefusal::BadItems));
    assert!(CatalogItems::parse("[]").unwrap().is_empty());
}

#[test]
fn one_mod_holds_the_catalog_and_loses_it_when_disabled() {
    let mut catalog = ServerCatalog::new();
    assert!(catalog.items().is_none());
    assert_eq!(catalog.set(1, r#"[{"Id":"s0"}]"#), Ok(()));
    assert_eq!(catalog.set(2, r#"[{"Id":"x"}]"#), Err(CatalogRefusal::HeldByOther));
    assert_eq!(catalog.items().unwrap().len(), 1);
    assert_eq!(catalog.set(1, "[{}]"), Err(CatalogRefusal::BadItems));
    assert_eq!(catalog.items().unwrap().len(), 1);
    assert!(!catalog.clear(2));
    assert!(catalog.clear(1));
    assert!(catalog.items().is_none());
    assert_eq!(catalog.set(2, r#"[{"Id":"x"}]"#), Ok(()));
    assert_eq!(catalog.set(2, ""), Ok(()));
    assert!(catalog.items().is_none());
}

#[test]
fn only_https_catalog_calls_of_a_tab_host_are_catalog_calls() {
    assert!(ServerListRoute::is_catalog_call(
        "https://gatherings-secondary.franchise.minecraft-services.net/api/v2.0/discovery/blob/client"
    ));
    assert!(ServerListRoute::is_catalog_call(
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/discovery/blob/client?x=1"
    ));
    assert!(!ServerListRoute::is_catalog_call(
        "http://gatherings.franchise.minecraft-services.net/api/v2.0/discovery/blob/client"
    ));
    assert!(!ServerListRoute::is_catalog_call("https://evil.example/api/v2.0/discovery/blob/client"));
    assert!(!ServerListRoute::is_catalog_call(
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/join/experience"
    ));
}
