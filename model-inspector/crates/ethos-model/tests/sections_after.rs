use ethos_model::{crc16, Edit, Model, Value};
use std::{fs, path::Path};

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{name}.bin")),
    )
    .unwrap()
}

fn read_field(model: &Model, path: &str) -> Value {
    model
        .fields()
        .into_iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("field {path} missing: {:?}", model.warnings()))
        .typed
}

#[test]
fn native_screens_checklist_and_lua_blobs_are_bounded() {
    let screens = Model::parse(&fixture("widget-reference")).unwrap();
    assert_eq!(read_field(&screens, "screens.count"), Value::Integer(2));
    assert_eq!(
        read_field(&screens, "screens[1].widgets[0].key"),
        Value::Text("FxView".into())
    );
    assert_eq!(
        read_field(&screens, "screens[0].widgets[1].source"),
        Value::Source {
            category: 21,
            options: 0,
            member: 0
        }
    );
    let lua = Model::parse(&fixture("lua-references")).unwrap();
    assert_eq!(
        read_field(&lua, "lua.sources[0].key"),
        Value::Text("FxSrc".into())
    );
    assert_eq!(
        read_field(&lua, "lua.tasks[0].key"),
        Value::Text("FxTask".into())
    );
    assert_eq!(
        read_field(&lua, "checklist.throttle_value"),
        Value::Integer(-95)
    );
    let chart = Model::parse(&fixture("chart-widget")).unwrap();
    assert_eq!(
        read_field(&chart, "screens[1].widgets[0].minimum"),
        Value::Integer(-1024)
    );
    assert_eq!(
        read_field(&chart, "screens[1].widgets[0].maximum"),
        Value::Integer(1024)
    );
    let logs = Model::parse(&fixture("timer-widget")).unwrap();
    assert_eq!(
        read_field(&logs, "screens[1].widgets[0].reversed_order"),
        Value::Enum {
            raw: 0,
            label: Some("Off".into())
        }
    );
    let gps = Model::parse(&fixture("gps-widget")).unwrap();
    assert_eq!(
        read_field(&gps, "screens[1].widgets[0].max_longitude"),
        Value::Integer(1_800_000_000)
    );
    let lipo = Model::parse(&fixture("lipo-widget")).unwrap();
    assert_eq!(
        read_field(&lipo, "screens[1].widgets[0].voltage_warning"),
        Value::Integer(300)
    );
    let channels = Model::parse(&fixture("channels-widget")).unwrap();
    assert_eq!(
        read_field(&channels, "screens[1].widgets[0].channels[3]"),
        Value::Integer(4)
    );
    let text = Model::parse(&fixture("text-widget")).unwrap();
    assert_eq!(
        read_field(&text, "screens[1].widgets[0].file"),
        Value::Text(String::new())
    );
}

#[test]
fn scalar_and_packed_enum_fixtures_decode_expected_values() {
    for (name, path, expected) in [
        ("widget-title", "screens[0].widgets[1].title", "Off"),
        (
            "widget-timer-source",
            "screens[0].widgets[1].source",
            "Timer 1",
        ),
        ("checklist", "checklist.switches.sa", "Middle"),
        ("checklist-sa-down", "checklist.switches.sa", "Down"),
        ("checklist-sa-none", "checklist.switches.sa", "No check"),
        ("checklist-failsafe", "checklist.failsafe", "Off"),
    ] {
        let model = Model::parse(&fixture(name)).unwrap();
        assert_eq!(model.field(path).unwrap().value, expected, "{name}");
        assert!(!model.field(path).unwrap().editable);
    }
    let changed = Model::open(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/throttle-after.bin"),
    )
    .unwrap();
    assert_eq!(
        read_field(&changed, "screens[0].widgets[1].source"),
        Value::Source {
            category: 21,
            options: 0,
            member: 0
        }
    );
}

