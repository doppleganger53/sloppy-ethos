//! Read-only fleet discovery and S.Port sensor identity search.
use crate::discovery::{
    self, extension_is_bin, extension_is_zip, open_model_source, relative_source_label,
    scan_zip_models, source_label, ZipEntryOutcome,
};
use crate::{Error, Model, Result, Value};
use serde::Serialize;
use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SportFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physical_id: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub band: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_id: Option<u8>,
}

impl SportFilter {
    pub fn is_empty(&self) -> bool {
        self.physical_id.is_none() && self.application_id.is_none()
    }

    pub fn has_route_filters(&self) -> bool {
        self.module.is_some()
            || self.band.is_some()
            || self.routing.is_some()
            || self.sub_id.is_some()
    }

    pub fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Err(Error::Invalid(
                "Supply a Physical ID, an Application ID, or both.".into(),
            ));
        }
        if self.physical_id.is_some_and(|physical| physical > 0x1b) {
            return Err(Error::Invalid(
                "Physical ID must be between 00 and 1B.".into(),
            ));
        }
        Ok(())
    }

    pub fn matches(&self, sensor: &FleetSensor) -> bool {
        self.physical_id
            .is_none_or(|physical| physical == sensor.physical_id)
            && self
                .application_id
                .is_none_or(|application| application == sensor.application_id)
            && self.module.is_none_or(|module| module == sensor.module)
            && self.band.is_none_or(|band| band == sensor.band)
            && self.routing.is_none_or(|routing| routing == sensor.routing)
            && self.sub_id.is_none_or(|sub_id| sub_id == sensor.sub_id)
    }

    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(physical) = self.physical_id {
            parts.push(format!("Physical ID {physical:02X}"));
        }
        if let Some(application) = self.application_id {
            parts.push(format!("Application ID {application:04X}"));
        }
        if let Some(module) = self.module {
            parts.push(format!("module {module}"));
        }
        if let Some(band) = self.band {
            parts.push(format!("band {band}"));
        }
        if let Some(routing) = self.routing {
            parts.push(format!("route {routing:02X}"));
        }
        if let Some(sub_id) = self.sub_id {
            parts.push(format!("sub {sub_id}"));
        }
        parts.join(", ")
    }
}

pub fn parse_physical_id(text: &str) -> Result<u8> {
    let value = crate::edit::hex(text.trim(), 2, "Physical ID")? as u8;
    if value > 0x1b {
        return Err(Error::Invalid(
            "Physical ID must be between 00 and 1B.".into(),
        ));
    }
    Ok(value)
}

pub fn parse_application_id(text: &str) -> Result<u16> {
    crate::edit::hex(text.trim(), 4, "Application ID")
}

pub fn parse_routing(text: &str) -> Result<u8> {
    crate::edit::hex(text.trim(), 2, "Routing").map(|value| value as u8)
}

