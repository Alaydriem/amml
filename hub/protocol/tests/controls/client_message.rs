use amml_hub_protocol::ClientMessage;

#[test]
fn messages_have_a_fixed_json_form() {
    let named = ClientMessage::Press {
        press: 7,
        instance: Some("1.26.71.01".to_owned()),
        mod_id: "@alaydriem/dejavu".to_owned(),
        control: "record".to_owned(),
        step: 0,
    };
    let any = ClientMessage::Press {
        press: 8,
        instance: None,
        mod_id: "@alaydriem/minimap".to_owned(),
        control: "zoom".to_owned(),
        step: -1,
    };
    let named_json = concat!(
        r#"{"type":"press","press":7,"instance":"1.26.71.01","#,
        r#""mod_id":"@alaydriem/dejavu","control":"record","step":0}"#,
    );
    let any_json = r#"{"type":"press","press":8,"mod_id":"@alaydriem/minimap","control":"zoom","step":-1}"#;
    let null_json =
        r#"{"type":"press","press":8,"instance":null,"mod_id":"@alaydriem/minimap","control":"zoom","step":-1}"#;

    assert_eq!(serde_json::to_string(&named).unwrap(), named_json);
    assert_eq!(serde_json::to_string(&any).unwrap(), any_json);
    assert_eq!(serde_json::from_str::<ClientMessage>(null_json).unwrap(), any);
}
