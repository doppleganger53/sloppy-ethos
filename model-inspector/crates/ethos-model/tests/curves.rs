use ethos_model::{compare, crc16, Model, Value};
use std::{fs, path::Path};
fn bytes(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(format!("{name}.bin")),
    )
    .unwrap()
}
fn open(name: &str) -> Model {
    let m = Model::parse(&bytes(name)).unwrap();
    assert!(m.warnings().is_empty(), "{name}: {:?}", m.warnings());
    m
}
fn field(m: &Model, path: &str) -> ethos_model::Field {
    m.fields()
        .into_iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("missing {path}"))
}
const POINTS: &str = "curves[0].points";

#[test]
fn curve_grids_smooth_and_point_diffs_decode_from_native_files() {
    for (left, right) in [
        ("curve-easy", "curve-maximum"),
        ("curve-maximum", "curve-easy"),
        ("curve-custom", "curve-smooth"),
        ("curve-smooth", "curve-custom"),
        ("curve-referenced", "curve-ref-five"),
        ("curve-ref-five", "curve-ref-two"),
        ("curve-ref-two", "curve-referenced"),
    ] {
        let target = open(right);
        let old = open(left);
        assert!(!field(&target, POINTS).value.is_empty());
        let diff = compare(&old, &target);
        assert!(diff.iter().any(|d| d.path.starts_with("curves[0].points[")));
        assert!(
            diff.iter().all(|d| d.path != POINTS),
            "summary duplicated individual points"
        );
    }
    let model = open("curve-custom");
    let mut irregular = bytes("curve-custom");
    let x = field(&model, "curves[0].points[0].x").range;
    assert_eq!(x.len(), 2);
    irregular[x.end - 1] = (-77i8) as u8;
    let crc = crc16(&irregular[16..]);
    irregular[14..16].copy_from_slice(&crc.to_le_bytes());
    let model = Model::parse(&irregular).unwrap();
    assert!(!field(&model, POINTS).editable);
    assert_eq!(model.serialize(&[]).unwrap(), irregular);
}

#[test]
fn expo_and_function_show_raw_enums_and_exact_numeric_scales() {
    let model = open("curve-expo");
    assert_eq!(
        field(&model, "curves[2].offset").typed,
        Value::FixedPoint {
            raw: -125,
            scale: 10
        }
    );
    assert!(!field(&model, "curves[2].offset").editable);
    let modes = open("curve-functions");
    for i in 0..7 {
        assert!(!field(&modes, &format!("curves[{i}].function"))
            .value
            .is_empty());
    }
}

#[test]
fn library_moves_and_deletion_decode_native_default_and_conditional_pointers() {
    let ref_path = "mixes[0].actions[1].curve.default";
    let rate_path = "mixes[0].actions[1].curve.rates[0].curve";
    for (before, after) in [
        ("curve-library", "curve-library-moved-one"),
        ("curve-library", "curve-library-moved"),
        ("curve-library-moved", "curve-library-deleted"),
    ] {
        let model = open(before);
        let expected = open(after);
        let diff = compare(&model, &expected);
        for path in [ref_path, rate_path] {
            assert!(
                diff.iter().any(|ch| ch.path == path
                    && ch.after.as_deref() == Some(&field(&expected, path).value)),
                "{path}: {diff:?}"
            );
        }
    }
    let m = open("curve-library");
    let src = field(&m, ref_path);
    assert_eq!(
        src.typed,
        Value::Reference {
            collection: "curves".into(),
            slot: 0
        }
    );
    assert_eq!(field(&open("curve-mix-inline"), ref_path).value, "Expo 0");
    assert_eq!(
        field(&open("curve-referenced"), ref_path).value,
        "Curve slot 0"
    );
}
