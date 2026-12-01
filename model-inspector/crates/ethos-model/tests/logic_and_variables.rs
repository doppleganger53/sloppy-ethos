use ethos_model::Model;
use std::{fs, path::Path};
fn raw(id: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{id}.bin")),
    )
    .unwrap()
}
fn model(id: &str) -> Model {
    let out = Model::parse(&raw(id)).unwrap();
    assert!(out.warnings().is_empty(), "{id} {:?}", out.warnings());
    out
}
#[test]
fn native_logic_operators_sources_durations_and_boundaries() {
    for (left, right, paths) in [
        ("logic-and", "logic-or", vec!["logic_switches[0].key"]),
        ("logic-or", "logic-xor", vec!["logic_switches[0].key"]),
        (
            "logic-and",
            "logic-and-three",
            vec!["logic_switches[0].values"],
        ),
        (
            "logic-and",
            "logic-and-fs1",
            vec!["logic_switches[0].values"],
        ),
        (
            "logic-and-three",
            "logic-and-fs1",
            vec!["logic_switches[0].values[2]"],
        ),
        (
            "logic-and-fs1",
            "logic-and",
            vec!["logic_switches[0].values"],
        ),
        (
            "logic-eq",
            "logic-lt",
            vec!["logic_switches[0].key", "logic_switches[0].values[1]"],
        ),
        (
            "logic-lt",
            "logic-gt",
            vec!["logic_switches[0].key", "logic_switches[0].values[1]"],
        ),
        (
            "logic-gt",
            "logic-gt-min",
            vec!["logic_switches[0].values[1]"],
        ),
        (
            "logic-gt-min",
            "logic-gt-max",
            vec!["logic_switches[0].values[1]"],
        ),
        (
            "logic-timer",
            "logic-timer-changed",
            vec!["logic_switches[0].values[0]", "logic_switches[0].values[1]"],
        ),
        (
            "logic-timer",
            "logic-timer-bounds",
            vec!["logic_switches[0].values[0]", "logic_switches[0].values[1]"],
        ),
        (
            "logic-eq",
            "logic-inverted",
            vec!["logic_switches[0].key", "logic_switches[0].negative"],
        ),
        (
            "logic-eq",
            "logic-delay-on",
            vec!["logic_switches[0].key", "logic_switches[0].delay_on"],
        ),
        (
            "logic-delay-on",
            "logic-delay-off",
            vec!["logic_switches[0].delay_on", "logic_switches[0].delay_off"],
        ),
    ] {
        let src = model(left);
        let dst = model(right);
        for p in paths {
            assert_ne!(
                src.field(p).unwrap().value,
                dst.field(p).unwrap().value,
                "{left}->{right} {p}"
            );
        }
    }
    let op = model("logic-delay-on");
    assert!(!op.field("logic_switches[0].delay_on").unwrap().editable);
}
#[test]
fn native_variable_rates_actions_and_trim_targets() {
    let base = model("variable");
    for id in [
        "var-rate-empty",
        "var-rate-switch",
        "var-rate-two",
        "var-action-empty",
        "var-action-switch",
        "var-action-two",
        "var-combined",
        "var-assign",
        "var-subtract",
        "var-multiply",
        "var-divide",
        "var-percent",
        "var-minimum",
        "var-maximum",
        "var-repurpose",
        "var-repurpose-elevator",
        "var-step-min",
        "var-step-max",
    ] {
        let decoded = model(id);
        assert!(
            decoded.field("variables[0].rates").is_some()
                && decoded.field("variables[0].actions").is_some(),
            "{id}"
        );
    }
    assert_ne!(
        model("var-action-switch")
            .field("variables[0].actions[0].function")
            .unwrap()
            .value,
        model("var-assign")
            .field("variables[0].actions[0].function")
            .unwrap()
            .value
    );
    assert_ne!(
        model("var-repurpose")
            .field("variables[0].actions[0].step")
            .unwrap()
            .value,
        model("var-repurpose-elevator")
            .field("variables[0].actions[0].step")
            .unwrap()
            .value
    );
    assert!(!base.field("variables[0].default").unwrap().editable);
}
