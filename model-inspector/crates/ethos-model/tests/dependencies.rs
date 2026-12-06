use ethos_model::{crc16, Model, ReferenceStatus};
use std::path::Path;

fn load(name: &str) -> Model {
    Model::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../fixtures/{name}.bin")))
        .unwrap()
}

fn patch(model: &Model, path: &str, value: &[u8]) -> Model {
    let mut bytes = model.to_bytes();
    bytes[model.field(path).unwrap().range.clone()].copy_from_slice(value);
    let crc = crc16(&bytes[16..]);
    bytes[14..16].copy_from_slice(&crc.to_le_bytes());
    Model::parse(&bytes).unwrap()
}

#[test]
fn distinguishes_output_numbers_from_slots_and_ignores_widget_padding() {
    let model = load("category-multi-channel");
    let graph = model.dependencies();
    assert_eq!(graph.label("channels[5]"), "Roll (channels[5])");
    assert!(graph.incoming["channels[5]"].contains("mixes[0]"));
    assert!(graph
        .links
        .iter()
        .any(|l| l.field == "mixes[0].channels[0].index" && l.target == "channels[5]"));
    // Native throttle mixes can encode 0xffff. Do not report a missing trim.
    assert!(graph.links.iter().any(|l| l.field == "mixes[3].parameters"
        && l.target == "trims[65535]"
        && l.status == ReferenceStatus::Unknown));
    assert!(model.health().defects.is_empty());

    let widget = "screens[1].widgets[0]";
    let model = patch(
        &load("channels-widget"),
        "screens[1].widgets[0].channels[4]",
        &[99],
    );
    let graph = model.dependencies();
    assert_eq!(graph.outgoing[widget].len(), 4);
    assert!(graph.outgoing[widget].contains("channels[0]"));
    assert!(graph.outgoing[widget].contains("channels[3]"));
    assert!(model.health().defects.is_empty());
    let broken = patch(&model, "screens[1].widgets[0].channels[0]", &[65]);
    assert_eq!(
        broken.dependencies().label("channels[64]"),
        "channels[64] (missing)"
    );
}

#[test]
fn links_mode_specific_trims_and_verified_channel_spans() {
    let graph = load("extra-trim-flight").dependencies();
    assert!(graph.incoming["flight_modes[0]"].contains("extra_trims[0]"));
    assert!(graph.incoming["trims[0]"].contains("cross_trims[0]"));
    assert!(!load("extra-trim-custom")
        .dependencies()
        .links
        .iter()
        .any(|l| l.field == "extra_trims[0].lines[0].value"));
    let graph = load("rf-ppm-last-four").dependencies();
    assert_eq!(graph.outgoing["rf.modules[1]"].len(), 4);
    assert!(graph.incoming["channels[63]"].contains("rf.modules[1]"));
    assert!(load("trainer-slave-count-min").dependencies().outgoing["trainer"].len() >= 4);
}

#[test]
fn multiple_fields_can_link_the_same_pair_and_unreferenced_curves_are_informational() {
    let graph = load("curve-library").dependencies();
    let fields: Vec<_> = graph
        .links
        .iter()
        .filter(|l| l.target == "curves[0]")
        .map(|l| l.field.as_str())
        .collect();
    assert_eq!(
        fields,
        [
            "mixes[0].actions[1].curve.default",
            "mixes[0].actions[1].curve.rates[0].curve"
        ]
    );
    let curve = load("curve");
    assert!(!curve.dependencies().incoming.contains_key("curves[0]"));
    let report = curve.health();
    assert!(report.defects.is_empty());
    assert_eq!(report.unused, ["curves[0]"]);
}

#[test]
fn identifies_external_timer_files_and_unresolved_module_selectors() {
    let field = "timers[0].audio_actions";
    assert!(load("timer-audio-three")
        .dependencies()
        .notes
        .iter()
        .any(|n| n.contains(field)));
    assert!(!load("timer-audio-one")
        .dependencies()
        .notes
        .iter()
        .any(|n| n.contains(field)));
    assert!(
        load("timer-widget").dependencies().incoming["timers[0]"].contains("screens[1].widgets[0]")
    );
    let graph = patch(&load("sf-set-failsafe"), "functions[0].module", &[3]).dependencies();
    assert!(graph
        .notes
        .iter()
        .any(|n| n.contains("functions[0].module")));
}

#[test]
fn incomplete_collections_and_external_lua_are_unknown() {
    let model = patch(
        &load("layout-references"),
        "telemetry.sensors[1].variant",
        &[127],
    );
    let graph = model.dependencies();
    assert!(!model.warnings().is_empty());
    assert!(graph
        .links
        .iter()
        .any(|l| l.field == "timers[0].start_condition" && l.status == ReferenceStatus::Unknown));
    assert!(model.health().defects.is_empty());
    assert!(graph.unused.is_empty());

    let field = "screens[0].widgets[1].source";
    let model = patch(&load("lua-references"), field, &[29, 0, 0, 0]);
    let graph = model.dependencies();
    assert!(graph.incoming["lua.sources[0]"].contains("screens[0].widgets[1]"));
    assert_eq!(graph.label("lua.sources[0]"), "FxSrc (lua.sources[0])");
    let graph = patch(&model, field, &[29, 0, 1, 0]).dependencies();
    assert_eq!(graph.label("lua.sources[1]"), "lua.sources[1] (unresolved)");
    assert!(graph.notes.iter().any(|n| n.contains("external Lua")));
    let graph = patch(&model, field, &[28, 0, 1, 0]).dependencies();
    assert!(graph
        .notes
        .iter()
        .any(|n| n.contains(field) && n.contains("Category 28")));
}
