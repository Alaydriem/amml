use std::sync::Arc;

use amml_hub_protocol::{
    ControlGroup, ControlKind, ControlSpec, ControlState, InstanceControls, RefuseReason, ServerMessage,
};

#[test]
fn messages_have_a_fixed_json_form() {
    let record = ControlSpec {
        id: "record".to_owned(),
        label: "Record".to_owned(),
        kind: ControlKind::Toggle,
        icon: Some("<svg/>".to_owned()),
        icon_on: Some("<svg on/>".to_owned()),
        accent: Some("#FF8266".to_owned()),
        target: Some("shot".to_owned()),
    };
    let zoom = ControlSpec {
        id: "zoom".to_owned(),
        label: "Zoom".to_owned(),
        kind: ControlKind::Stepper,
        icon: None,
        icon_on: None,
        accent: None,
        target: None,
    };
    let dejavu = ControlGroup {
        mod_id: "@alaydriem/dejavu".to_owned(),
        name: "DejaVu".to_owned(),
        icon_png: Some("aWNvbg==".to_owned()),
        controls: vec![record],
    };
    let minimap = ControlGroup {
        mod_id: "@alaydriem/minimap".to_owned(),
        name: "Minimap".to_owned(),
        icon_png: None,
        controls: vec![zoom],
    };
    let recording = ControlState {
        mod_id: "@alaydriem/dejavu".to_owned(),
        control: "record".to_owned(),
        on: true,
        text: Some("12:41".to_owned()),
        available: true,
    };
    let idle = ControlState {
        mod_id: "@alaydriem/minimap".to_owned(),
        control: "zoom".to_owned(),
        on: false,
        text: None,
        available: false,
    };
    let instance = "1.26.71.01".to_owned();
    let cases = [
        (
            ServerMessage::Catalog {
                instances: vec![InstanceControls { id: instance.clone(), groups: Arc::new(vec![dejavu, minimap]) }],
            },
            concat!(
                r##"{"type":"catalog","instances":[{"id":"1.26.71.01","groups":["##,
                r##"{"mod_id":"@alaydriem/dejavu","name":"DejaVu","icon_png":"aWNvbg==","controls":["##,
                r##"{"id":"record","label":"Record","kind":"toggle","icon":"<svg/>","icon_on":"<svg on/>","accent":"#FF8266","target":"shot"}]},"##,
                r##"{"mod_id":"@alaydriem/minimap","name":"Minimap","controls":["##,
                r##"{"id":"zoom","label":"Zoom","kind":"stepper"}]}]}]}"##,
            ),
        ),
        (
            ServerMessage::State { instance, states: vec![recording, idle] },
            concat!(
                r#"{"type":"state","instance":"1.26.71.01","states":["#,
                r#"{"mod_id":"@alaydriem/dejavu","control":"record","on":true,"text":"12:41","available":true},"#,
                r#"{"mod_id":"@alaydriem/minimap","control":"zoom","on":false,"available":false}]}"#,
            ),
        ),
        (ServerMessage::Accepted { press: 7 }, r#"{"type":"accepted","press":7}"#),
        (
            ServerMessage::Refused { press: 8, reason: RefuseReason::NotFound },
            r#"{"type":"refused","press":8,"reason":"not_found"}"#,
        ),
    ];

    for (message, json) in cases {
        assert_eq!(serde_json::to_string(&message).unwrap(), json);
    }
}
