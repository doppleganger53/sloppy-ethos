use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use ethos_model::{crc16, Model, ReferenceStatus};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(format!("{name}.bin"))
}
fn cli(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ethos-model"))
        .args(args)
        .output()
        .unwrap()
}
fn json_output(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn commands_agree_on_fixture_comparison_preview_and_file() {
    let before = fixture("throttle-before");
    let after = fixture("throttle-after");
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("backup file.bin");
    fs::copy(&before, &input).unwrap();
    let output = tmp.path().join("separate repaired.bin");
    let view = json_output(cli(&[
        "inspect".as_ref(),
        input.as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(view["sensors"].as_array().unwrap().len(), 4);
    let diffs = json_output(cli(&[
        "diff".as_ref(),
        input.as_ref(),
        after.as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(
        diffs["differences"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["path"].as_str().unwrap().ends_with(".application_id"))
            .count(),
        4
    );
    let edits = [
        "--set", "0:-:6802", "--set", "1:-:6802", "--set", "2:-:6802", "--set", "3:-:6802",
        "--json",
    ];
    let mut args = vec!["preview".as_ref(), input.as_ref()];
    args.extend(edits.iter().map(std::ffi::OsStr::new));
    let preview = json_output(cli(&args));
    assert_eq!(preview["changes"].as_array().unwrap().len(), 4);
    let mut args = vec![
        "repair".as_ref(),
        input.as_ref(),
        "--output".as_ref(),
        output.as_ref(),
    ];
    args.extend(edits.iter().map(std::ffi::OsStr::new));
    assert_eq!(json_output(cli(&args))["changes"], preview["changes"]);
    assert_eq!(fs::read(&output).unwrap(), fs::read(&after).unwrap());
    assert!(!cli(&args).status.success());
    assert_eq!(fs::read(&input).unwrap(), fs::read(&before).unwrap());
    assert!(!cli(&[
        "preview".as_ref(),
        input.as_ref(),
        "--field".as_ref(),
        "model.name=Foo".as_ref(),
    ])
    .status
    .success());
    let bytes = json_output(cli(&[
        "bytes".as_ref(),
        input.as_ref(),
        "telemetry.sensors[0].application_id".as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(bytes["bytes"], serde_json::json!([3, 104]));
}
#[test]
fn bad_version_and_existing_source_are_protected() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("bad format.bin");
    let mut bad = fs::read(fixture("default")).unwrap();
    bad[7] = 29;
    fs::write(&file, bad).unwrap();
    let out = cli(&["inspect".as_ref(), file.as_ref(), "--json".as_ref()]);
    assert!(!out.status.success());
    let d: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert!(d["error"].as_str().unwrap().contains("bad format.bin"));
    assert!(d["error"].as_str().unwrap().contains("header.format"));
    let src = tmp.path().join("original.bin");
    fs::copy(fixture("throttle-before"), &src).unwrap();
    let out = cli(&[
        "repair".as_ref(),
        src.as_ref(),
        "--output".as_ref(),
        src.as_ref(),
        "--set".as_ref(),
        "0:-:6802".as_ref(),
    ]);
    assert!(!out.status.success());
    assert_eq!(
        fs::read(&src).unwrap(),
        fs::read(fixture("throttle-before")).unwrap()
    );
}

#[test]
fn inspect_marks_opaque_and_unresolved_enums_explicitly() {
    let out = cli(&["inspect".as_ref(), fixture("default").as_ref()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let airframe = text
        .lines()
        .find(|line| line.contains("model.airframe_options"))
        .expect("airframe_options line");
    assert!(airframe.ends_with("[opaque]"), "{airframe}");
    let failsafe = text
        .lines()
        .find(|line| line.contains("rf.modules[0].failsafe_mode"))
        .expect("failsafe_mode line");
    assert!(failsafe.ends_with("[unresolved enum]"), "{failsafe}");
}

fn write_backup(root: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

fn write_backup_zip(root: &Path, relative: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut archive = ZipWriter::new(fs::File::create(&path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
    path
}

fn update_model(mut bytes: Vec<u8>, name: Option<&str>, runtime: Option<u32>) -> Vec<u8> {
    let model = Model::parse(&bytes).unwrap();
    if let Some(name) = name {
        let range = model.field("model.name").unwrap().range.clone();
        let length = u8::try_from(name.len()).unwrap();
        bytes.splice(range, std::iter::once(length).chain(name.bytes()));
    }
    if let Some(runtime) = runtime {
        let start = bytes.len() - 4;
        bytes[start..].copy_from_slice(&runtime.to_le_bytes());
    }
    refresh_model_envelope(&mut bytes);
    bytes
}

fn refresh_model_envelope(bytes: &mut [u8]) {
    let size = u32::try_from(bytes.len() - 16).unwrap();
    bytes[8..12].copy_from_slice(&size.to_le_bytes());
    let crc = crc16(&bytes[16..]);
    bytes[14..16].copy_from_slice(&crc.to_le_bytes());
}

fn broken_health_fixture() -> Vec<u8> {
    let original = Model::open(&fixture("layout-references")).unwrap();
    let duplicate = original
        .paste_sensor(&original.copy_sensor(0).unwrap())
        .unwrap();
    let mut bytes = duplicate.to_bytes();
    let source = &duplicate.field("timers[0].start_condition").unwrap().range;
    bytes[source.start + 2..source.end].copy_from_slice(&99u16.to_le_bytes());
    refresh_model_envelope(&mut bytes);
    bytes
}

fn graph_json(file: &Path, target: Option<&str>) -> Value {
    let mut args = vec!["graph".as_ref(), file.as_os_str(), "--json".as_ref()];
    if let Some(target) = target {
        args.extend(["--target", target].map(std::ffi::OsStr::new));
    }
    json_output(cli(&args))
}

#[test]
fn full_graph_uses_desktop_relationships_and_keeps_isolated_objects() {
    let file = fixture("curve-library");
    let graph = Model::open(&file).unwrap().dependencies();
    let report = graph_json(&file, None);
    assert!(report["target"].is_null());
    let edges = report["edges"].as_array().unwrap();
    assert_eq!(edges.len(), graph.links.len());
    for (edge, link) in edges.iter().zip(&graph.links) {
        assert_eq!(edge["from"], link.owner);
        assert_eq!(edge["to"], link.target);
        assert_eq!(edge["field"], link.field);
        assert_eq!(
            edge["status"],
            match link.status {
                ReferenceStatus::Resolved => "resolved",
                ReferenceStatus::Missing => "missing",
                ReferenceStatus::Unknown => "unresolved",
            }
        );
    }
    let nodes = report["nodes"].as_array().unwrap();
    for path in graph.names.keys() {
        assert!(nodes
            .iter()
            .any(|node| node["path"] == *path && node["label"] == graph.label(path)));
    }
    let report = graph_json(&fixture("curve"), Some("curves[0]"));
    assert_eq!(
        report["nodes"],
        serde_json::json!([{"path": "curves[0]", "label": "Bench rate (curves[0])"}])
    );
    assert_eq!(report["edges"], serde_json::json!([]));
    assert!(!report["coverage"].as_array().unwrap().is_empty());
}

#[test]
fn targeted_graph_follows_multi_hop_references_in_both_directions() {
    let file = fixture("layout-references");
    let sensor = "telemetry.sensors[1]";
    let timer = "timers[0]";
    let widget = "screens[0].widgets[1]";
    let expected = serde_json::json!([
        {"from": timer, "to": sensor, "field": "timers[0].start_condition", "status": "resolved"},
        {"from": widget, "to": timer, "field": "screens[0].widgets[1].source", "status": "resolved"}
    ]);
    for target in [sensor, timer, widget] {
        let report = graph_json(&file, Some(target));
        assert_eq!(report["target"], target);
        assert_eq!(report["edges"], expected);
        assert_eq!(report["nodes"].as_array().unwrap().len(), 3);
        assert!(report["coverage"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note.as_str().unwrap().contains("opaque settings")));
    }
    let out = cli(&[
        "graph".as_ref(),
        file.as_ref(),
        "--target".as_ref(),
        sensor.as_ref(),
    ]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("Value (screens[0].widgets[1]) -> Ref timer (timers[0])"));
    assert!(text.contains("Ref timer (timers[0]) -> Repeated (telemetry.sensors[1])"));
    assert!(text.contains("Coverage"));
}

#[test]
fn targeted_graph_preserves_cycle_edges_without_following_side_branches() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("timer-cycle.bin");
    let model = Model::open(&fixture("layout-references")).unwrap();
    let mut bytes = model.to_bytes();
    let mut patches = [
        ("timers[0].reset_condition", [21, 0, 1, 0]),
        ("timers[1].reset_condition", [21, 0, 0, 0]),
        ("timers[1].start_condition", [22, 0, 0, 0]),
    ]
    .map(|(path, value)| (model.field(path).unwrap().range.clone(), value));
    patches.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, value) in patches {
        bytes.splice(range, value);
    }
    refresh_model_envelope(&mut bytes);
    fs::write(&file, bytes).unwrap();

    for target in ["telemetry.sensors[1]", "screens[0].widgets[1]"] {
        let report = graph_json(&file, Some(target));
        let edges = report["edges"].as_array().unwrap();
        for (from, to) in [("timers[0]", "timers[1]"), ("timers[1]", "timers[0]")] {
            assert_eq!(
                edges
                    .iter()
                    .filter(|edge| edge["from"] == from && edge["to"] == to)
                    .count(),
                1
            );
        }
        let has_side_branch = report["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["path"] == "telemetry.sensors[0]");
        assert_eq!(has_side_branch, target == "screens[0].widgets[1]");
    }
}

#[test]
fn graph_distinguishes_missing_unresolved_and_invalid_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("missing-sensor.bin");
    let original = broken_health_fixture();
    fs::write(&file, &original).unwrap();
    for (file, target, status) in [
        (&file, "telemetry.sensors[99]", "missing"),
        (
            &fixture("category-multi-channel"),
            "trims[65535]",
            "unresolved",
        ),
    ] {
        let report = graph_json(file, Some(target));
        assert_eq!(report["edges"][0]["to"], target);
        assert_eq!(report["edges"][0]["status"], status);
        assert!(report["nodes"].as_array().unwrap().iter().any(|node| {
            node["path"] == target && node["label"] == format!("{target} ({status})")
        }));
    }
    let out = cli(&[
        "graph".as_ref(),
        file.as_ref(),
        "--target".as_ref(),
        "timers[999]".as_ref(),
        "--json".as_ref(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(
        error["error"],
        "timers[999]: unknown dependency object path"
    );
    assert_eq!(fs::read(&file).unwrap(), original);
}

#[test]
fn health_reports_known_defects_without_writing_and_distinguishes_input_errors() {
    let clean = json_output(cli(&[
        "health".as_ref(),
        fixture("default").as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(clean["defects"], serde_json::json!([]));
    assert!(clean["coverage"].is_array() && clean["unused"].is_array());

    let tmp = tempfile::tempdir().unwrap();
    let bytes = broken_health_fixture();
    let path = write_backup(tmp.path(), "broken.bin", &bytes);
    let output = cli(&["health".as_ref(), path.as_ref(), "--json".as_ref()]);
    assert_eq!(output.status.code(), Some(3));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let defects = report["defects"].as_array().unwrap();
    assert!(defects
        .iter()
        .any(|d| d["kind"] == "duplicate_sport_key" && d["slots"] == serde_json::json!([0, 2])));
    assert!(defects.iter().any(|d| d["kind"] == "missing_reference"
        && d["field"] == "timers[0].start_condition"
        && d["target"] == "telemetry.sensors[99]"));
    let output = cli(&["health".as_ref(), path.as_ref()]);
    assert_eq!(output.status.code(), Some(3));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("S.Port") && text.contains("telemetry.sensors[99]"),
        "{text}"
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);

    let invalid = write_backup(tmp.path(), "invalid.bin", &[]);
    let output = cli(&["health".as_ref(), invalid.as_ref(), "--json".as_ref()]);
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert!(error["error"].as_str().unwrap().contains("invalid.bin"));
    assert_eq!(cli(&["health".as_ref()]).status.code(), Some(2));
}

#[test]
fn folder_health_checks_each_backup_and_preserves_partial_results() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let args = ["health".as_ref(), root.as_os_str(), "--json".as_ref()];
    assert_eq!(cli(&args).status.code(), Some(1));

    // A readable model with a partially decoded region only has coverage notes.
    let original = Model::open(&fixture("throttle-before")).unwrap();
    let mut bytes = original.to_bytes();
    bytes[original.sensors()[0].range.start] = 0xee;
    let crc = crc16(&bytes[16..]);
    bytes[14..16].copy_from_slice(&crc.to_le_bytes());
    write_backup(root, "2026-06-01/radio/models/nested/partial.bin", &bytes);
    let report = json_output(cli(&args));
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert!(!report["models"][0]["report"]["coverage"]
        .as_array()
        .unwrap()
        .is_empty());

    let broken = broken_health_fixture();
    write_backup(root, "2026-06-01/scripts/unrelated.bin", &broken);
    let archive = write_backup_zip(
        root,
        "ETHOS_20260610-2004.zip",
        &[
            ("models/broken.bin", &broken),
            ("models/partial.bin", &bytes),
            ("scripts/unrelated.bin", &broken),
        ],
    );
    let saved = fs::read(&archive).unwrap();
    let output = cli(&args);
    assert_eq!(output.status.code(), Some(3));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let models = report["models"].as_array().unwrap();
    assert_eq!(models.len(), 3);
    assert_eq!(models[1]["date"], "2026-06-10 20:04:00");
    assert_eq!(models[1]["model"]["archive_member"], "models/broken.bin");
    assert!(!models[1]["report"]["defects"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(report["warnings"], serde_json::json!([]));

    bytes[7] = 29;
    write_backup(root, "2026-06-11/radio/models/old.bin", &bytes);
    let output = cli(&args);
    assert_eq!(output.status.code(), Some(1));
    let incomplete: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(incomplete["models"], report["models"]);
    assert!(incomplete["warnings"][0]
        .as_str()
        .unwrap()
        .contains("old.bin"));
    assert_eq!(fs::read(&archive).unwrap(), saved);
}

#[test]
fn timeline_reports_nested_backups_renames_runtime_and_telemetry() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let before = fs::read(fixture("throttle-before")).unwrap();
    let after = fs::read(fixture("throttle-after")).unwrap();
    let runtime = update_model(before.clone(), None, Some(45));
    let renamed = update_model(runtime.clone(), Some("Bench 2"), None);
    let changed = update_model(after, Some("Bench 2"), Some(45));
    let reordered = update_model(
        fs::read(fixture("throttle-reordered")).unwrap(),
        Some("Bench 2"),
        Some(45),
    );
    let backups = [
        ("suite/2026-06-04 180000/radio/models/bench2.bin", &changed),
        ("weekly/2026-04-10/radio/models/bench.bin", &before),
        ("suite/2026-06-12/radio/models/bench2.bin", &reordered),
        ("suite/2026-06-02/radio/models/bench2.bin", &renamed),
        ("weekly/2026-05-06/radio/models/bench.bin", &runtime),
    ];
    let paths: Vec<_> = backups
        .iter()
        .map(|(relative, bytes)| write_backup(root, relative, bytes))
        .collect();
    let args = [
        "timeline".as_ref(),
        root.as_os_str(),
        "--model".as_ref(),
        "bench.bin".as_ref(),
    ];
    let out = cli(&args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("No visible setting changes."), "{text}");
    assert!(text.contains("--include-runtime"), "{text}");
    assert!(text.contains("6803 -> 6802"), "{text}");
    assert!(text.contains("Moved"), "{text}");
    assert!(text.contains("2026-04-10 -> 2026-05-06"), "{text}");

    let mut args = args.to_vec();
    args.push("--json".as_ref());
    let report = json_output(cli(&args));
    let snapshots = report["snapshots"].as_array().unwrap();
    assert_eq!(snapshots.len(), 5);
    for (snapshot, date) in snapshots.iter().zip([
        "2026-04-10",
        "2026-05-06",
        "2026-06-02",
        "2026-06-04",
        "2026-06-12",
    ]) {
        assert!(snapshot["date"].as_str().unwrap().starts_with(date));
        assert_eq!(snapshot["status"], "matched");
    }
    assert_eq!(snapshots[2]["model"]["name"], "Bench 2");
    let changes = report["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 4);
    assert_eq!(changes[0]["differences"], serde_json::json!([]));
    assert_eq!(changes[0]["hidden_runtime"], 1);
    assert!(changes[1]["differences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["path"] == "model.name" && d["after"] == "Bench 2"));
    let telemetry = changes[2]["differences"].as_array().unwrap();
    assert_eq!(telemetry.len(), 4);
    assert!(telemetry.iter().all(|d| {
        d["path"].as_str().unwrap().ends_with(".application_id")
            && d["before"] == "6803"
            && d["after"] == "6802"
    }));
    assert!(changes[3]["differences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["path"].as_str().unwrap().ends_with(".order") && d["kind"] == "moved"));

    args.push("--include-runtime".as_ref());
    let with_runtime = json_output(cli(&args));
    let runtime_change = &with_runtime["changes"][0];
    assert_eq!(runtime_change["hidden_runtime"], 0);
    assert_eq!(runtime_change["differences"][0]["path"], "model.runtime");
    assert_eq!(runtime_change["differences"][0]["after"], "45");
    for (path, (_, bytes)) in paths.iter().zip(backups) {
        assert_eq!(&fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn timeline_lists_candidates_and_accepts_explicit_confirmation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let before = fs::read(fixture("throttle-before")).unwrap();
    let mut args = vec![
        "timeline".as_ref(),
        root.as_os_str(),
        "--model".as_ref(),
        "bench.bin".as_ref(),
    ];
    write_backup(root, "2026-04-10/radio/models/bench.bin", &before);
    for (file, name) in [("bench-a", "Bench A"), ("bench-b", "Bench B")] {
        write_backup(
            root,
            &format!("2026-05-06/radio/models/{file}.bin"),
            &update_model(before.clone(), Some(name), None),
        );
    }
    let output = cli(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains("Ambiguous match"), "{output}");
    assert!(output.contains("--select 1=0"), "{output}");
    assert!(output.contains("--select 1=1"), "{output}");
    args.push("--json".as_ref());
    let ambiguous = json_output(cli(&args));
    assert_eq!(ambiguous["snapshots"][1]["status"], "ambiguous");
    assert_eq!(
        ambiguous["snapshots"][1]["candidates"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(ambiguous["changes"], serde_json::json!([]));

    let candidates = ambiguous["snapshots"][1]["candidates"].as_array().unwrap();
    let selection = format!("1={}", candidates[1]["model_index"]);
    args.extend(["--select".as_ref(), std::ffi::OsStr::new(&selection)]);
    let selected = json_output(cli(&args));
    assert_eq!(selected["snapshots"][1]["status"], "matched");
    assert_eq!(selected["snapshots"][1]["model"], candidates[1]["model"]);
    assert_eq!(selected["changes"].as_array().unwrap().len(), 1);

    args.push("--select".as_ref());
    args.push("1=0".as_ref());
    let repeated = cli(&args);
    assert!(!repeated.status.success());
    let error: Value = serde_json::from_slice(&repeated.stderr).unwrap();
    assert!(error["error"]
        .as_str()
        .unwrap()
        .contains("supply only one --select per snapshot"));
}

#[test]
fn timeline_reads_dated_zip_members_and_loose_models_together() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let before = fs::read(fixture("throttle-before")).unwrap();
    let after = fs::read(fixture("throttle-after")).unwrap();
    let mut old_format = before.clone();
    old_format[7] = 29;
    let first = write_backup_zip(
        root,
        "z-old/ETHOS_20260610-2004.zip",
        &[
            ("X20PROAW/flash/models/bench.bin", &before),
            ("X20PROAW/flash/models/old.bin", &old_format),
        ],
    );
    let second = write_backup_zip(
        root,
        "a-new/ETHOS_202606102115_7DD8.zip",
        &[("models/bench.bin", &after)],
    );
    let scripts = write_backup_zip(
        root,
        "ETHOS_20260611-2004.zip",
        &[("SD/scripts/sample.bin", &before)],
    );
    let loose = write_backup(root, "2026-06-12/radio/models/bench.bin", &after);
    let paths = [&first, &second, &scripts, &loose];
    let original: Vec<_> = paths.iter().map(|path| fs::read(path).unwrap()).collect();
    let args = [
        "timeline".as_ref(),
        root.as_os_str(),
        "--model".as_ref(),
        "Bench".as_ref(),
    ];
    let output = cli(&args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("old.bin") && stderr.contains("header.format"));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.lines().any(|line| {
            line.contains("ETHOS_20260610-2004.zip")
                && line.contains("X20PROAW/flash/models/bench.bin")
        }),
        "{stdout}"
    );
    assert!(stdout.contains("6803 -> 6802"), "{stdout}");
    assert!(!stdout.contains("sample.bin"), "{stdout}");

    let mut args = args.to_vec();
    args.push("--json".as_ref());
    let report = json_output(cli(&args));
    let snapshots = report["snapshots"].as_array().unwrap();
    assert_eq!(snapshots.len(), 3, "{report}");
    for (snapshot, (path, date)) in snapshots.iter().zip([
        (&first, "2026-06-10 20:04:00"),
        (&second, "2026-06-10 21:15:00"),
        (&loose, "2026-06-12"),
    ]) {
        assert_eq!(snapshot["date"], date);
        assert_eq!(snapshot["status"], "matched");
        assert_eq!(
            Path::new(snapshot["model"]["path"].as_str().unwrap()),
            path.as_path()
        );
    }
    assert_eq!(
        snapshots[0]["model"]["archive_member"],
        "X20PROAW/flash/models/bench.bin"
    );
    assert_eq!(snapshots[1]["model"]["archive_member"], "models/bench.bin");
    assert!(snapshots[2]["model"].get("archive_member").is_none());
    let changes = report["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2, "{report}");
    assert_eq!(changes[0]["earlier"], snapshots[0]["model"]);
    assert_eq!(changes[0]["later"], snapshots[1]["model"]);
    assert_eq!(changes[1]["later"], snapshots[2]["model"]);
    assert_eq!(changes[1]["differences"], serde_json::json!([]));
    assert_eq!(
        changes[0]["differences"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["before"] == "6803" && d["after"] == "6802")
            .count(),
        4
    );
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            let warning = warning.as_str().unwrap();
            warning.contains("old.bin") && warning.contains("header.format")
        }));
    args[3] = "ETHOS_20260610-2004.zip::X20PROAW/flash/models/bench.bin".as_ref();
    let qualified = json_output(cli(&args));
    assert_eq!(qualified["changes"], report["changes"]);

    args[3] = "ETHOS_20260610-2004.zip::X20PROAW/flash/models/old.bin".as_ref();
    let legacy = cli(&args);
    assert!(!legacy.status.success());
    let legacy_error: Value = serde_json::from_slice(&legacy.stderr).unwrap();
    assert!(legacy_error["error"]
        .as_str()
        .unwrap()
        .contains("header.format: unsupported 0.1.29"));

    for (path, bytes) in paths.into_iter().zip(original) {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn timeline_shows_distinct_candidates_inside_one_archive() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let before = fs::read(fixture("throttle-before")).unwrap();
    let after = fs::read(fixture("throttle-after")).unwrap();
    write_backup_zip(
        root,
        "ETHOS_20260610-2004.zip",
        &[("models/bench.bin", &before)],
    );
    write_backup_zip(
        root,
        "ETHOS_202606102115_7DD8.zip",
        &[
            ("first/models/bench.bin", &before),
            ("second/models/bench.bin", &after),
        ],
    );

    let mut args = vec![
        "timeline".as_ref(),
        root.as_os_str(),
        "--model".as_ref(),
        "bench.bin".as_ref(),
    ];
    let output = cli(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains("Ambiguous match"), "{output}");
    for member in ["first/models/bench.bin", "second/models/bench.bin"] {
        assert!(
            output
                .lines()
                .any(|line| line.contains("--select") && line.contains(member)),
            "{output}"
        );
    }
    args.push("--json".as_ref());
    let ambiguous = json_output(cli(&args));
    assert!(ambiguous["changes"].as_array().unwrap().is_empty());
    let candidates = ambiguous["snapshots"][1]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);
    let second = candidates
        .iter()
        .find(|c| c["model"]["archive_member"] == "second/models/bench.bin")
        .unwrap();
    let selection = format!("1={}", second["model_index"]);
    args.extend(["--select".as_ref(), std::ffi::OsStr::new(&selection)]);
    let selected = json_output(cli(&args));
    assert_eq!(selected["snapshots"][1]["model"], second["model"]);
    assert!(selected["changes"][0]["differences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["path"].as_str().unwrap().ends_with(".application_id")));
}

#[test]
fn timeline_accepts_any_candidate_for_a_path_qualified_selector() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let before = fs::read(fixture("throttle-before")).unwrap();
    let after = fs::read(fixture("throttle-after")).unwrap();
    write_backup_zip(
        root,
        "ETHOS_20260610-2004.zip",
        &[
            ("first/models/bench.bin", &before),
            ("second/models/bench.bin", &after),
            ("third/models/other.bin", &before),
        ],
    );
    let args = [
        "timeline".as_ref(),
        root.as_os_str(),
        "--model".as_ref(),
        "models/bench.bin".as_ref(),
        "--json".as_ref(),
    ];
    let ambiguous = json_output(cli(&args));
    let snapshot = &ambiguous["snapshots"][0];
    assert_eq!(snapshot["status"], "ambiguous");
    let candidates = snapshot["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);

    let mut args = args.to_vec();
    args.extend([
        std::ffi::OsStr::new("--select"),
        std::ffi::OsStr::new("0=1"),
    ]);
    let selected = json_output(cli(&args));
    assert_eq!(selected["snapshots"][0]["model"], candidates[1]["model"]);
    assert_eq!(
        selected["snapshots"][0]["model"]["archive_member"],
        "second/models/bench.bin"
    );

    *args.last_mut().unwrap() = "0=2".as_ref();
    let rejected = cli(&args);
    assert!(!rejected.status.success());
    let error: Value = serde_json::from_slice(&rejected.stderr).unwrap();
    assert!(error["error"]
        .as_str()
        .unwrap()
        .contains("conflicts with the selected model path"));
}

#[test]
fn fleet_find_separates_matched_unaffected_and_unreadable_without_modifying_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();

    let throttle_before = fs::read(fixture("throttle-before")).unwrap();
    let throttle_after = fs::read(fixture("throttle-after")).unwrap();
    let layout_refs = fs::read(fixture("layout-references")).unwrap();
    let id_conflict = fs::read(fixture("id-conflict")).unwrap();
    let mixed_before = fs::read(fixture("mixed-telemetry-before")).unwrap();
    let default = fs::read(fixture("default")).unwrap();

    let mut x20rs = throttle_before.clone();
    x20rs[12..14].copy_from_slice(&0x1581u16.to_le_bytes());

    let mut old_format = throttle_before.clone();
    old_format[7] = 29;

    let files = [
        write_backup(root, "throttle-before.bin", &throttle_before),
        write_backup(root, "throttle-after.bin", &throttle_after),
        write_backup(root, "nested/layout-references.bin", &layout_refs),
        write_backup(root, "id-conflict.bin", &id_conflict),
        write_backup(root, "mixed-telemetry-before.bin", &mixed_before),
        write_backup(root, "default.bin", &default),
        write_backup(root, "x20rs-before.bin", &x20rs),
        write_backup(
            root,
            "2026-06-10/radio/models/backup-model.bin",
            &throttle_before,
        ),
        write_backup(root, "2026-06-10/radio/radio.bin", b"radio state"),
        write_backup(root, "2026-06-10/scripts/tool.bin", b"script data"),
        write_backup(root, "old-format.bin", &old_format),
        write_backup(root, "corrupt.bin", b"not a model"),
        write_backup_zip(
            root,
            "ETHOS_20260610-2004.zip",
            &[("models/archived-before.bin", &throttle_before)],
        ),
        write_backup_zip(
            root,
            "scripts-only.zip",
            &[("SD/scripts/sample.bin", &throttle_before)],
        ),
        write_backup(root, "notes.txt", b"plain text"),
    ];
    let originals: Vec<_> = files.iter().map(|path| fs::read(path).unwrap()).collect();

    let text_out = cli(&[
        "fleet-find".as_ref(),
        root.as_os_str(),
        "--physical-id".as_ref(),
        "03".as_ref(),
        "--application-id".as_ref(),
        "6803".as_ref(),
    ]);
    assert!(
        text_out.status.success(),
        "{}",
        String::from_utf8_lossy(&text_out.stderr)
    );
    let text = String::from_utf8(text_out.stdout).unwrap();
    assert!(
        text.contains("Matched models (7):"),
        "expected 7 matched models:\n{text}"
    );
    assert!(
        text.contains("Unaffected models (2):"),
        "expected 2 unaffected models:\n{text}"
    );
    assert!(
        text.contains("Unreadable or unsupported files (2):"),
        "expected 2 unreadable/unsupported files:\n{text}"
    );
    assert!(text.contains("Repeated"), "{text}");
    assert!(text.contains("module 1, band 1, route 00, sub 2"), "{text}");
    assert!(text.contains("Twin"), "{text}");
    assert!(text.contains("[read only]"), "{text}");
    assert!(text.contains("[Unsupported] old-format.bin"), "{text}");
    assert!(text.contains("[Unreadable] corrupt.bin"), "{text}");
    assert!(!text.contains("scripts-only.zip"), "{text}");
    assert!(!text.contains("notes.txt"), "{text}");

    let report = json_output(cli(&[
        "fleet-find".as_ref(),
        root.as_os_str(),
        "--physical-id".as_ref(),
        "03".as_ref(),
        "--application-id".as_ref(),
        "6803".as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(report["matched"].as_array().unwrap().len(), 7);
    assert_eq!(report["unaffected"].as_array().unwrap().len(), 2);
    assert_eq!(report["unreadable"].as_array().unwrap().len(), 2);

    let layout_entry = report["matched"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| {
            entry["path"]
                .as_str()
                .unwrap()
                .ends_with("layout-references.bin")
        })
        .unwrap();
    assert_eq!(layout_entry["matches"][0]["slot"], 0);
    assert_eq!(layout_entry["matches"][0]["name"], "Repeated");
    assert_eq!(layout_entry["matches"][0]["sub_id"], 2);

    let throttle_entry = report["matched"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| {
            entry["path"]
                .as_str()
                .unwrap()
                .ends_with("throttle-before.bin")
        })
        .unwrap();
    assert_eq!(throttle_entry["editable"], true);
    assert_eq!(throttle_entry["matches"][0]["unit"], "A");

    let narrowed = json_output(cli(&[
        "fleet-find".as_ref(),
        root.as_os_str(),
        "--physical-id".as_ref(),
        "03".as_ref(),
        "--module".as_ref(),
        "1".as_ref(),
        "--sub-id".as_ref(),
        "2".as_ref(),
        "--json".as_ref(),
    ]));
    assert_eq!(narrowed["matched"].as_array().unwrap().len(), 1);
    assert_eq!(narrowed["matched"][0]["matches"][0]["name"], "Repeated");

    let missing_ids = cli(&["fleet-find".as_ref(), root.as_os_str(), "--json".as_ref()]);
    assert!(!missing_ids.status.success());
    let err: Value = serde_json::from_slice(&missing_ids.stderr).unwrap();
    assert!(err["error"]
        .as_str()
        .unwrap()
        .contains("Supply a Physical ID, an Application ID, or both."));

    for (path, bytes) in files.iter().zip(originals) {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
