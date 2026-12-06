use ethos_model::{crc16, HealthDefect, Model};
use std::path::Path;

fn load(name: &str) -> Model {
    Model::open(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{name}.bin")),
    )
    .unwrap()
}

#[test]
fn shared_labels_id_groups_and_rf_preferences_are_not_defects() {
    for name in [
        "default",
        "id-conflict",
        "layout-references",
        "throttle-before",
        "rf-internal-access",
    ] {
        let report = load(name).health();
        assert!(report.defects.is_empty(), "{name}: {:?}", report.defects);
    }
}

#[test]
fn reports_every_slot_of_a_preexisting_key_conflict_once() {
    let original = load("layout-references");
    let sensor = original.copy_sensor(1).unwrap();
    let pasted = original
        .paste_sensor(&sensor)
        .unwrap()
        .paste_sensor(&sensor)
        .unwrap();
    let model = Model::parse(&pasted.to_bytes()).unwrap();
    assert!(model.sensor_key_warnings(&model).is_empty());
    let report = model.health();
    let [defect @ HealthDefect::DuplicateSportKey { slots, .. }] = report.defects.as_slice() else {
        panic!("{report:?}");
    };
    assert_eq!(slots, &[1, 2, 3]);
    for field in defect.fields() {
        assert!(model.field(&field).is_some());
    }
}

#[test]
fn missing_sensor_identifies_the_referring_field_without_modifying_the_file() {
    let original = load("layout-references");
    let path = "timers[0].start_condition";
    let offset = original.field(path).unwrap().range.start;
    let mut bytes = original.to_bytes();
    bytes[offset + 2..offset + 4].copy_from_slice(&2u16.to_le_bytes());
    let crc = crc16(&bytes[16..]);
    bytes[14..16].copy_from_slice(&crc.to_le_bytes());
    let model = Model::parse(&bytes).unwrap();
    assert_eq!(
        model.health().defects,
        [HealthDefect::MissingReference {
            owner: "timers[0]".into(),
            field: path.into(),
            target: "telemetry.sensors[2]".into(),
        }]
    );
    assert_eq!(model.to_bytes(), bytes);
}

#[test]
fn opaque_lua_is_reported_separately_and_suppresses_unused_suggestions() {
    let report = load("lua-references").health();
    assert!(report.defects.is_empty(), "{report:?}");
    assert!(report.coverage.iter().any(|note| note.contains("lua.")));
    assert!(report.unused.is_empty());
}
