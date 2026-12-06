use super::{crc16, Error, Field, Model, Result, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub(crate) const SENSORS: &str = "telemetry.sensors";

#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub path: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Reference {
    pub offset: usize,
    pub collection: &'static str,
    pub slot: usize,
    category: u8,
}

impl Reference {
    pub(crate) fn source(offset: usize, category: u8, member: u16) -> Option<Self> {
        let collection = match category {
            13 => "logic_switches",
            14 | 15 => "trims",
            16 => "channels",
            17 => "variables",
            21 => "timers",
            22 | 23 => SENSORS,
            24 => "flight_modes",
            29 => "lua.sources",
            _ => return None,
        };
        Some(Self {
            offset,
            collection,
            slot: member.into(),
            category,
        })
    }

    pub(crate) fn curve(offset: usize, slot: u8) -> Self {
        Self {
            offset,
            collection: "curves",
            slot: slot.into(),
            category: 0,
        }
    }

    pub(crate) fn target(&self) -> String {
        format!("{}[{}]", self.collection, self.slot)
    }

    fn patch(&self, slot: usize) -> (Range<usize>, Vec<u8>) {
        if self.category == 0 {
            (self.offset..self.offset + 1, vec![slot as u8 + 2])
        } else {
            (
                self.offset + 2..self.offset + 4,
                (slot as u16).to_le_bytes().to_vec(),
            )
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReferenceStatus {
    Resolved,
    Missing,
    Unknown,
}

#[derive(Debug)]
pub struct DependencyLink {
    pub owner: String,
    pub field: String,
    pub target: String,
    pub status: ReferenceStatus,
}

#[derive(Default)]
pub struct Dependencies {
    pub names: BTreeMap<String, String>,
    pub outgoing: BTreeMap<String, BTreeSet<String>>,
    pub incoming: BTreeMap<String, BTreeSet<String>>,
    pub links: Vec<DependencyLink>,
    pub unused: Vec<String>,
    pub notes: Vec<String>,
}

impl Dependencies {
    pub fn label(&self, path: &str) -> String {
        match self.names.get(path) {
            Some(name) if !name.is_empty() => format!("{name} ({path})"),
            Some(_) => path.to_owned(),
            None if self
                .links
                .iter()
                .any(|link| link.target == path && link.status == ReferenceStatus::Missing) =>
            {
                format!("{path} (missing)")
            }
            None => format!("{path} (unresolved)"),
        }
    }

    fn link(&mut self, field: &str, collection: &str, slot: usize, counts: &BTreeMap<&str, usize>) {
        let owner = object_path(field).to_owned();
        let target = format!("{collection}[{slot}]");
        // A slot absent from the table of decoded names alone proves nothing.
        // Lua implementations are external. Extra trim member numbering is unverified.
        let status = if self.names.contains_key(&target) {
            ReferenceStatus::Resolved
        } else if counts.get(collection).is_some_and(|&n| slot >= n)
            && collection != "lua.sources"
            && (collection != "trims"
                || slot != usize::from(u16::MAX) && counts.get("extra_trims") == Some(&0))
        {
            ReferenceStatus::Missing
        } else {
            self.notes.push(format!("{field}: cannot resolve {target}"));
            ReferenceStatus::Unknown
        };
        self.outgoing
            .entry(owner.clone())
            .or_default()
            .insert(target.clone());
        self.incoming
            .entry(target.clone())
            .or_default()
            .insert(owner.clone());
        self.links.push(DependencyLink {
            owner,
            field: field.into(),
            target,
            status,
        });
    }
}

pub struct DeletePreview {
    pub removed: Vec<String>,
    pub blockers: Vec<String>,
}

fn split_slot(path: &str) -> Option<(&str, usize)> {
    let (collection, slot) = path.strip_suffix(']')?.rsplit_once('[')?;
    Some((collection, slot.parse().ok()?))
}

fn external_file(field: &Field) -> bool {
    let Value::Text(text) = &field.typed else {
        return false;
    };
    match field.path.rsplit('.').next() {
        Some("file" | "background" | "bitmap" | "path" | "audio") => !text.is_empty(),
        // Timer actions are exposed as a single JSON row. Only Play file
        // actions can have filenames.
        Some("audio_actions") => {
            serde_json::from_str::<Vec<serde_json::Value>>(text).is_ok_and(|actions| {
                actions
                    .iter()
                    .any(|a| a["filename"].as_str().is_some_and(|s| !s.is_empty()))
            })
        }
        _ => false,
    }
}

fn object_path(path: &str) -> &str {
    if let Some((index, _)) = path
        .match_indices(']')
        .nth(usize::from(path.contains("].widgets[")))
    {
        &path[..=index]
    } else {
        path.split('.').next().unwrap_or(path)
    }
}

/// Apply non-overlapping patches in original file coordinates and rebuild the envelope.
pub(crate) fn patched_model(
    original: &Model,
    mut patches: Vec<(Range<usize>, Vec<u8>)>,
    allow_existing_unverified: bool,
) -> Result<Model> {
    let bytes = &original.bytes;
    patches.sort_by_key(|(range, _)| (range.start, range.end));
    let mut output = Vec::with_capacity(bytes.len());
    let mut end = 0;
    for (range, replacement) in patches {
        if range.start < end || range.end > bytes.len() {
            return Err(Error::Invalid(
                "Overlapping or invalid model patches".into(),
            ));
        }
        output.extend_from_slice(&bytes[end..range.start]);
        output.extend_from_slice(&replacement);
        end = range.end;
    }
    output.extend_from_slice(&bytes[end..]);
    let size = u32::try_from(output.len() - 16)
        .map_err(|_| Error::Invalid("header.payload_length: output too large".into()))?;
    output[8..12].copy_from_slice(&size.to_le_bytes());
    let crc = crc16(&output[16..]);
    output[14..16].copy_from_slice(&crc.to_le_bytes());
    let reopened = Model::parse(&output)?;
    if allow_existing_unverified {
        original.verify_unverified_region(&reopened)?;
    } else if let Some(warning) = reopened.warnings.first() {
        return Err(Error::Invalid(format!(
            "Edited model failed read-back: {warning}"
        )));
    }
    Ok(reopened)
}

impl Model {
    pub fn dependency_object(&self, path: &str) -> String {
        object_path(path).to_owned()
    }

    fn reference_owner(&self, offset: usize) -> String {
        if let Some(record) = self
            .records
            .iter()
            .find(|record| record.range.contains(&offset))
        {
            return record.path.clone();
        }
        if let Some(index) = self
            .curve_ranges
            .iter()
            .position(|range| range.contains(&offset))
        {
            return format!("curves[{index}]");
        }
        self.fields
            .iter()
            .filter(|field| field.range.contains(&offset) && !field.summary)
            .min_by_key(|field| field.range.len())
            .map_or_else(
                || "model".into(),
                |field| object_path(&field.path).to_owned(),
            )
    }

    pub(crate) fn opaque_dependency_notes(&self) -> Vec<String> {
        let mut notes = self.warnings.clone();
        for field in &self.fields {
            let path = &field.path;
            if path == "model.after_telemetry"
                || path.ends_with(".configuration") && field.typed == Value::Opaque
                || path.contains("].widgets[")
                    && path.ends_with("].key")
                    && matches!(&field.typed, Value::Text(_) | Value::Opaque)
                || path == "lua.sources.count" && field.typed != Value::Integer(0)
                || path == "lua.tasks.count" && field.typed != Value::Integer(0)
            {
                notes.push(if path == "model.after_telemetry" {
                    format!("{path}: dependency coverage is incomplete")
                } else {
                    format!("{path}: external Lua code and opaque settings may contain other references")
                });
            }
        }
        notes
    }

    pub fn dependencies(&self) -> Dependencies {
        let mut graph = Dependencies {
            notes: self.opaque_dependency_notes(),
            ..Dependencies::default()
        };
        let mut counts = BTreeMap::from([("channels", 64)]);
        let mut operands: BTreeMap<usize, &Field> = BTreeMap::new();
        for field in &self.fields {
            let path = field.path.as_str();
            let root = object_path(path);
            let name = graph.names.entry(root.to_owned()).or_default();
            match &path[root.len()..] {
                ".name" if !field.value.is_empty() => name.clone_from(&field.value),
                ".key" | ".layout" | ".type" if name.is_empty() && !field.is_opaque() => {
                    name.clone_from(&field.value)
                }
                _ => {}
            }
            if let (Some(collection), Value::Integer(count)) =
                (path.strip_suffix(".count"), &field.typed)
            {
                counts.insert(collection, *count as usize);
            }
            // Some mix and output parameters enclose both named fields and
            // operands with known framing but no separately named row.
            if matches!(field.typed, Value::Source { .. } | Value::Reference { .. })
                || path.ends_with(".parameters")
            {
                let first = self
                    .references
                    .partition_point(|r| r.offset < field.range.start);
                for r in self.references[first..]
                    .iter()
                    .take_while(|r| r.offset < field.range.end)
                {
                    let entry = operands.entry(r.offset).or_insert(field);
                    if field.range.len() < entry.range.len() {
                        *entry = field;
                    }
                }
            }
        }
        let mut seen = BTreeSet::new();
        for reference in &self.references {
            // On a failed telemetry parse the decoder discards the whole
            // collection. Never attribute its operands to model.unverified.
            if let Some(field) = operands.get(&reference.offset) {
                if seen.insert((&field.path, reference.collection, reference.slot)) {
                    graph.link(&field.path, reference.collection, reference.slot, &counts);
                }
            }
        }
        self.setting_links(&mut graph, &counts);
        if graph.notes.is_empty() {
            graph.unused = graph
                .names
                .keys()
                .filter(|path| {
                    matches!(
                        split_slot(path),
                        Some(("curves" | "logic_switches" | "variables" | "timers", _))
                    ) && !graph.incoming.contains_key(*path)
                })
                .cloned()
                .collect();
        }
        graph
    }

    // These settings identify fixed slots. Keep them out of the packed
    // reference stream used to patch and verify sensor deletion.
    fn setting_links(&self, graph: &mut Dependencies, counts: &BTreeMap<&str, usize>) {
        for field in &self.fields {
            let path = field.path.as_str();
            let root = object_path(path);
            let leaf = &path[root.len()..];
            if let Value::Integer(number) = field.typed {
                let mix_output = root.starts_with("mixes[")
                    && leaf.starts_with(".channels[")
                    && leaf.ends_with("].index");
                let widget_output = root.contains("].widgets[")
                    && leaf.starts_with(".channels[")
                    && split_slot(path)
                        .is_some_and(|(group, i)| counts.get(group).is_some_and(|&n| i < n));
                // Mix destinations and Channels widgets store CH1 as 1.
                // Zero is unassigned. Widget arrays have eight reserved slots.
                if (mix_output || widget_output) && number > 0 {
                    graph.link(path, "channels", number as usize - 1, counts);
                } else if root.starts_with("cross_trims[") {
                    graph.link(path, "trims", number as usize, counts);
                } else if (root.starts_with("trims[") || root.starts_with("extra_trims["))
                    && leaf.starts_with(".lines[")
                    && leaf.ends_with("].value")
                {
                    if let Some((group, slot)) = split_slot(path.trim_end_matches(".value")) {
                        // Only per-flight-mode tables publish a lines.count.
                        // Custom tables have explicit condition operands.
                        if counts.contains_key(group) {
                            graph.link(path, "flight_modes", slot, counts);
                        }
                    }
                }
            }
            if leaf == ".module" && root.starts_with("functions[") {
                if let Value::Enum { raw, .. } = field.typed {
                    graph.link(path, "rf.modules", raw as usize, counts);
                }
            } else if leaf == ".channel_range" && field.summary {
                // Only verified RF / trainer spans get a summary row.
                let start = usize::from(self.bytes[field.range.start]);
                let n = usize::from(self.bytes[field.range.start + 1]);
                for slot in start..start + n {
                    graph.link(path, "channels", slot, counts);
                }
            }
            if leaf == ".screen" && root.starts_with("functions[") {
                graph
                    .notes
                    .push(format!("{path}: screen selector numbering is unverified"));
            } else if matches!(
                field.typed,
                Value::Source {
                    category: 2..=7 | 11 | 28,
                    ..
                } | Value::Source {
                    category: 1,
                    options: 1..,
                    ..
                } | Value::Source {
                    category: 1,
                    member: 1..,
                    ..
                }
            ) {
                graph
                    .notes
                    .push(format!("{path}: unresolved source ({})", field.value));
            } else if field.is_opaque() && matches!(leaf, ".parameters" | ".flight_mode_mask") {
                graph.notes.push(format!(
                    "{path}: opaque settings may contain other references"
                ));
            } else if external_file(field) {
                graph
                    .notes
                    .push(format!("{path}: external file is outside the model"));
            }
        }
    }

    pub fn telemetry_paths(&self) -> Vec<String> {
        self.records
            .iter()
            .filter(|r| r.path.starts_with("telemetry.sensors["))
            .map(|r| r.path.clone())
            .collect()
    }

    fn deletion_range(&self, path: &str) -> Option<Range<usize>> {
        let (collection, slot) = split_slot(path)?;
        if collection == "curves" {
            return self.curve_ranges.get(slot).cloned();
        }
        if !matches!(
            collection,
            SENSORS | "timers" | "logic_switches" | "variables" | "functions" | "mixes"
        ) && !collection.ends_with("].widgets")
        {
            return None;
        }
        self.records
            .iter()
            .find(|r| r.path == path)
            .map(|r| r.range.clone())
    }

    pub fn preview_sensor_delete(&self, slots: &[usize], cascade: bool) -> Result<DeletePreview> {
        self.require_edit_support()?;
        let mut removal = BTreeSet::new();
        for slot in slots {
            let path = format!("{SENSORS}[{slot}]");
            if self.deletion_range(&path).is_none() {
                return Err(Error::Invalid(format!("{path}: sensor is unavailable")));
            }
            removal.insert(path);
        }
        let graph = self.dependencies();
        let mut blockers = self.opaque_dependency_notes();
        let mut queue: Vec<_> = removal.iter().cloned().collect();
        while let Some(target) = queue.pop() {
            if let Some(incoming) = graph.incoming.get(&target) {
                for owner in incoming {
                    if removal.contains(owner) {
                        continue;
                    }
                    if cascade && self.deletion_range(owner).is_some() {
                        removal.insert(owner.clone());
                        queue.push(owner.clone());
                    } else {
                        blockers.push(format!(
                            "{owner} references {target}{}",
                            if cascade {
                                " and cannot be cascade-deleted"
                            } else {
                                ""
                            }
                        ));
                    }
                }
            }
        }
        blockers.sort();
        blockers.dedup();
        Ok(DeletePreview {
            removed: removal.into_iter().collect(),
            blockers,
        })
    }

    pub fn delete_sensors(&self, slots: &[usize], cascade: bool) -> Result<Self> {
        self.delete_sensors_with_override(slots, cascade, false)
    }

    pub fn delete_sensors_with_override(
        &self,
        slots: &[usize],
        cascade: bool,
        allow_warnings: bool,
    ) -> Result<Self> {
        if slots.is_empty() {
            return Ok(self.clone());
        }
        let preview = self.preview_sensor_delete(slots, cascade)?;
        if !allow_warnings && !preview.blockers.is_empty() {
            return Err(Error::Invalid(preview.blockers.join("\n")));
        }

        let mut removed_slots: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        let mut removals = Vec::new();
        for path in &preview.removed {
            let (collection, slot) = split_slot(path).expect("deletable record has a slot");
            let range = self
                .deletion_range(path)
                .expect("preview verified a record boundary");
            let replacement = if collection.ends_with("].widgets") {
                // Screen geometry keeps its widget positions. An empty widget is an eight-byte zero key.
                vec![0; 8]
            } else {
                removed_slots.entry(collection).or_default().insert(slot);
                Vec::new()
            };
            removals.push((range, replacement));
        }
        if allow_warnings {
            let cleared: Vec<_> = self
                .references
                .iter()
                .filter(|reference| {
                    removed_slots
                        .get(reference.collection)
                        .is_some_and(|slots| slots.contains(&reference.slot))
                        && !removals
                            .iter()
                            .any(|(range, _)| range.contains(&reference.offset))
                })
                .map(|reference| {
                    // Both source and curve selector encodings use a single zero for None.
                    let width = if reference.category == 0 { 1 } else { 4 };
                    (reference.offset..reference.offset + width, vec![0])
                })
                .collect();
            removals.extend(cleared);
        }
        removals.sort_by_key(|(range, _)| range.start);
        let mut patches = removals.clone();
        let mut expected_counts = Vec::new();
        for (collection, slots) in &removed_slots {
            let path = format!("{collection}.count");
            let field = self
                .field(&path)
                .ok_or_else(|| Error::Invalid(format!("{path}: missing count")))?;
            let count = u16::from_le_bytes(
                self.bytes[field.range.clone()]
                    .try_into()
                    .map_err(|_| Error::Invalid(format!("{path}: unsupported count")))?,
            );
            let expected = count
                .checked_sub(slots.len() as u16)
                .ok_or_else(|| Error::Invalid(format!("{path}: invalid count")))?;
            patches.push((field.range.clone(), expected.to_le_bytes().to_vec()));
            expected_counts.push((path, expected));
        }

        let mut expected = Vec::new();
        for reference in &self.references {
            if removals
                .iter()
                .any(|(range, _)| range.contains(&reference.offset))
            {
                continue;
            }
            let mut retained = reference.clone();
            if let Some(removed) = removed_slots.get(reference.collection) {
                if removed.contains(&reference.slot) {
                    return Err(Error::Invalid(format!(
                        "{} still references {}",
                        self.reference_owner(reference.offset),
                        reference.target()
                    )));
                }
                retained.slot -= removed.range(..reference.slot).count();
                if retained.slot != reference.slot {
                    patches.push(reference.patch(retained.slot));
                }
            }
            retained.offset -= removals
                .iter()
                .take_while(|(range, _)| range.end <= reference.offset)
                .map(|(range, replacement)| range.len() - replacement.len())
                .sum::<usize>();
            expected.push(retained);
        }
        let reopened = patched_model(self, patches, allow_warnings)?;
        if reopened.references != expected
            || expected_counts.iter().any(|(path, count)| {
                reopened
                    .field(path)
                    .is_none_or(|field| field.typed != Value::Integer((*count).into()))
            })
        {
            return Err(Error::Invalid(
                "Sensor deletion failed reference or count read-back".into(),
            ));
        }
        Ok(reopened)
    }
}
