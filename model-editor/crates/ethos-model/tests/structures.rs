use ethos_model::{compare, DiffKind, Field, Model, Value};
use std::{fs, path::Path};

fn fixture_bytes(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{name}.bin")),
    )
    .unwrap()
}

fn open(name: &str) -> Model {
    let raw = fixture_bytes(name);
    let model = Model::parse(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(
        model.warnings().is_empty(),
        "{name} had warnings: {:?}",
        model.warnings()
    );
    assert_eq!(model.to_bytes(), raw, "{name} round-trip mismatch");
    model
}

fn field<'a>(model: &'a Model, path: &str) -> &'a Field {
    model
        .field(path)
        .unwrap_or_else(|| panic!("missing field {path}"))
}

#[test]
fn all_remaining_logic_switch_variants_decode_and_round_trip() {
    let base = open("logic-switch");
    for (name, label, has_interval) in [
        ("logic-abs-gt", "|a|>x", false),
        ("logic-abs-lt", "|a|<x", false),
        ("logic-delta", "Delta", true),
        ("logic-abs-delta", "|Delta|", true),
        ("logic-range", "Range", false),
        ("logic-sticky", "Sticky", false),
        ("logic-edge", "Edge", false),
    ] {
        let model = open(name);
        let key = field(&model, "logic_switches[0].key");
        assert_eq!(key.value, label, "{name}");
        assert!(!key.is_unresolved_enum(), "{name}");
        assert_eq!(field(&model, "logic_switches[0].min_duration").value, "0 s");
        assert_eq!(field(&model, "logic_switches[0].max_duration").value, "0 s");
        assert_eq!(field(&model, "logic_switches[0].confirm_on").value, "Off");
        assert_eq!(field(&model, "logic_switches[0].confirm_off").value, "Off");
        if has_interval {
            assert_eq!(
                field(&model, "logic_switches[0].check_interval").value,
                "1 s"
            );
        } else {
            assert!(model.field("logic_switches[0].check_interval").is_none());
        }
        let diffs = compare(&base, &model);
        assert!(
            diffs
                .iter()
                .any(|d| d.path == "logic_switches[0].key" && d.kind == DiffKind::Changed),
            "{name} diff missing key change: {diffs:?}"
        );
    }
}

#[test]
fn all_special_function_variants_decode_typed_fields() {
    let base = open("special-function");
    for (name, label) in [
        ("sf-screenshot", "Screenshot"),
        ("sf-set-failsafe", "Set failsafe"),
        ("sf-play-audio", "Play audio"),
        ("sf-play-haptic", "Play haptic"),
        ("sf-write-logs", "Write logs"),
        ("sf-play-text", "Play text"),
        ("sf-go-to-screen", "Go to screen"),
        ("sf-lock-touchscreen", "Lock touchscreen"),
        ("sf-load-model", "Load model"),
        ("sf-play-vario", "Play vario"),
    ] {
        let model = open(name);
        let key = field(&model, "functions[0].key");
        assert_eq!(key.value, label, "{name}");
        assert!(!key.is_unresolved_enum(), "{name}");
        assert_eq!(field(&model, "functions[0].enabled").value, "Off", "{name}");
        let diffs = compare(&base, &model);
        assert!(
            diffs
                .iter()
                .any(|d| d.path == "functions[0].key" && d.kind == DiffKind::Changed),
            "{name} diff missing key change: {diffs:?}"
        );
    }

    let failsafe = open("sf-set-failsafe");
    assert_eq!(field(&failsafe, "functions[0].module").value, "Internal");

    let logs = open("sf-write-logs");
    assert_eq!(
        field(&logs, "functions[0].write_sticks_and_pots").value,
        "On"
    );
    assert_eq!(field(&logs, "functions[0].write_switches").value, "On");
    assert_eq!(
        field(&logs, "functions[0].write_logic_switches").value,
        "On"
    );
    assert_eq!(field(&logs, "functions[0].write_channels").value, "Off");
    assert_eq!(field(&logs, "functions[0].write_interval").value, "25");

    let vario = open("sf-play-vario");
    assert_eq!(field(&vario, "functions[0].range_min").value, "-10");
    assert_eq!(field(&vario, "functions[0].range_max").value, "10");
    assert_eq!(field(&vario, "functions[0].center_min").value, "-3");
    assert_eq!(field(&vario, "functions[0].center_max").value, "3");
    assert_eq!(field(&vario, "functions[0].center_silent").value, "Off");
}