#[test]
fn unknown_widget_is_opaque_without_hiding_the_verified_sensor_collection() {
    let mut raw = fixture("throttle-after");
    let model = Model::parse(&raw).unwrap();
    let field = model
        .fields()
        .into_iter()
        .find(|f| f.path == "screens[0].widgets[1].key")
        .unwrap();
    raw[field.range.start] = 0xfe;
    let crc = crc16(&raw[16..]);
    raw[14..16].copy_from_slice(&crc.to_le_bytes());
    let inspected = Model::parse(&raw).unwrap();
    assert_eq!(inspected.sensors().len(), 4);
    assert!(inspected.warnings().iter().any(|w| w.contains("widget")));
    assert!(inspected.fields().iter().any(|f| f.typed == Value::Opaque
        && f.range.start <= field.range.start
        && f.range.end > field.range.start));
    assert!(!inspected
        .fields()
        .iter()
        .any(|f| f.path == "checklist.switches.sa"));

    assert!(inspected.delete_sensors(&[0], false).is_err());
    let overridden = inspected
        .delete_sensors_with_override(&[0], false, true)
        .unwrap();
    assert_eq!(overridden.sensors().len(), 3);
    let opaque_range = |model: &Model| model.field("model.after_telemetry").unwrap().range.clone();
    assert_eq!(
        overridden.raw(opaque_range(&overridden)),
        inspected.raw(opaque_range(&inspected))
    );
}

#[test]
fn aliases_cannot_replace_either_input_via_copy_export() {
    let scratch = tempfile::tempdir().unwrap();
    let current = scratch.path().join("current.bin");
    let backup = scratch.path().join("backup.bin");
    let current_bytes = fixture("throttle-after");
    let backup_bytes = fixture("throttle-before");
    fs::write(&current, &current_bytes).unwrap();
    fs::write(&backup, &backup_bytes).unwrap();
    let model = Model::open(&current).unwrap();
    for (i, original) in [&current, &backup].iter().enumerate() {
        let alias = scratch.path().join(format!("alias{i}.bin"));
        fs::hard_link(original, &alias).unwrap();
        assert!(model
            .save_copy(
                &alias,
                &[Edit {
                    slot: 0,
                    physical_id: None,
                    application_id: Some(0x6802),
                }],
            )
            .is_err());
    }
    assert_eq!(fs::read(current).unwrap(), current_bytes);
    assert_eq!(fs::read(backup).unwrap(), backup_bytes);
}

#[test]
fn a_neighbouring_switch_bit_does_not_change_sa() {
    let mut bytes = fixture("default");
    let initial = Model::parse(&bytes).unwrap();
    let index = initial
        .fields()
        .into_iter()
        .find(|f| f.path == "checklist.switches.sa")
        .unwrap()
        .range
        .start;
    bytes[index] ^= 0x04;
    let crc = crc16(&bytes[16..]);
    bytes[14..16].copy_from_slice(&crc.to_le_bytes());
    let changed = Model::parse(&bytes).unwrap();
    let diff = ethos_model::compare(&initial, &changed);
    assert!(diff.iter().any(|value| value.path == "checklist.switches"));
    assert!(!diff
        .iter()
        .any(|value| value.path == "checklist.switches.sa"));
}

#[test]
fn checklist_thresholds_and_line_chart_modes_decode_native_limits() {
    for (name, expected) in [
        ("checklist-throttle-min", -100),
        ("checklist-throttle-max", 100),
    ] {
        let model = Model::parse(&fixture(name)).unwrap();
        assert_eq!(
            read_field(&model, "checklist.throttle_value"),
            Value::Integer(expected)
        );
    }
    for (name, leaf, expected) in [
        ("chart-period-min", "interval", "5"),
        ("chart-period-max", "interval", "100"),
        ("chart-inverted", "inverted", "On"),
        ("chart-auto", "auto_range", "On"),
        ("chart-min-high", "minimum", "1024"),
        ("chart-max-low", "maximum", "-1024"),
        ("chart-min-step", "minimum", "-1023"),
        ("chart-max-step", "maximum", "1023"),
    ] {
        let model = Model::parse(&fixture(name)).unwrap();
        assert_eq!(
            model
                .field(&format!("screens[1].widgets[0].{leaf}"))
                .unwrap()
                .value,
            expected,
            "{name}"
        );
    }
    let automatic = Model::parse(&fixture("chart-auto")).unwrap();
    assert_eq!(
        read_field(&automatic, "checklist.throttle_value"),
        Value::Integer(-95)
    );
    assert!(automatic
        .fields()
        .iter()
        .all(|f| f.path != "screens[1].widgets[0].minimum"));
}
