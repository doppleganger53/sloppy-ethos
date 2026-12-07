use crate::sensor_table::SensorOrder;
use ethos_model::fleet::FleetModelSummary;
use ethos_model::timeline::{is_derived_header_difference, is_runtime_difference, BackupModel};
use ethos_model::{
    compare, open_zip_model, Change, Dependencies, DiffKind, Difference, Edit, Field, HealthReport,
    Model, SensorCopy, SensorDraft, Value,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// FrSky's Model Setup menu. File framing and opaque regions follow the radio's sections.
const MENU_ORDER: &[&str] = &[
    "Model",
    "Flight modes",
    "Mixes",
    "Outputs",
    "Timers",
    "Trims",
    "RF",
    "Telemetry",
    "Checklist",
    "Logic switches",
    "Special functions",
    "Curves",
    "Variables",
    "Trainer",
    "Lua",
    "Screens",
    "File",
    "Other settings",
];

fn menu_rank(section: &str) -> usize {
    MENU_ORDER
        .iter()
        .position(|&s| s == section)
        .unwrap_or(MENU_ORDER.len())
}

pub fn section_label(section: &str) -> &str {
    match section {
        "Model" => "Edit model",
        "Outputs" => "Channels",
        "RF" => "RF system",
        other => other,
    }
}

fn ordered_diff(backup: &Model, current: &Model) -> Vec<Difference> {
    let mut differences = compare(backup, current);
    differences.sort_by_key(|d| menu_rank(&d.section));
    differences
}

fn sensor_field(path: &str) -> Option<(usize, &str)> {
    let (slot, field) = path.strip_prefix("telemetry.sensors[")?.split_once("].")?;
    Some((slot.parse().ok()?, field))
}

fn sensor_id_path(path: &str) -> Option<(usize, bool)> {
    let (slot, field) = sensor_field(path)?;
    let is_physical = match field {
        "physical_id" => true,
        "application_id" => false,
        _ => return None,
    };
    Some((slot, is_physical))
}

pub struct OpenModel {
    pub path: PathBuf,
    pub archive_member: Option<String>,
    pub model: Model,
    pub fields: Vec<Field>,
}

impl OpenModel {
    fn load(path: &Path, archive_member: Option<&str>) -> Result<Self, String> {
        let model = match archive_member {
            Some(member) => open_zip_model(path, member),
            None => Model::open(path),
        }
        .map_err(|e| e.to_string())?;
        Ok(Self::new(
            path.into(),
            archive_member.map(str::to_owned),
            model,
        ))
    }

    fn load_history(source: &BackupModel) -> Result<Self, String> {
        let model = source.open().map_err(|e| e.to_string())?;
        Ok(Self::new(
            source.path.clone(),
            source.archive_member.clone(),
            model,
        ))
    }

    fn new(path: PathBuf, archive_member: Option<String>, model: Model) -> Self {
        let mut fields = model.fields();
        fields.sort_by_key(|f| menu_rank(&f.section));
        Self {
            path,
            archive_member,
            model,
            fields,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum View {
    Settings(Option<String>),
    Differences(Option<String>),
    ManageSensors,
    Bytes(String),
    Staged,
}

impl View {
    pub fn title(&self) -> &str {
        match self {
            Self::Settings(None) => "Model settings",
            Self::Differences(None) => "Differences",
            Self::Settings(Some(section)) | Self::Differences(Some(section)) => {
                section_label(section)
            }
            Self::Bytes(path) => path,
            Self::ManageSensors => "Manage sensors",
            Self::Staged => "Staged changes",
        }
    }

    pub fn columns(&self) -> [&'static str; 4] {
        match self {
            Self::Settings(_) => ["Field", "Stored value", "File bytes", "Access"],
            Self::Differences(_) => ["Field", "Backup", "Current", "Change"],
            Self::Bytes(_) => ["File offset", "Hex bytes", "ASCII", ""],
            Self::ManageSensors => ["Sensor", "Physical ID", "Application ID", "Route / sub-ID"],
            Self::Staged => ["Field", "Current", "Proposed", "Slot"],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    Field(String),
    Sensor(usize),
    Draft(usize),
}

impl Target {
    pub fn slot_order(&self) -> (u8, usize) {
        match self {
            Self::Sensor(slot) => (0, *slot),
            Self::Draft(id) => (1, *id),
            Self::Field(_) => (2, 0),
        }
    }

    pub fn sensor_slot(&self) -> Option<usize> {
        match self {
            Self::Sensor(slot) => Some(*slot),
            Self::Field(path) => sensor_field(path).map(|(slot, _)| slot),
            Self::Draft(_) => None,
        }
    }
}

pub struct Row {
    pub cells: [String; 4],
    pub target: Option<Target>,
    pub searchable: String,
    pub section: Option<String>,
    pub editable_ids: [bool; 2],
    pub sensor_order: Option<Box<SensorOrder>>,
}

impl Row {
    fn new(cells: [String; 4], target: Option<Target>, extra: &str) -> Self {
        let searchable = format!("{} {extra}", cells.join(" ")).to_lowercase();
        Self {
            cells,
            target,
            searchable,
            section: None,
            editable_ids: [false; 2],
            sensor_order: None,
        }
    }

    fn sensor(
        cells: [String; 4],
        target: Target,
        name: &str,
        route: Option<(u8, u8, u8, u8)>,
    ) -> Self {
        let order = SensorOrder::new(name, route, &cells);
        let mut row = Self::new(cells, Some(target), "");
        row.sensor_order = Some(Box::new(order));
        row
    }
}

#[derive(Default, PartialEq, Eq)]
pub struct DeletionEffects {
    pub selected: Vec<String>,
    pub direct: Vec<String>,
    pub indirect: Vec<String>,
    pub drafts: Vec<String>,
    pub blockers: Vec<String>,
    pub clears_widgets: bool,
}

impl DeletionEffects {
    pub fn count(&self) -> usize {
        self.selected.len() + self.direct.len() + self.indirect.len() + self.drafts.len()
    }
}

#[derive(Default)]
pub struct Session {
    pub current: Option<OpenModel>,
    pub backup: Option<OpenModel>,
    differences: Vec<Difference>,
    pub history_show_runtime: Option<bool>,
    pending: BTreeMap<usize, Edit>,
    original: Option<Model>,
    structural_changes: Vec<Change>,
    drafts: BTreeMap<usize, SensorDraft>,
    next_draft: usize,
    clipboard: Option<(Vec<SensorCopy>, Option<(u8, u16)>)>,
    pub unsaved: bool,
    pub last_export: Option<PathBuf>,
}

impl Session {
    pub fn can_edit(&self) -> bool {
        self.history_show_runtime.is_none()
            && self.current.as_ref().is_some_and(|current| {
                current.archive_member.is_none() && current.model.supports_edits()
            })
    }

    pub fn warnings(&self) -> Vec<String> {
        [
            ("Current", self.current.as_ref()),
            ("Backup", self.backup.as_ref()),
        ]
        .into_iter()
        .flat_map(|(side, opened)| {
            opened.into_iter().flat_map(move |m| {
                m.model
                    .warnings()
                    .iter()
                    .map(move |w| format!("{side} — {w}"))
            })
        })
        .collect()
    }
    pub fn open(&mut self, current: &Path, backup: Option<&Path>) -> Result<(), String> {
        let current = OpenModel::load(current, None)?;
        let backup = backup.map(|path| OpenModel::load(path, None)).transpose()?;
        self.set_models(current, backup);
        Ok(())
    }

    pub fn open_archive_model(&mut self, path: &Path, member: &str) -> Result<(), String> {
        let current = OpenModel::load(path, Some(member))?;
        self.set_models(current, None);
        Ok(())
    }

    fn set_models(&mut self, current: OpenModel, backup: Option<OpenModel>) {
        let differences = backup
            .as_ref()
            .map(|old| ordered_diff(&old.model, &current.model))
            .unwrap_or_default();
        *self = Self {
            current: Some(current),
            backup,
            differences,
            ..Self::default()
        };
    }

    pub fn open_history_pair(
        &mut self,
        earlier: &BackupModel,
        later: &BackupModel,
        show_runtime: bool,
    ) -> Result<(), String> {
        let earlier = OpenModel::load_history(earlier)?;
        let later = OpenModel::load_history(later)?;
        self.set_models(later, Some(earlier));
        self.history_show_runtime = Some(show_runtime);
        Ok(())
    }

    pub fn open_fleet_model(&mut self, source: &FleetModelSummary) -> Result<(), String> {
        let model = source.open().map_err(|e| e.to_string())?;
        self.set_models(
            OpenModel::new(source.path.clone(), source.archive_member.clone(), model),
            None,
        );
        Ok(())
    }

    fn visible_differences(&self) -> impl Iterator<Item = &Difference> {
        self.differences.iter().filter(|difference| {
            self.history_show_runtime.is_none_or(|show_runtime| {
                !is_derived_header_difference(difference)
                    && (show_runtime || !is_runtime_difference(difference))
            })
        })
    }

    pub fn compare_backup(
        &mut self,
        path: &Path,
        archive_member: Option<&str>,
    ) -> Result<(), String> {
        let current = self.current.as_ref().ok_or("Open a current model first.")?;
        let backup = OpenModel::load(path, archive_member)?;
        self.differences = ordered_diff(
            &backup.model,
            self.original.as_ref().unwrap_or(&current.model),
        );
        self.backup = Some(backup);
        Ok(())
    }

    pub fn sections(&self, diff: bool) -> Vec<String> {
        let mut sections = Vec::new();
        let mut add = |section: &str| {
            if !sections.iter().any(|s| s == section) {
                sections.push(section.to_owned());
            }
        };
        if diff {
            for d in self.visible_differences() {
                add(&d.section);
            }
        } else if let Some(current) = &self.current {
            for f in &current.fields {
                add(&f.section);
            }
        }
        sections
    }

    pub fn rows(&self, view: &View, search: &str) -> Vec<Row> {
        let Some(current) = &self.current else {
            return vec![];
        };
        let rows: Vec<_> = match view {
            View::Settings(section) => current
                .fields
                .iter()
                .filter(|f| section.as_ref().is_none_or(|s| s == &f.section))
                .map(|f| {
                    Row::new(
                        [
                            f.path.clone(),
                            f.value.clone(),
                            format!("{}..{}", f.range.start, f.range.end),
                            if f.editable && self.can_edit() {
                                "Editable"
                            } else if f.is_opaque() {
                                "Opaque"
                            } else if f.is_unresolved_enum() {
                                "Unresolved enum"
                            } else {
                                "Read only"
                            }
                            .into(),
                        ],
                        Some(Target::Field(f.path.clone())),
                        &format!("{} {}", f.section, section_label(&f.section)),
                    )
                })
                .collect(),
            View::Differences(section) => self
                .visible_differences()
                .filter(|d| section.as_ref().is_none_or(|s| s == &d.section))
                .map(|d| {
                    let mut row = Row::new(
                        [
                            d.path.clone(),
                            d.before.clone().unwrap_or_default(),
                            d.after.clone().unwrap_or_default(),
                            d.kind.to_string(),
                        ],
                        self.difference_target(d),
                        &format!("{} {}", d.section, section_label(&d.section)),
                    );
                    row.section = Some(d.section.clone());
                    row
                })
                .collect(),
            View::ManageSensors => {
                let mut rows = Vec::new();
                let sport: BTreeMap<_, _> = current
                    .model
                    .sensors()
                    .iter()
                    .map(|s| (s.slot, s))
                    .collect();
                for (slot, path) in current.model.telemetry_paths().iter().enumerate() {
                    let sensor = sport.get(&slot);
                    let name = sensor.map(|s| s.name.clone()).unwrap_or_else(|| {
                        self.field_value(&format!("{path}.name"))
                            .unwrap_or_default()
                    });
                    let ids = sensor.map(|s| self.effective_ids(s));
                    let route_key = sensor.map(|s| (s.module, s.band, s.routing, s.sub_id));
                    let route = route_key
                        .map(|(module, band, routing, sub)| {
                            format!("module {module}, band {band}, route {routing:02X}, sub {sub}")
                        })
                        .unwrap_or_else(|| {
                            match self.field(&format!("{path}.variant")).map(|f| &f.typed) {
                                Some(Value::Integer(1) | Value::Enum { raw: 1, .. }) => {
                                    "Calculated".into()
                                }
                                Some(Value::Integer(2) | Value::Enum { raw: 2, .. }) => {
                                    "DIY".into()
                                }
                                _ => String::new(),
                            }
                        });
                    let mut row = Row::sensor(
                        [
                            format!(
                                "{name} [{slot}]{}",
                                if self.pending.contains_key(&slot) {
                                    " • staged"
                                } else {
                                    ""
                                }
                            ),
                            ids.map(|(p, _)| format!("{p:02X}")).unwrap_or_default(),
                            ids.map(|(_, a)| format!("{a:04X}")).unwrap_or_default(),
                            route,
                        ],
                        Target::Sensor(slot),
                        &name,
                        route_key,
                    );
                    if ids.is_some() {
                        let (physical, app) = self.id_permissions(slot);
                        row.editable_ids = [physical, app];
                    }
                    rows.push(row);
                }
                rows.extend(self.drafts.iter().map(|(&id, draft)| {
                    let [name, module, band, routing, sub, physical, application] = &draft.values;
                    let name = if name.is_empty() {
                        "New sensor"
                    } else {
                        name.as_str()
                    };
                    let route_key = match (
                        module.trim().parse(),
                        band.trim().parse(),
                        routing.trim().parse(),
                        sub.trim().parse(),
                    ) {
                        (Ok(m), Ok(b), Ok(r), Ok(s)) => Some((m, b, r, s)),
                        _ => None,
                    };
                    let route = route_key.map_or_else(
                        || "Incomplete draft".into(),
                        |(m, b, r, s)| {
                            format!(
                                "module {m}, band {b}, route {r:02X}, sub {s} · Incomplete draft"
                            )
                        },
                    );
                    Row::sensor(
                        [name.into(), physical.clone(), application.clone(), route],
                        Target::Draft(id),
                        name,
                        route_key,
                    )
                }));
                rows
            }
            View::Bytes(path) => {
                let Some(field) = current.fields.iter().find(|f| &f.path == path) else {
                    return vec![];
                };
                let bytes = current.model.to_bytes();
                let Some(slice) = bytes.get(field.range.clone()) else {
                    return vec![];
                };
                slice
                    .chunks(16)
                    .enumerate()
                    .map(|(i, chunk)| {
                        let hex = chunk
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let ascii = chunk
                            .iter()
                            .map(|&b| {
                                if (32..=126).contains(&b) {
                                    b as char
                                } else {
                                    '.'
                                }
                            })
                            .collect();
                        Row::new(
                            [
                                format!("{:08X}", field.range.start + i * 16),
                                hex,
                                ascii,
                                String::new(),
                            ],
                            None,
                            path,
                        )
                    })
                    .collect()
            }
            View::Staged => {
                if let Ok(changes) = self.preview() {
                    let needle = search.trim().to_lowercase();
                    return changes
                        .into_iter()
                        .map(|change| {
                            let mut name = change.path.clone();
                            let mut slot_label = String::new();
                            if let Some((slot, physical)) = sensor_id_path(&change.path) {
                                if let Some(sensor) =
                                    current.model.sensors().iter().find(|s| s.slot == slot)
                                {
                                    name = format!(
                                        "{} / {}",
                                        sensor.name,
                                        if physical {
                                            "Physical ID"
                                        } else {
                                            "Application ID"
                                        }
                                    );
                                    slot_label = slot.to_string();
                                }
                            }
                            Row::new(
                                [name, change.before, change.after, slot_label],
                                self.field(&change.path)
                                    .map(|_| Target::Field(change.path.clone())),
                                &change.path,
                            )
                        })
                        .filter(|r| r.searchable.contains(&needle))
                        .collect();
                }
                let mut rows: Vec<_> = self
                    .structural_changes
                    .iter()
                    .map(|c| {
                        Row::new(
                            [
                                c.path.clone(),
                                c.before.clone(),
                                c.after.clone(),
                                String::new(),
                            ],
                            None,
                            "",
                        )
                    })
                    .collect();
                rows.extend(self.drafts.iter().map(|(&id, draft)| {
                    Row::new(
                        [
                            "New sensor".into(),
                            String::new(),
                            format!("Missing: {}", draft.missing().join(", ")),
                            String::new(),
                        ],
                        Some(Target::Draft(id)),
                        "",
                    )
                }));
                for s in current.model.sensors() {
                    if let Some(e) = self.pending.get(&s.slot) {
                        if let Some(id) = e.physical_id {
                            rows.push(Row::new(
                                [
                                    format!("{} / Physical ID", s.name),
                                    format!("{:02X}", s.physical_id),
                                    format!("{id:02X}"),
                                    s.slot.to_string(),
                                ],
                                Some(Target::Sensor(s.slot)),
                                "",
                            ));
                        }
                        if let Some(id) = e.application_id {
                            rows.push(Row::new(
                                [
                                    format!("{} / Application ID", s.name),
                                    format!("{:04X}", s.application_id),
                                    format!("{id:04X}"),
                                    s.slot.to_string(),
                                ],
                                Some(Target::Sensor(s.slot)),
                                "",
                            ));
                        }
                    }
                }
                rows
            }
        };
        let search = search.trim().to_lowercase();
        let search = if *view == View::ManageSensors {
            search.strip_prefix("0x").unwrap_or(&search)
        } else {
            &search
        };
        rows.into_iter()
            .filter(|r| r.searchable.contains(search))
            .collect()
    }

    fn difference_target(&self, diff: &Difference) -> Option<Target> {
        // The comparison still describes the opened file after a structural edit.
        // Applied additions or deletions can invalidate its stored field paths.
        if self.original.is_some() {
            return None;
        }
        let path = diff.current_field.as_ref()?;
        if self.can_edit() && diff.kind == DiffKind::Changed {
            if let Some((slot, _)) = sensor_id_path(path) {
                if self.field(path).is_some_and(|field| field.editable) {
                    return Some(Target::Sensor(slot));
                }
            }
        }
        Some(Target::Field(path.clone()))
    }

    pub fn ids(&self, slot: usize) -> Option<(u8, u16)> {
        let sensor = self
            .current
            .as_ref()?
            .model
            .sensors()
            .iter()
            .find(|s| s.slot == slot)?;
        Some(self.effective_ids(sensor))
    }

    fn effective_ids(&self, sensor: &ethos_model::Sensor) -> (u8, u16) {
        let edit = self.pending.get(&sensor.slot);
        (
            edit.and_then(|e| e.physical_id)
                .unwrap_or(sensor.physical_id),
            edit.and_then(|e| e.application_id)
                .unwrap_or(sensor.application_id),
        )
    }

    pub fn id_permissions(&self, slot: usize) -> (bool, bool) {
        let root = format!("telemetry.sensors[{slot}]");
        let editable = |name| {
            self.field(&format!("{root}.{name}"))
                .is_some_and(|f| f.editable)
        };
        (editable("physical_id"), editable("application_id"))
    }

    pub fn application_range(&self, slot: usize) -> Option<std::ops::RangeInclusive<u16>> {
        self.current
            .as_ref()?
            .model
            .sensors()
            .iter()
            .find(|s| s.slot == slot)?
            .application_id_range()
    }

    pub fn group_ids(&self, selection: &[Target]) -> Result<(u8, u16), String> {
        let ids = |target: &Target| match target {
            Target::Sensor(slot) => self.ids(*slot),
            _ => None,
        };
        let shared = selection.first().and_then(ids);
        shared
            .filter(|_| selection.iter().all(|target| ids(target) == shared))
            .ok_or_else(|| "Select S.Port rows with matching Physical and Application IDs.".into())
    }

    pub fn stage_group(
        &mut self,
        selection: &[Target],
        physical: &str,
        application: &str,
    ) -> Result<(), String> {
        self.group_ids(selection)?;
        let edits = selection
            .iter()
            .map(|target| {
                let Target::Sensor(slot) = target else {
                    unreachable!("validated S.Port selection")
                };
                self.prepare_id_edit(*slot, physical, application)
            })
            .collect::<Result<Vec<_>, _>>()?;
        for edit in edits {
            self.stage_id_edit(edit);
        }
        self.unsaved = self.has_edits();
        Ok(())
    }

    pub fn stage(&mut self, slot: usize, physical: &str, application: &str) -> Result<(), String> {
        let edit = self.prepare_id_edit(slot, physical, application)?;
        self.stage_id_edit(edit);
        self.unsaved = self.has_edits();
        Ok(())
    }

    fn prepare_id_edit(
        &self,
        slot: usize,
        physical: &str,
        application: &str,
    ) -> Result<Edit, String> {
        let model = &self.current.as_ref().ok_or("Open a model first.")?.model;
        let sensor = model
            .sensors()
            .iter()
            .find(|s| s.slot == slot)
            .ok_or("Select a sensor in Manage sensors.")?;
        let (can_physical, can_application) = self.id_permissions(slot);
        let physical_id = if can_physical {
            parse_hex(physical, 2, "Physical ID")?
        } else {
            u16::from(sensor.physical_id)
        };
        if physical_id > 0x1b {
            return Err("Physical ID must be between 00 and 1B.".into());
        }
        let application_id = if can_application {
            parse_hex(application, 4, "Application ID")?
        } else {
            sensor.application_id
        };
        if application_id != sensor.application_id {
            let range = sensor
                .application_id_range()
                .ok_or("Application ID is read only.")?;
            if !range.contains(&application_id) {
                return Err(format!(
                    "{}: Application ID must be between {:04X} and {:04X}.",
                    sensor.name,
                    range.start(),
                    range.end()
                ));
            }
        }
        Ok(Edit {
            slot,
            physical_id: (physical_id as u8 != sensor.physical_id).then_some(physical_id as u8),
            application_id: (application_id != sensor.application_id).then_some(application_id),
        })
    }

    fn stage_id_edit(&mut self, edit: Edit) {
        if edit.physical_id.is_none() && edit.application_id.is_none() {
            self.pending.remove(&edit.slot);
        } else {
            self.pending.insert(edit.slot, edit);
        }
    }

    pub fn field(&self, path: &str) -> Option<&Field> {
        self.current
            .as_ref()?
            .fields
            .iter()
            .find(|f| f.path == path)
    }
    pub fn field_help(&self, field: &Field) -> String {
        let mut parts = Vec::new();
        if let Value::Enum { raw, label } = &field.typed {
            parts.push(format!(
                "Stored enum {raw} ({})",
                label.as_deref().unwrap_or("unresolved")
            ));
        }
        if field.is_opaque() {
            parts.push("Opaque region (unverified bytes; use Inspect bytes)".to_owned());
        }
        if field.defaulted {
            parts.push("Firmware default".to_owned());
        }
        match sensor_id_path(&field.path) {
            _ if !self.can_edit() => parts.push("Read only".to_owned()),
            Some((_, _)) if field.editable => {
                parts.push("Edit Physical/Application ID in Manage sensors".to_owned());
            }
            Some((_, false)) => {
                parts.push(
                    "No replacement Application ID has been verified for this sensor family"
                        .to_owned(),
                );
            }
            _ => parts.push("Read only".to_owned()),
        }
        parts.join("   •   ")
    }
    pub fn field_value(&self, path: &str) -> Option<String> {
        if let Some((slot, physical)) = sensor_id_path(path) {
            let (physical_id, application_id) = self.ids(slot)?;
            return Some(if physical {
                format!("{physical_id:02X}")
            } else {
                format!("{application_id:04X}")
            });
        }
        self.field(path).map(|f| f.value.clone())
    }
    pub fn remove(&mut self, target: &Target) {
        match target {
            Target::Draft(id) => {
                self.drafts.remove(id);
            }
            Target::Sensor(slot) => {
                self.pending.remove(slot);
            }
            Target::Field(path) => {
                if let Some((slot, physical)) = sensor_id_path(path) {
                    if let Some(edit) = self.pending.get_mut(&slot) {
                        if physical {
                            edit.physical_id = None;
                        } else {
                            edit.application_id = None;
                        }
                        if edit.physical_id.is_none() && edit.application_id.is_none() {
                            self.pending.remove(&slot);
                        }
                    }
                }
            }
        }
        self.unsaved = self.has_edits();
    }
    pub fn has_edit(&self, target: &Target) -> bool {
        match target {
            Target::Draft(id) => self.drafts.contains_key(id),
            Target::Sensor(slot) => self.pending.contains_key(slot),
            Target::Field(path) => match sensor_id_path(path) {
                Some((slot, physical)) => self.pending.get(&slot).is_some_and(|e| {
                    if physical {
                        e.physical_id.is_some()
                    } else {
                        e.application_id.is_some()
                    }
                }),
                None => false,
            },
        }
    }
    pub fn has_edits(&self) -> bool {
        !self.pending.is_empty() || !self.structural_changes.is_empty() || !self.drafts.is_empty()
    }

    pub fn discard_edits(&mut self) {
        if let (Some(current), Some(original)) = (&mut self.current, self.original.take()) {
            current.model = original;
            current.fields = current.model.fields();
            current
                .fields
                .sort_by_key(|field| menu_rank(&field.section));
        }
        self.pending.clear();
        self.structural_changes.clear();
        self.drafts.clear();
        // A copied sensor may refer to a staged object or slot that no longer exists.
        self.clipboard = None;
        self.unsaved = false;
    }

    pub fn staged_count(&self) -> usize {
        self.pending.len() + self.structural_changes.len() + self.drafts.len()
    }

    fn model(&self) -> Result<&Model, String> {
        Ok(&self.current.as_ref().ok_or("Open a model first.")?.model)
    }

    fn pending_edits(&self) -> Vec<Edit> {
        self.pending.values().copied().collect()
    }

    fn edited_model(&self) -> Result<Model, String> {
        let model = self.model()?;
        if self.pending.is_empty() {
            return Ok(model.clone());
        }
        let ids = self.pending_edits();
        model
            .serialize(&ids)
            .and_then(|bytes| Model::parse(&bytes))
            .map_err(|e| e.to_string())
    }

    fn review_pending(&self) -> Result<(Model, Vec<Change>, Vec<String>), String> {
        let model = self.model()?;
        if self.pending.is_empty() {
            return Ok((model.clone(), Vec::new(), Vec::new()));
        }
        let ids = self.pending_edits();
        model.prepare_for_review(&ids).map_err(|e| e.to_string())
    }

    fn apply_structure(&mut self, model: Model, changes: Vec<Change>) -> Result<(), String> {
        let (_, pending, _) = self.review_pending()?;
        self.apply_reviewed_structure(model, pending, changes)
    }

    fn apply_reviewed_structure(
        &mut self,
        model: Model,
        mut pending: Vec<Change>,
        changes: Vec<Change>,
    ) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("Open a model first.")?;
        // Structural edits can shift the slots. Keep the identity that the pilot
        // edited when recording these IDs alongside the structural operation.
        for change in &mut pending {
            if let Some((slot, physical)) = sensor_id_path(&change.path) {
                if let Some(sensor) = current
                    .model
                    .sensors()
                    .iter()
                    .find(|sensor| sensor.slot == slot)
                {
                    let field = if physical {
                        "Physical ID"
                    } else {
                        "Application ID"
                    };
                    change.path = format!("{} / {field} (slot {slot} when staged)", sensor.name);
                }
            }
        }
        let previous = std::mem::replace(&mut current.model, model);
        if self.original.is_none() {
            self.original = Some(previous);
        }
        current.fields = current.model.fields();
        current.fields.sort_by_key(|f| menu_rank(&f.section));
        self.structural_changes.extend(pending);
        self.structural_changes.extend(changes);
        self.pending.clear();
        self.unsaved = true;
        Ok(())
    }

    pub fn create_draft(&mut self, draft: SensorDraft) -> Result<Target, String> {
        self.model()?;
        let id = self.next_draft;
        let target = self.stage_draft(id, draft)?;
        self.next_draft += 1;
        Ok(target)
    }

    pub fn draft(&self, id: usize) -> Option<&SensorDraft> {
        self.drafts.get(&id)
    }

    pub fn update_draft(&mut self, id: usize, draft: SensorDraft) -> Result<Target, String> {
        if !self.drafts.contains_key(&id) {
            return Err("This draft is no longer available.".into());
        }
        self.stage_draft(id, draft)
    }

    fn stage_draft(&mut self, id: usize, draft: SensorDraft) -> Result<Target, String> {
        if !draft.missing().is_empty() {
            self.drafts.insert(id, draft);
            self.unsaved = true;
            return Ok(Target::Draft(id));
        }
        let model = self
            .edited_model()?
            .append_sensor(&draft)
            .map_err(|e| e.to_string())?;
        let slot = model.telemetry_paths().len() - 1;
        self.apply_structure(
            model,
            vec![Change {
                path: format!("Added telemetry sensor [{slot}]"),
                before: String::new(),
                after: draft.values[0].clone(),
            }],
        )?;
        self.drafts.remove(&id);
        Ok(Target::Sensor(slot))
    }

    pub fn copy_sensors(&mut self, selection: &[Target]) -> Result<(), String> {
        let group = if selection.len() > 1 {
            Some(self.group_ids(selection)?)
        } else {
            None
        };
        let (model, _, _) = self.review_pending()?;
        let slots = Self::selected_sensors(selection);
        if slots.len() != selection.len() || slots.is_empty() {
            return Err("Select available telemetry sensors to copy.".into());
        }
        let copies = slots
            .into_iter()
            .map(|slot| model.copy_sensor(slot))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        self.clipboard = Some((copies, group));
        Ok(())
    }

    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }

    pub fn copied_group(&self) -> Option<(usize, u8, u16)> {
        let (copies, ids) = self.clipboard.as_ref()?;
        ids.map(|(physical, application)| (copies.len(), physical, application))
    }

    pub fn paste_sensors(&mut self, ids: Option<(&str, &str)>) -> Result<Vec<Target>, String> {
        let (copies, _) = self.clipboard.as_ref().ok_or("Copy a sensor first.")?;
        let ids = ids
            .map(|(physical, application)| -> Result<_, String> {
                let physical = parse_hex(physical, 2, "Physical ID")? as u8;
                let application = parse_hex(application, 4, "Application ID")?;
                Ok((physical, application))
            })
            .transpose()?;
        // Apply all copies to a temporary model before changing the session.
        let (mut model, pending, _) = self.review_pending()?;
        let first = model.telemetry_paths().len();
        for sensor in copies {
            model = if let Some((physical, application)) = ids {
                model.paste_sensor(
                    &sensor
                        .with_ids(physical, application)
                        .map_err(|e| e.to_string())?,
                )
            } else {
                model.paste_sensor(sensor)
            }
            .map_err(|e| e.to_string())?;
        }
        let slots = first..first + copies.len();
        let changes = slots
            .clone()
            .map(|slot| Change {
                path: format!("Pasted telemetry sensor [{slot}]"),
                before: String::new(),
                after: model
                    .field(&format!("telemetry.sensors[{slot}].name"))
                    .map(|f| f.value.clone())
                    .unwrap_or_default(),
            })
            .collect();
        self.apply_reviewed_structure(model, pending, changes)?;
        Ok(slots.map(Target::Sensor).collect())
    }

    fn selected_sensors(selection: &[Target]) -> Vec<usize> {
        selection
            .iter()
            .filter_map(|target| match target {
                Target::Sensor(slot) => Some(*slot),
                _ => None,
            })
            .collect()
    }

    pub fn deletion_preview(
        &self,
        selection: &[Target],
        cascade: bool,
    ) -> Result<DeletionEffects, String> {
        let slots = Self::selected_sensors(selection);
        if slots.is_empty() {
            return self.describe_deletion(selection, self.model()?, &slots, cascade);
        }
        let (model, _, _) = self.review_pending()?;
        self.describe_deletion(selection, &model, &slots, cascade)
    }

    fn describe_deletion(
        &self,
        selection: &[Target],
        model: &Model,
        slots: &[usize],
        cascade: bool,
    ) -> Result<DeletionEffects, String> {
        if selection.is_empty() || selection.iter().any(|t| matches!(t, Target::Field(_))) {
            return Err("Select telemetry sensors or drafts to delete.".into());
        }
        let mut effects = DeletionEffects::default();
        if !slots.is_empty() {
            let plan = model
                .preview_sensor_delete(slots, cascade)
                .map_err(|e| e.to_string())?;
            let graph = model.dependencies();
            let selected: BTreeSet<_> = slots
                .iter()
                .map(|s| format!("telemetry.sensors[{s}]"))
                .collect();
            for path in plan.removed {
                effects.clears_widgets |= path.contains("].widgets[");
                let group = if selected.contains(&path) {
                    &mut effects.selected
                } else if graph
                    .outgoing
                    .get(&path)
                    .is_some_and(|uses| !uses.is_disjoint(&selected))
                {
                    &mut effects.direct
                } else {
                    &mut effects.indirect
                };
                group.push(graph.label(&path));
            }
            effects.blockers = plan.blockers;
        }
        for target in selection {
            if let Target::Draft(id) = target {
                let draft = self
                    .drafts
                    .get(id)
                    .ok_or("This draft is no longer available.")?;
                let name = &draft.values[0];
                effects.drafts.push(if name.is_empty() {
                    format!("New sensor draft {}", id + 1)
                } else {
                    format!("{name} (draft {})", id + 1)
                });
            }
        }
        Ok(effects)
    }

    pub fn delete_sensors(
        &mut self,
        selection: &[Target],
        cascade: bool,
        allow_warnings: bool,
    ) -> Result<(), String> {
        if selection.iter().any(|t| matches!(t, Target::Sensor(_))) {
            let (edited, pending, _) = self.review_pending()?;
            let slots = Self::selected_sensors(selection);
            let model = edited
                .delete_sensors_with_override(&slots, cascade, allow_warnings)
                .map_err(|e| e.to_string())?;
            let effects = self.describe_deletion(selection, &edited, &slots, cascade)?;
            let changes = effects
                .selected
                .into_iter()
                .chain(effects.direct)
                .chain(effects.indirect)
                .map(|path| Change {
                    path,
                    before: "Present".into(),
                    after: "Deleted".into(),
                })
                .collect();
            self.apply_reviewed_structure(model, pending, changes)?;
        } else {
            self.describe_deletion(selection, self.model()?, &[], cascade)?;
        }
        for target in selection {
            if let Target::Draft(id) = target {
                self.drafts.remove(id);
            }
        }
        self.unsaved = self.has_edits();
        Ok(())
    }

    pub fn health(&self) -> Result<HealthReport, String> {
        let (model, _, _) = self.review_pending()?;
        let mut report = model.health();
        if !self.drafts.is_empty() {
            report.coverage.insert(
                0,
                format!("Incomplete sensor drafts excluded: {}", self.drafts.len()),
            );
        }
        Ok(report)
    }

    pub fn finding_target(&self, path: &str) -> Option<Target> {
        if self.can_edit() {
            if let Some((slot, _)) = sensor_id_path(path) {
                self.ids(slot)?;
                return Some(Target::Sensor(slot));
            }
        }
        // Unused findings identify an object. Its first row can be an opaque byte gap.
        let field = self
            .field(path)
            .or_else(|| self.field(&format!("{path}.name")))?;
        Some(Target::Field(field.path.clone()))
    }

    pub fn dependency_graph(&self) -> Result<Dependencies, String> {
        self.prepare_dependencies().map(|(_, graph)| graph)
    }

    fn prepare_dependencies(&self) -> Result<(Model, Dependencies), String> {
        let (model, _, _) = self.review_pending()?;
        let mut graph = model.dependencies();
        if !self.drafts.is_empty() {
            graph.notes.insert(
                0,
                format!("Incomplete sensor drafts excluded: {}", self.drafts.len()),
            );
        }
        Ok((model, graph))
    }

    pub fn dependencies(&self, target: &Target) -> Result<(String, Dependencies), String> {
        let (model, mut graph) = self.prepare_dependencies()?;
        let root = match target {
            Target::Sensor(slot) => format!("telemetry.sensors[{slot}]"),
            Target::Field(path) => model.dependency_object(path),
            Target::Draft(id) => {
                let path = format!("New sensor draft {}", id + 1);
                graph.names.insert(path.clone(), String::new());
                graph
                    .notes
                    .insert(0, "This incomplete draft has no model slot.".into());
                path
            }
        };
        Ok((root, graph))
    }

    fn check_drafts(&self) -> Result<(), String> {
        if self.drafts.is_empty() {
            return Ok(());
        }
        let missing: Vec<_> = self
            .drafts
            .iter()
            .map(|(id, draft)| {
                let caption = if draft.values[0].is_empty() {
                    format!("New sensor draft {}", id + 1)
                } else {
                    draft.values[0].clone()
                };
                format!("{caption} — missing {}", draft.missing().join(", "))
            })
            .collect();
        Err(missing.join("\n"))
    }

    pub fn preview(&self) -> Result<Vec<Change>, String> {
        let (_, pending, _) = self.review_export()?;
        let mut changes = self.structural_changes.clone();
        changes.extend(pending);
        Ok(changes)
    }

    fn review_export(&self) -> Result<(Model, Vec<Change>, Vec<String>), String> {
        self.check_drafts()?;
        let (model, changes, mut warnings) = self.review_pending()?;
        if let Some(original) = &self.original {
            warnings = model.sensor_key_warnings(original);
        }
        Ok((model, changes, warnings))
    }

    pub fn export_warnings(&self) -> Result<Vec<String>, String> {
        Ok(self.review_export()?.2)
    }

    pub fn save(&mut self, path: &Path, allow_warnings: bool) -> Result<(), String> {
        if !self.has_edits() {
            return Err("Stage a change before exporting.".into());
        }
        let current = self.current.as_ref().ok_or("Open a model first.")?;
        if path == current.path || self.backup.as_ref().is_some_and(|m| path == m.path) {
            return Err("Choose a new filename to preserve the opened models.".into());
        }
        let (model, _, warnings) = self.review_export()?;
        if !allow_warnings && !warnings.is_empty() {
            return Err(warnings.join("\n"));
        }
        model.save_decoded_copy(path).map_err(|e| e.to_string())?;
        self.last_export = Some(path.into());
        self.unsaved = false;
        Ok(())
    }
}

fn parse_hex(text: &str, width: usize, label: &str) -> Result<u16, String> {
    let text = text.trim();
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if digits.is_empty() || digits.len() > width || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{label} requires 1–{width} hexadecimal digits."));
    }
    u16::from_str_radix(digits, 16).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name)
    }

    #[test]
    fn history_difference_keeps_the_current_field_as_a_read_only_dependency_target() {
        let mut session = Session::default();
        session
            .open(
                &fixture("throttle-after.bin"),
                Some(&fixture("throttle-before.bin")),
            )
            .unwrap();
        session.history_show_runtime = Some(false);
        assert!(!session.can_edit());
        let rows = session.rows(
            &View::Differences(None),
            "Throttle amps [slot 0].application_id",
        );
        assert_eq!(rows.len(), 1);
        let target = rows[0].target.as_ref().unwrap();
        assert_eq!(
            target,
            &Target::Field("telemetry.sensors[0].application_id".into())
        );
        assert_eq!(
            session
                .finding_target("telemetry.sensors[0].application_id")
                .as_ref(),
            Some(target)
        );
        assert_eq!(
            session.dependencies(target).unwrap().0,
            "telemetry.sensors[0]"
        );
    }

    #[test]
    fn invalid_new_sensor_leaves_no_staged_draft_and_edit_promotes_the_same_draft() {
        let mut session = Session::default();
        session
            .open(&fixture("layout-references.bin"), None)
            .unwrap();
        let draft = |physical: &str| SensorDraft {
            values: ["Bench", "0", "1", "0", "0", physical, "6803"].map(str::to_owned),
        };
        assert!(session.create_draft(draft("GG")).is_err());
        assert!(!session.has_edits());
        assert!(!session.unsaved);
        assert_eq!(session.create_draft(draft("")).unwrap(), Target::Draft(0));
        assert!(session.health().unwrap().coverage[0].contains("drafts excluded"));
        assert!(session.update_draft(0, draft("GG")).is_err());
        assert_eq!(session.draft(0).unwrap().values[5], "");
        assert_eq!(
            session.update_draft(0, draft("05")).unwrap(),
            Target::Sensor(2)
        );
        assert!(session.draft(0).is_none());
        assert!(session.update_draft(0, draft("")).is_err());
    }

    #[test]
    fn discard_restores_in_memory_sources_and_keeps_the_export_for_validation() {
        let mut session = Session::default();
        let dir = std::env::temp_dir().join(format!("ethos-discard-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let current = dir.join("current.bin");
        let saved = dir.join("export.bin");
        std::fs::copy(fixture("layout-references.bin"), &current).unwrap();
        let backup = fixture("default.bin");
        session.open(&current, Some(&backup)).unwrap();
        let differences = session.differences.clone();
        let original_bytes = session.model().unwrap().to_bytes();
        // Simulate a disconnected backup drive after opening.
        std::fs::remove_file(&current).unwrap();
        session
            .delete_sensors(&[Target::Sensor(1)], true, false)
            .unwrap();
        session.save(&saved, false).unwrap();
        session.stage(0, "05", "6803").unwrap();
        session.copy_sensors(&[Target::Sensor(0)]).unwrap();
        session.create_draft(SensorDraft::default()).unwrap();
        assert_eq!(session.field_value("timers.count").as_deref(), Some("2"));
        session.discard_edits();

        assert_eq!(session.model().unwrap().to_bytes(), original_bytes);
        assert_eq!(session.field_value("timers.count").as_deref(), Some("3"));
        assert_eq!(session.current.as_ref().unwrap().path, current);
        assert_eq!(session.backup.as_ref().unwrap().path, backup);
        assert_eq!(session.differences, differences);
        assert!(!session.has_edits() && !session.unsaved && !session.can_paste());
        assert_eq!(session.last_export.as_ref(), Some(&saved));
        assert_eq!(Model::open(&saved).unwrap().sensors().len(), 1);
        std::fs::remove_file(saved).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn structural_preview_keeps_the_sensor_name_from_before_deletion() {
        let mut session = Session::default();
        session.open(&fixture("throttle-after.bin"), None).unwrap();
        session.stage(1, "03", "6803").unwrap();
        session
            .delete_sensors(&[Target::Sensor(0)], false, false)
            .unwrap();
        assert_eq!(session.model().unwrap().sensors()[1].name, "Throttle temp");
        session.stage(1, "03", "6804").unwrap();
        let frozen = session.rows(&View::Staged, "6803");
        assert_eq!(frozen.len(), 1);
        assert_eq!(
            frozen[0].cells[0],
            "Throttle volts / Application ID (slot 1 when staged)"
        );
        assert!(frozen[0].target.is_none());
        let active = session.rows(&View::Staged, "6804");
        assert_eq!(
            active[0].target,
            Some(Target::Field("telemetry.sensors[1].application_id".into()))
        );
    }

    #[test]
    fn a_repair_uses_the_current_slot_after_reordering() {
        let mut session = Session::default();
        session
            .open(
                &fixture("throttle-reordered.bin"),
                Some(&fixture("throttle-after.bin")),
            )
            .unwrap();
        let view = View::Differences(None);
        let changes = session.rows(&view, "Throttle amps [slot 0].application_id");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].target, Some(Target::Sensor(1)));
        assert_eq!(changes[0].section.as_deref(), Some("Telemetry"));
        assert_eq!(session.model().unwrap().sensors()[1].name, "Throttle amps");
        assert!(session
            .rows(&view, "Moved")
            .iter()
            .all(|row| row.target.is_none()));
        assert!(session
            .rows(&view, "Removed")
            .iter()
            .all(|row| row.target.is_none()));

        session
            .delete_sensors(&[Target::Sensor(0)], false, false)
            .unwrap();
        assert!(session
            .rows(&view, "")
            .iter()
            .all(|row| row.target.is_none()));
    }

    #[test]
    fn bulk_validation_leaves_pending_edits_and_clipboard_intact() {
        let mut session = Session::default();
        session.open(&fixture("xact-matrix.bin"), None).unwrap();
        let group: Vec<_> = (0..6).map(Target::Sensor).collect();
        let mixed = [Target::Sensor(0), Target::Sensor(6)];
        session.copy_sensors(&group).unwrap();
        assert!(session.copy_sensors(&mixed).is_err());
        assert_eq!(session.copied_group(), Some((6, 3, 0x6800)));
        assert!(session.stage_group(&group, "04", "6810").is_err());
        assert!(session.stage_group(&mixed, "04", "6804").is_err());
        assert!(session.stage(0, "03", "6810").is_err());
        assert!(session.paste_sensors(Some(("04", "6810"))).is_err());
        assert!(!session.has_edits());
        assert_eq!(session.model().unwrap().sensors().len(), 96);
        session.stage_group(&group, "03", "6804").unwrap();
        assert_eq!(session.pending.len(), 6);
        for target in &group {
            session.remove(target);
        }
        assert!(!session.has_edits());
        let pasted = session.paste_sensors(Some(("04", "680F"))).unwrap();
        assert_eq!(pasted, (96..102).map(Target::Sensor).collect::<Vec<_>>());
        assert_eq!(session.ids(0), Some((3, 0x6800)));
        assert_eq!(session.ids(96), Some((4, 0x680f)));
        assert!(session.export_warnings().unwrap().is_empty());
    }

    #[test]
    fn mixes_loaded_pasted_and_blank_selections_then_reopens_the_export() {
        let mut session = Session::default();
        let original = fixture("layout-references.bin");
        session.open(&original, None).unwrap();
        let blank = session.create_draft(SensorDraft::default()).unwrap();
        assert!(session.preview().unwrap_err().contains("Routing"));
        session.copy_sensors(&[Target::Sensor(0)]).unwrap();
        session.paste_sensors(None).unwrap();
        assert!(session.preview().is_err());
        let selection = [blank, Target::Sensor(1), Target::Sensor(2)];
        let preview = session.deletion_preview(&selection, true).unwrap();
        assert_eq!(preview.count(), 5);
        assert_eq!(preview.selected.len(), 2);
        assert_eq!(preview.drafts, ["New sensor draft 1"]);
        assert_eq!(preview.direct, ["Ref timer (timers[0])"]);
        assert_eq!(preview.indirect, ["Value (screens[0].widgets[1])"]);
        assert!(preview.blockers.is_empty());
        assert!(session.delete_sensors(&selection, false, false).is_err());
        assert_eq!(session.rows(&View::ManageSensors, "").len(), 4);
        session.delete_sensors(&selection, true, false).unwrap();
        let dir = std::env::temp_dir().join(format!("ethos-session-delete-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("export.bin");
        session.save(&path, false).unwrap();
        let reopened = Model::open(&path).unwrap();
        assert_eq!(reopened.sensors().len(), 1);
        assert_eq!(reopened.field("timers.count").unwrap().value, "2");
        assert_eq!(Model::open(&original).unwrap().sensors().len(), 2);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn pending_key_conflict_can_be_overridden_or_resolved_by_deleting_the_other_sensor() {
        let mut session = Session::default();
        session
            .open(&fixture("layout-references.bin"), None)
            .unwrap();
        for (name, physical) in [("Keep sensor", "05"), ("Delete sensor", "06")] {
            let draft = SensorDraft {
                values: [name, "0", "1", "0", "0", physical, "6803"].map(str::to_owned),
            };
            session.create_draft(draft).unwrap();
        }
        session.stage(2, "06", "6803").unwrap();
        let report = session.health().unwrap();
        let fields = report
            .defects
            .iter()
            .flat_map(|defect| defect.fields())
            .collect::<Vec<_>>();
        for slot in [2, 3] {
            let key = format!("telemetry.sensors[{slot}].application_id");
            assert!(fields.contains(&key));
            assert_eq!(session.finding_target(&key), Some(Target::Sensor(slot)));
        }
        assert!(session.has_edits());
        assert!(session.export_warnings().unwrap()[0].contains("duplicate S.Port key"));
        let dir =
            std::env::temp_dir().join(format!("ethos-session-conflict-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("with-warning.bin");
        assert!(session.save(&path, false).is_err());
        assert!(!path.exists());
        session.save(&path, true).unwrap();
        assert_eq!(Model::open(&path).unwrap().sensors()[2].physical_id, 6);

        let selection = [Target::Sensor(3)];
        assert!(session
            .deletion_preview(&selection, false)
            .unwrap()
            .blockers
            .is_empty());
        session.delete_sensors(&selection, false, false).unwrap();
        assert!(session.export_warnings().unwrap().is_empty());
        let resolved = dir.join("resolved.bin");
        session.save(&resolved, false).unwrap();
        let reopened = Model::open(&resolved).unwrap();
        assert_eq!(reopened.sensors().len(), 3);
        assert_eq!(reopened.sensors()[2].name, "Keep sensor");
        assert_eq!(reopened.sensors()[2].physical_id, 6);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(resolved).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn failed_open_preserves_current_comparison_and_pending_edits() {
        let mut session = Session::default();
        let current = fixture("throttle-after.bin");
        let backup = fixture("throttle-before.bin");
        session.open(&current, Some(&backup)).unwrap();
        let (slot, phys) = session
            .current
            .as_ref()
            .unwrap()
            .model
            .sensors()
            .iter()
            .find(|s| s.application_id == 0x6802)
            .map(|s| (s.slot, s.physical_id))
            .unwrap();
        session.stage(slot, &format!("{phys:02X}"), "6803").unwrap();
        assert!(session.open(&fixture("absent-file.bin"), None).is_err());
        assert_eq!(session.current.as_ref().unwrap().path, current);
        assert_eq!(session.backup.as_ref().unwrap().path, backup);
        assert_eq!(session.preview().unwrap().len(), 1);
        assert_eq!(session.rows(&View::Staged, "6803").len(), 1);
        session.stage(slot, &format!("{phys:02X}"), "6802").unwrap();
        assert!(!session.has_edits());
    }

    #[test]
    fn a_physical_only_row_preserves_the_locked_application_id() {
        let mut session = Session::default();
        session.open(&fixture("sensor-variants.bin"), None).unwrap();
        let (slot, old_physical, old_application) = session
            .current
            .as_ref()
            .unwrap()
            .model
            .sensors()
            .iter()
            .find(|sensor| session.id_permissions(sensor.slot) == (true, false))
            .map(|s| (s.slot, s.physical_id, s.application_id))
            .unwrap();
        let replacement = (old_physical + 1) % 0x1C;
        session
            .stage(slot, &format!("{replacement:02X}"), "")
            .unwrap();
        assert_eq!(session.ids(slot), Some((replacement, old_application)));
        let path = format!("telemetry.sensors[{slot}].application_id");
        assert_eq!(session.finding_target(&path), Some(Target::Sensor(slot)));
        let edit = session.pending[&slot];
        assert_eq!(edit.application_id, None);
        assert_eq!(session.preview().unwrap().len(), 1);
    }

    #[test]
    fn export_refuses_both_inputs_and_existing_hard_links() {
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("editor-export-{}-{nonce}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        let current = directory.join("current.bin");
        let backup = directory.join("backup.bin");
        fs::copy(fixture("throttle-after.bin"), &current).unwrap();
        fs::copy(fixture("throttle-before.bin"), &backup).unwrap();
        let baseline = [fs::read(&current).unwrap(), fs::read(&backup).unwrap()];
        let alias = directory.join("existing link.bin");
        fs::hard_link(&backup, &alias).unwrap();
        let mut session = Session::default();
        session.open(&current, Some(&backup)).unwrap();
        session.stage(0, "03", "6803").unwrap();
        for dest in [&current, &backup, &alias] {
            assert!(session.save(dest, false).is_err());
        }
        assert_eq!(fs::read(&current).unwrap(), baseline[0]);
        assert_eq!(fs::read(&backup).unwrap(), baseline[1]);
        assert_eq!(fs::read(&alias).unwrap(), baseline[1]);
        for path in [alias, backup, current] {
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn invalid_hex_never_stages_an_edit() {
        let mut session = Session::default();
        session.open(&fixture("throttle-after.bin"), None).unwrap();
        let slot = session.current.as_ref().unwrap().model.sensors()[0].slot;
        for (physical, application) in [
            ("1C", "6802"),
            ("03", "-1"),
            ("03", "10000"),
            ("", "6802"),
            ("03", "zz"),
        ] {
            assert!(session.stage(slot, physical, application).is_err());
            assert!(!session.has_edits());
        }
    }

    #[test]
    fn settings_rows_and_help_identify_opaque_and_unresolved_enums() {
        let mut session = Session::default();
        session.open(&fixture("default.bin"), None).unwrap();
        let rows = session.rows(&View::Settings(None), "");
        let access_of = |path: &str| {
            rows.iter()
                .find(|r| r.cells[0] == path)
                .unwrap_or_else(|| panic!("missing row {path}"))
                .cells[3]
                .clone()
        };
        assert_eq!(access_of("model.airframe_options"), "Opaque");
        assert_eq!(access_of("rf.modules[0].failsafe_mode"), "Unresolved enum");
        assert_eq!(access_of("model.type"), "Read only");

        let opaque_help = session.field_help(session.field("model.airframe_options").unwrap());
        assert!(opaque_help.contains("Opaque region"), "{opaque_help}");
        let unresolved_help =
            session.field_help(session.field("rf.modules[0].failsafe_mode").unwrap());
        assert!(
            unresolved_help.contains("Stored enum 0 (unresolved)"),
            "{unresolved_help}"
        );
    }
}