#[test]
fn calculated_diy_and_sport_sensors_decode_variants_units_and_bodies() {
    let sport = open("throttle-before");
    assert_eq!(
        field(&sport, "telemetry.sensors[0].variant").value,
        "S.Port"
    );
    assert_eq!(
        field(&sport, "telemetry.sensors[0].display_unit").value,
        "A"
    );

    let diy = open("diy");
    assert_eq!(field(&diy, "telemetry.sensors[0].variant").value, "DIY");
    assert_eq!(field(&diy, "telemetry.sensors[0].physical_id").value, "03");
    assert_eq!(
        field(&diy, "telemetry.sensors[0].application_id").value,
        "0100"
    );
    assert_eq!(
        field(&diy, "telemetry.sensors[0].lost_delay").value,
        "10000"
    );
    let diy_params = field(&diy, "telemetry.sensors[0].parameters");
    assert!(diy_params.is_opaque());
    assert_eq!(diy_params.range.len(), 10);

    for (name, formula, unit) in [
        ("calculated-consumption", "Consumption", "mAh"),
        ("calc-distance", "Distance", "m"),
        ("calc-trip", "Trip", "m"),
        ("calc-multi-lipo", "Multi LiPo", "V"),
        ("calc-percent", "Percent", "%"),
        ("calc-power", "Power", "W"),
        ("calculated-custom", "Custom", "None"),
    ] {
        let model = open(name);
        assert_eq!(
            field(&model, "telemetry.sensors[0].variant").value,
            "Calculated"
        );
        assert_eq!(field(&model, "telemetry.sensors[0].formula").value, formula);
        assert_eq!(
            field(&model, "telemetry.sensors[0].display_unit").value,
            unit
        );
        assert!(field(&model, "telemetry.sensors[0].key_reserved").is_opaque());
        assert!(model.field("telemetry.sensors[0].parameters").is_none());
    }

    let lipo = open("calc-multi-lipo");
    assert_eq!(
        field(&lipo, "telemetry.sensors[0].sources.count").value,
        "2"
    );

    let op = open("calculated-operation");
    assert_eq!(
        field(&op, "telemetry.sensors[0].operations.count").value,
        "1"
    );
    assert_eq!(
        field(&op, "telemetry.sensors[0].operations[0].operator").value,
        "Add"
    );
}

#[test]
fn free_mix_actions_and_screen_layouts_decode_and_track_dependencies() {
    for (name, action_label) in [
        ("mix-action-differential", "Differential"),
        ("mix-action-offset", "Offset"),
        ("mix-action-slow", "Slow"),
        ("mix-action-trim", "Trim"),
    ] {
        let model = open(name);
        assert_eq!(field(&model, "mixes[0].operation").value, "Add", "{name}");
        assert_eq!(
            field(&model, "mixes[0].actions[1].key").value,
            action_label,
            "{name}"
        );
    }

    let trim_mix = open("mix-action-trim");
    let deps = trim_mix.dependencies();
    assert!(deps
        .outgoing
        .get("mixes[0]")
        .is_some_and(|targets| targets.contains("trims[0]")));

    for (name, layout, count) in [("screen-3x2", "3x2", "6"), ("screen-3x3", "3x3", "9")] {
        let model = open(name);
        assert_eq!(field(&model, "screens[1].layout").value, layout, "{name}");
        assert_eq!(
            field(&model, "screens[1].widgets.count").value,
            count,
            "{name}"
        );
    }
}

#[test]
fn subsystem_enums_and_explicit_opaque_or_unresolved_flags_are_exposed() {
    let default = open("default");
    assert_eq!(
        field(&default, "rf.module_types[0]").typed,
        Value::Enum {
            raw: 255,
            label: Some("Off".into())
        }
    );
    let airframe = field(&default, "model.airframe_options");
    assert!(airframe.is_opaque());
    assert!(!airframe.is_unresolved_enum());
    let flags = field(&default, "rf.modules[0].flags");
    assert!(flags.is_opaque());
    let failsafe = field(&default, "rf.modules[0].failsafe_mode");
    assert!(failsafe.is_unresolved_enum());
    assert!(!failsafe.is_opaque());

    let channel = open("channel");
    assert_eq!(
        field(&channel, "channels[1].default").typed,
        Value::Enum {
            raw: 0,
            label: Some("Custom".into())
        }
    );

    let timer = open("timer");
    assert_eq!(
        field(&timer, "timers[1].persistent").typed,
        Value::Enum {
            raw: 0,
            label: Some("Off".into())
        }
    );
    assert_eq!(
        field(&timer, "timers[1].custom_stop").typed,
        Value::Enum {
            raw: 0,
            label: Some("Off".into())
        }
    );

    let trim = open("trim");
    assert_eq!(
        field(&trim, "trims[0].play_audio").typed,
        Value::Enum {
            raw: 1,
            label: Some("On".into())
        }
    );
    assert_eq!(
        field(&trim, "trims[0].step").typed,
        Value::Enum {
            raw: 3,
            label: Some("Medium".into())
        }
    );

    let rf = open("rf-internal-access");
    assert_eq!(
        field(&rf, "rf.module_types[0]").typed,
        Value::Enum {
            raw: 11,
            label: Some("X20 Pro AW internal module".into())
        }
    );
    assert_eq!(
        field(&rf, "rf.modules[0].bands[0].enabled").typed,
        Value::Enum {
            raw: 1,
            label: Some("On".into())
        }
    );
}