pub fn parse_decimal_u8(text: &str, label: &str) -> Result<u8> {
    text.trim()
        .parse::<u8>()
        .map_err(|_| Error::Invalid(format!("{label}: expected a decimal number from 0 to 255")))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FleetSensor {
    pub slot: usize,
    pub path: String,
    pub name: String,
    pub module: u8,
    pub band: u8,
    pub routing: u8,
    pub sub_id: u8,
    pub physical_id: u8,
    pub application_id: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub editable_physical_id: bool,
    pub editable_application_id: bool,
}

impl FleetSensor {
    pub fn route_summary(&self) -> String {
        format!(
            "module {}, band {}, route {:02X}, sub {}",
            self.module, self.band, self.routing, self.sub_id
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FleetModelSummary {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_member: Option<String>,
    pub name: String,
    pub board: String,
    pub editable: bool,
    pub sport_sensor_count: usize,
    pub warnings: Vec<String>,
}

impl FleetModelSummary {
    pub fn open(&self) -> Result<Model> {
        open_model_source(&self.path, self.archive_member.as_deref())
    }

    pub fn label_under(&self, root: &Path) -> String {
        relative_source_label(root, &self.path, self.archive_member.as_deref())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MatchedModel {
    #[serde(flatten)]
    pub model: FleetModelSummary,
    pub matches: Vec<FleetSensor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnreadableKind {
    Unsupported,
    Unreadable,
}

impl fmt::Display for UnreadableKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "Unsupported",
            Self::Unreadable => "Unreadable",
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct UnreadableEntry {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_member: Option<String>,
    pub kind: UnreadableKind,
    pub reason: String,
}

impl UnreadableEntry {
    pub fn label_under(&self, root: &Path) -> String {
        relative_source_label(root, &self.path, self.archive_member.as_deref())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FleetSearchReport {
    pub root: PathBuf,
    pub filter: SportFilter,
    pub matched: Vec<MatchedModel>,
    pub unaffected: Vec<FleetModelSummary>,
    pub unreadable: Vec<UnreadableEntry>,
}

impl FleetSearchReport {
    pub fn matched_slot_count(&self) -> usize {
        self.matched.iter().map(|entry| entry.matches.len()).sum()
    }
}

#[derive(Clone, Debug)]
struct IndexedModel {
    summary: FleetModelSummary,
    sensors: Vec<FleetSensor>,
}

impl IndexedModel {
    fn from_model(path: PathBuf, archive_member: Option<String>, model: Model) -> Self {
        let editable_source = model.supports_edits() && archive_member.is_none();
        let name = model
            .field("model.name")
            .map(|field| field.value.clone())
            .unwrap_or_default();
        let board = model
            .field("header.board")
            .map(|field| field.value.clone())
            .unwrap_or_default();
        let sensors = model
            .sensors()
            .iter()
            .map(|sensor| {
                let path = sensor.path();
                let unit = match model
                    .field(&format!("{path}.display_unit"))
                    .map(|field| &field.typed)
                {
                    Some(Value::Enum {
                        label: Some(label), ..
                    }) if label != "None" => Some(label.clone()),
                    _ => None,
                };
                let editable_physical_id = editable_source
                    && model
                        .field(&format!("{path}.physical_id"))
                        .is_some_and(|field| field.editable);
                let editable_application_id = editable_source
                    && model
                        .field(&format!("{path}.application_id"))
                        .is_some_and(|field| field.editable);
                FleetSensor {
                    slot: sensor.slot,
                    path,
                    name: sensor.name.clone(),
                    module: sensor.module,
                    band: sensor.band,
                    routing: sensor.routing,
                    sub_id: sensor.sub_id,
                    physical_id: sensor.physical_id,
                    application_id: sensor.application_id,
                    unit,
                    editable_physical_id,
                    editable_application_id,
                }
            })
            .collect::<Vec<_>>();
        let summary = FleetModelSummary {
            path,
            archive_member,
            name,
            board,
            editable: editable_source,
            sport_sensor_count: sensors.len(),
            warnings: model.warnings().to_vec(),
        };
        Self { summary, sensors }
    }
}

#[derive(Clone, Debug)]
pub struct FleetIndex {
    root: PathBuf,
    models: Vec<IndexedModel>,
    unreadable: Vec<UnreadableEntry>,
}

impl FleetIndex {
    pub fn scan(root: &Path) -> Result<Self> {
        let root = std::path::absolute(root)?;
        let mut models = Vec::new();
        let mut unreadable = Vec::new();
        let mut pending = vec![(root.clone(), false)];

        while let Some((directory, inside_models)) = pending.pop() {
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if directory == root => {
                    return Err(Error::Io(format!("{}: {error}", root.display())));
                }
                Err(error) => {
                    unreadable.push(UnreadableEntry {
                        path: directory,
                        archive_member: None,
                        kind: UnreadableKind::Unreadable,
                        reason: error.to_string(),
                    });
                    continue;
                }
            };

            let radio_models = if inside_models {
                None
            } else {
                radio_models_subdir(&directory)
            };
            let radio_root = radio_models.as_deref().and_then(Path::parent);
            let scanning_radio_root = radio_root == Some(directory.as_path());
            if let Some(models_dir) = &radio_models {
                pending.push((models_dir.clone(), true));
            }

            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        unreadable.push(UnreadableEntry {
                            path: directory.clone(),
                            archive_member: None,
                            kind: UnreadableKind::Unreadable,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                let path = entry.path();
                let kind = match entry.file_type() {
                    Ok(kind) => kind,
                    Err(error) => {
                        unreadable.push(UnreadableEntry {
                            path,
                            archive_member: None,
                            kind: UnreadableKind::Unreadable,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                if kind.is_dir() {
                    // The models directory is queued separately. Other fleet
                    // folders beside the backup can still contain loose models.
                    let backup_subdir = radio_root == Some(path.as_path())
                        || (radio_root.is_some()
                            && entry.file_name().eq_ignore_ascii_case("scripts"));
                    if !scanning_radio_root && !backup_subdir {
                        let next_inside = inside_models || discovery::is_radio_models_dir(&path);
                        pending.push((path, next_inside));
                    }
                } else if kind.is_file() && extension_is_zip(&path) {
                    match scan_zip_models(&path) {
                        Ok(scan) => {
                            for outcome in scan.entries {
                                match outcome {
                                    ZipEntryOutcome::Model { member, model } => {
                                        models.push(IndexedModel::from_model(
                                            path.clone(),
                                            Some(member),
                                            model,
                                        ));
                                    }
                                    ZipEntryOutcome::EntryError { member, error } => {
                                        unreadable.push(unreadable_from_error(
                                            path.clone(),
                                            Some(member),
                                            &error,
                                        ));
                                    }
                                    ZipEntryOutcome::UnreadableName { index } => {
                                        unreadable.push(UnreadableEntry {
                                            path: path.clone(),
                                            archive_member: None,
                                            kind: UnreadableKind::Unreadable,
                                            reason: format!(
                                                "unreadable ZIP member name at index {index}"
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                        Err(error) => {
                            unreadable.push(unreadable_from_error(path, None, &error));
                        }
                    }
                } else if !scanning_radio_root && kind.is_file() && extension_is_bin(&path) {
                    match Model::open(&path) {
                        Ok(model) => models.push(IndexedModel::from_model(path, None, model)),
                        Err(error) => unreadable.push(unreadable_from_error(path, None, &error)),
                    }
                }
            }
        }

        models.sort_by(|left, right| {
            (&left.summary.path, &left.summary.archive_member)
                .cmp(&(&right.summary.path, &right.summary.archive_member))
        });
        unreadable.sort_by(|left, right| {
            (&left.path, &left.archive_member, &left.reason).cmp(&(
                &right.path,
                &right.archive_member,
                &right.reason,
            ))
        });

        Ok(Self {
            root,
            models,
            unreadable,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn model_count(&self) -> usize {
        self.models.len()
    }

    pub fn unreadable(&self) -> &[UnreadableEntry] {
        &self.unreadable
    }

    pub fn find(&self, filter: &SportFilter) -> Result<FleetSearchReport> {
        filter.validate()?;
        let mut matched = Vec::new();
        let mut unaffected = Vec::new();
        for model in &self.models {
            let matches: Vec<_> = model
                .sensors
                .iter()
                .filter(|sensor| filter.matches(sensor))
                .cloned()
                .collect();
            if matches.is_empty() {
                unaffected.push(model.summary.clone());
            } else {
                matched.push(MatchedModel {
                    model: model.summary.clone(),
                    matches,
                });
            }
        }
        Ok(FleetSearchReport {
            root: self.root.clone(),
            filter: filter.clone(),
            matched,
            unaffected,
            unreadable: self.unreadable.clone(),
        })
    }
}

fn radio_models_subdir(directory: &Path) -> Option<PathBuf> {
    if directory
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("radio"))
    {
        if let Some(models) = child_dir_ci(directory, "models") {
            return Some(models);
        }
    }
    child_dir_ci(directory, "radio").and_then(|radio| child_dir_ci(&radio, "models"))
}

fn child_dir_ci(directory: &Path, target: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(target))
        {
            return Some(entry.path());
        }
    }
    None
}

fn unreadable_from_error(
    path: PathBuf,
    archive_member: Option<String>,
    error: &Error,
) -> UnreadableEntry {
    let kind = classify_error(error);
    let source = source_label(&path, archive_member.as_deref());
    let raw = error.to_string();
    let prefix = format!("{source}: ");
    let reason = raw
        .strip_prefix(&prefix)
        .or_else(|| {
            let path_prefix = format!("{}: ", path.display());
            raw.strip_prefix(&path_prefix)
        })
        .unwrap_or(&raw)
        .to_owned();
    UnreadableEntry {
        path,
        archive_member,
        kind,
        reason,
    }
}

fn classify_error(error: &Error) -> UnreadableKind {
    match error {
        Error::Unsupported { .. } => UnreadableKind::Unsupported,
        Error::Invalid(message) if message.contains("unsupported ") => UnreadableKind::Unsupported,
        Error::Invalid(_) | Error::Io(_) => UnreadableKind::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::io::Write;
    use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

    fn fixture_bytes(name: &str) -> Vec<u8> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures")
                .join(format!("{name}.bin")),
        )
        .unwrap()
    }

    fn write_file(root: &Path, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn write_zip(root: &Path, relative: &str, entries: &[(&str, &[u8])]) -> PathBuf {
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

    fn snapshot_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if entry.file_type().unwrap().is_dir() {
                    pending.push(path);
                } else {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        files
    }

    #[test]
    fn scans_mixed_folder_separates_results_and_preserves_input_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let throttle_before = fixture_bytes("throttle-before");
        let throttle_after = fixture_bytes("throttle-after");
        let multi_after = fixture_bytes("category-multi-after");
        let layout_refs = fixture_bytes("layout-references");
        let id_conflict = fixture_bytes("id-conflict");
        let mixed_before = fixture_bytes("mixed-telemetry-before");
        let default = fixture_bytes("default");

        let mut x20rs_before = throttle_before.clone();
        x20rs_before[12..14].copy_from_slice(&0x1581u16.to_le_bytes());

        let mut old_format = throttle_before.clone();
        old_format[7] = 29;

        let mut bad_board = throttle_before.clone();
        bad_board[12..14].copy_from_slice(&0x9999u16.to_le_bytes());

        let mut bad_crc = throttle_before.clone();
        bad_crc[14] ^= 0xff;

        write_file(root, "throttle-before.bin", &throttle_before);
        write_file(root, "throttle-after.bin", &throttle_after);
        write_file(root, "category-multi-after.bin", &multi_after);
        write_file(root, "nested/layout-references.bin", &layout_refs);
        write_file(root, "id-conflict.bin", &id_conflict);
        write_file(root, "mixed-telemetry-before.bin", &mixed_before);
        write_file(root, "default.bin", &default);
        write_file(root, "x20rs-before.bin", &x20rs_before);
        write_file(root, "old-format.bin", &old_format);
        write_file(root, "bad-board.bin", &bad_board);
        write_file(root, "corrupt.bin", b"not a model");
        write_file(root, "bad-crc.bin", &bad_crc);
        write_file(
            root,
            "backup/radio/models/nested-model.bin",
            &throttle_before,
        );
        write_file(root, "backup/radio/radio.bin", b"not a model");
        write_file(root, "backup/scripts/tool.bin", b"not a model");
        write_zip(
            root,
            "ETHOS_20260610-2004.zip",
            &[
                ("models/archived.bin", &throttle_before),
                ("models/legacy.bin", &old_format),
            ],
        );
        write_zip(
            root,
            "scripts-only.zip",
            &[("SD/scripts/tool.bin", &throttle_before)],
        );
        write_file(root, "corrupt.zip", b"not a zip");
        write_file(root, "notes.txt", b"ignore me");

        let before_bytes = snapshot_tree(root);
        let index = FleetIndex::scan(root).unwrap();
        assert_eq!(index.model_count(), 10);

        let report = index
            .find(&SportFilter {
                physical_id: Some(0x03),
                application_id: Some(0x6803),
                ..SportFilter::default()
            })
            .unwrap();

        let matched_labels: Vec<_> = report
            .matched
            .iter()
            .map(|m| m.model.label_under(root))
            .collect();
        assert_eq!(
            matched_labels,
            [
                "ETHOS_20260610-2004.zip::models/archived.bin".into(),
                "backup/radio/models/nested-model.bin".replace('/', std::path::MAIN_SEPARATOR_STR),
                "id-conflict.bin".into(),
                "mixed-telemetry-before.bin".into(),
                "nested/layout-references.bin".replace('/', std::path::MAIN_SEPARATOR_STR),
                "throttle-before.bin".into(),
                "x20rs-before.bin".into(),
            ]
        );
        assert_eq!(report.matched[0].model.editable, false);
        assert_eq!(report.matched[0].matches.len(), 4);
        assert_eq!(report.matched[3].matches.len(), 1);
        assert_eq!(report.matched[3].matches[0].slot, 1);
        assert_eq!(report.matched[5].model.editable, true);
        assert_eq!(
            report.matched[5]
                .matches
                .iter()
                .map(|s| (s.slot, s.sub_id, s.unit.as_deref()))
                .collect::<Vec<_>>(),
            [
                (0, 0, Some("A")),
                (1, 1, Some("V")),
                (2, 2, Some("°C")),
                (3, 4, Some("°")),
            ]
        );
        assert_eq!(report.matched[6].model.editable, false);
        assert_eq!(report.matched[6].model.board, "X20RS (1581)");

        // Layout-references matched slot 0 ("Repeated", module 1, band 1, route 00, sub 2).
        let layout_match = &report.matched[4];
        assert_eq!(layout_match.matches.len(), 1);
        assert_eq!(layout_match.matches[0].slot, 0);
        assert_eq!(layout_match.matches[0].name, "Repeated");
        assert_eq!(layout_match.matches[0].module, 1);
        assert_eq!(layout_match.matches[0].band, 1);
        assert_eq!(layout_match.matches[0].sub_id, 2);

        // Id-conflict matched slot 1 ("Twin" with 6803; slot 0 is 6802).
        assert_eq!(report.matched[2].matches.len(), 1);
        assert_eq!(report.matched[2].matches[0].slot, 1);
        assert_eq!(report.matched[2].matches[0].name, "Twin");

        let unaffected_labels: Vec<_> = report
            .unaffected
            .iter()
            .map(|m| m.label_under(root))
            .collect();
        assert_eq!(
            unaffected_labels,
            [
                "category-multi-after.bin",
                "default.bin",
                "throttle-after.bin",
            ]
        );

        let unreadable_summary: Vec<_> = report
            .unreadable
            .iter()
            .map(|u| (u.label_under(root), u.kind))
            .collect();
        assert_eq!(
            unreadable_summary,
            [
                (
                    "ETHOS_20260610-2004.zip::models/legacy.bin".into(),
                    UnreadableKind::Unsupported
                ),
                ("bad-board.bin".into(), UnreadableKind::Unsupported),
                ("bad-crc.bin".into(), UnreadableKind::Unreadable),
                ("corrupt.bin".into(), UnreadableKind::Unreadable),
                ("corrupt.zip".into(), UnreadableKind::Unreadable),
                ("old-format.bin".into(), UnreadableKind::Unsupported),
            ]
        );

        // Physical ID only catches both Twin slots in id-conflict.bin and throttle-after.bin.
        let phys_only = index
            .find(&SportFilter {
                physical_id: Some(0x03),
                ..SportFilter::default()
            })
            .unwrap();
        let conflict = phys_only
            .matched
            .iter()
            .find(|m| m.model.label_under(root) == "id-conflict.bin")
            .unwrap();
        assert_eq!(conflict.matches.len(), 2);
        assert_eq!(conflict.matches[0].application_id, 0x6802);
        assert_eq!(conflict.matches[1].application_id, 0x6803);

        // Application ID only catches both throttle-after.bin and layout-references slot 1 (phys 04).
        let app_only = index
            .find(&SportFilter {
                application_id: Some(0x6802),
                ..SportFilter::default()
            })
            .unwrap();
        assert!(app_only.matched.iter().any(|m| {
            m.model.label_under(root).ends_with("layout-references.bin")
                && m.matches.len() == 1
                && m.matches[0].slot == 1
                && m.matches[0].physical_id == 4
        }));

        // Route narrowing distinguishes Twin slots and Repeated slots.
        let narrowed = index
            .find(&SportFilter {
                physical_id: Some(0x03),
                module: Some(1),
                band: Some(1),
                routing: Some(0),
                sub_id: Some(2),
                ..SportFilter::default()
            })
            .unwrap();
        assert_eq!(narrowed.matched.len(), 1);
        assert_eq!(narrowed.matched[0].matches[0].name, "Repeated");

        // Reopen both loose and archived matched models through FleetModelSummary::open.
        let archived = report.matched[0].model.open().unwrap();
        assert_eq!(archived.sensors().len(), 4);
        let loose = report.matched[5].model.open().unwrap();
        assert_eq!(loose.sensors().len(), 4);

        assert_eq!(snapshot_tree(root), before_bytes);
    }

    #[test]
    fn scans_loose_models_alongside_a_radio_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let model = fixture_bytes("throttle-before");
        let expected = BTreeSet::from([
            write_file(root, "at-root.bin", &model),
            write_file(root, "loose/in-subfolder.bin", &model),
            write_file(root, "RADIO/MODELS/nested/in-backup.bin", &model),
        ]);
        write_file(root, "RADIO/radio.bin", b"radio settings");
        write_file(root, "RADIO/other/ignored.bin", &model);
        write_file(root, "SCRIPTS/ignored.bin", &model);
        let before = snapshot_tree(root);

        let filter = SportFilter {
            physical_id: Some(0x03),
            application_id: Some(0x6803),
            ..SportFilter::default()
        };
        let report = FleetIndex::scan(root).unwrap().find(&filter).unwrap();
        let paths: BTreeSet<_> = report
            .matched
            .iter()
            .map(|matched| matched.model.path.clone())
            .collect();
        assert_eq!(paths, expected);
        assert_eq!(report.matched.len(), expected.len());
        assert!(report.unaffected.is_empty());
        assert!(report.unreadable.is_empty());

        let radio = FleetIndex::scan(&root.join("RADIO")).unwrap();
        assert_eq!(radio.model_count(), 1);
        assert!(radio.unreadable().is_empty());
        assert_eq!(snapshot_tree(root), before);
    }

    #[test]
    fn validates_filters_and_parses_hex_and_decimal_inputs() {
        assert!(SportFilter::default().validate().is_err());
        assert!(SportFilter {
            module: Some(0),
            ..SportFilter::default()
        }
        .validate()
        .is_err());
        assert!(SportFilter {
            physical_id: Some(0x1c),
            ..SportFilter::default()
        }
        .validate()
        .is_err());

        assert_eq!(parse_physical_id("0x1b").unwrap(), 0x1b);
        assert_eq!(parse_physical_id("3").unwrap(), 3);
        assert!(parse_physical_id("1c").is_err());
        assert_eq!(parse_application_id("0X6803").unwrap(), 0x6803);
        assert!(parse_application_id("68003").is_err());
        assert_eq!(parse_routing("0a").unwrap(), 0x0a);
        assert_eq!(parse_decimal_u8(" 2 ", "Sub-ID").unwrap(), 2);
        assert!(parse_decimal_u8("256", "Sub-ID").is_err());
    }
}
