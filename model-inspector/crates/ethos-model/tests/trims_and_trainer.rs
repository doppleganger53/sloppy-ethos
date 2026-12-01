use ethos_model::{Model, Value};
use std::{fs, path::Path};
fn fixture(id: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{id}.bin")),
    )
    .unwrap()
}
fn model(id: &str) -> Model {
    let m = Model::parse(&fixture(id)).unwrap();
    assert!(m.warnings().is_empty(), "{id}: {:?}", m.warnings());
    m
}
#[test]
fn independent_extra_trim_controls_preserve_the_settings_that_follow() {
    for (file, path) in [
        ("extra-trim-name", "extra_trims[0].name"),
        ("extra-trim-up", "extra_trims[0].trigger_up"),
        ("extra-trim-down", "extra_trims[0].trigger_down"),
        ("extra-trim-medium", "extra_trims[0].step"),
        ("extra-trim-range-min", "extra_trims[0].range"),
        ("extra-trim-range-max", "extra_trims[0].range"),
    ] {
        let base = model("extra-trim");
        let target = model(file);
        assert_ne!(
            base.field(path).unwrap().value,
            target.field(path).unwrap().value,
            "{file}: {path}"
        );
    }
    for target_name in ["trim-range-min", "trim-range-max"] {
        let base = model("default");
        let target = model(target_name);
        assert_ne!(
            base.field("trims[0].range").unwrap().value,
            target.field("trims[0].range").unwrap().value
        );
    }
    let m = model("extra-trim");
    assert_eq!(
        m.field("extra_trims.count").unwrap().typed,
        Value::Integer(1)
    );
    assert!(!m.field("extra_trims[0].range").unwrap().editable);
    assert!(!m.field("extra_trims[0].trigger_up").unwrap().editable);
}
#[test]
fn native_slave_ranges_and_master_controls_are_shared_by_all_stored_links() {
    for base in ["trainer", "trainer-slave-cable"] {
        for link in ["bluetooth", "sbus", "cppm"] {
            let id = if base == "trainer" {
                format!("trainer-master-{link}")
            } else {
                format!("trainer-slave-{link}")
            };
            let decoded = model(&id);
            assert_ne!(
                decoded.field("trainer.link").unwrap().value,
                model(base).field("trainer.link").unwrap().value,
                "{id}"
            );
        }
    }
    for id in [
        "trainer-slave-span",
        "trainer-slave-upper-start",
        "trainer-slave-count-min",
        "trainer-slave-count-max",
    ] {
        let decoded = model(id);
        assert_ne!(
            decoded.field("trainer.channel_range").unwrap().value,
            model("trainer-slave-cable")
                .field("trainer.channel_range")
                .unwrap()
                .value,
            "{id}"
        );
    }
    let trainer = model("trainer");
    for (id, path) in [
        ("trainer-master-weight-min", "trainer.channels[0].weight"),
        ("trainer-master-weight-max", "trainer.channels[0].weight"),
        ("trainer-master-channel-off", "trainer.channels[0].mode"),
        ("trainer-master-channel-add", "trainer.channels[0].mode"),
        ("trainer-master-condition", "trainer.condition"),
        (
            "trainer-master-destination",
            "trainer.channels[0].destination",
        ),
    ] {
        assert_ne!(
            model(id).field(path).unwrap().value,
            trainer.field(path).unwrap().value,
            "{id}"
        );
    }
}

#[test]
fn per_flight_custom_and_off_trims_keep_the_following_telemetry_at_its_real_boundary() {
    for (id, raw) in [
        ("extra-trim-flight", 1),
        ("extra-trim-custom", 2),
        ("extra-trim-off", 3),
    ] {
        let m = model(id);
        assert!(
            matches!(m.field("extra_trims[0].mode").unwrap().typed,Value::Enum{raw:x,..} if x==raw)
        );
        assert_eq!(m.serialize(&[]).unwrap(), fixture(id));
    }
    let two = model("extra-trim-two");
    assert_eq!(two.field("extra_trims.count").unwrap().value, "2");
    assert_eq!(two.field("extra_trims[0].name").unwrap().value, "AZ");
    for root in ["extra-trim-sensors", "trainer-trim-sensors"] {
        let source = model(&format!("{root}-before"));
        assert_eq!(source.sensors().len(), 4);
        let props: Vec<_> = (0..4)
            .map(|slot| ethos_model::Edit {
                slot,
                physical_id: None,
                application_id: Some(0x6802),
            })
            .collect();
        assert_eq!(
            source.serialize(&props).unwrap(),
            fixture(&format!("{root}-after"))
        );
    }
}
