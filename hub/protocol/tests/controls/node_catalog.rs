use amml_hub_protocol::NodeCatalog;

#[test]
fn an_old_catalog_without_controls_reads_as_empty() {
    let catalog: NodeCatalog = serde_json::from_str(r#"{"mods":[]}"#).unwrap();

    assert!(catalog.controls.is_empty());
}
