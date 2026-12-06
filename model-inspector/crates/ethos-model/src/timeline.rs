//! Read-only history for dated ETHOS backups.
use crate::{compare, Difference, Error, Model, Result};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
};
use zip::{read::ZipFile, ZipArchive};

type SensorRoute = (u8, u8, u8, u8, u8, String);

#[derive(Clone, Debug, Serialize)]
pub struct BackupModel {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_member: Option<String>,
    pub name: String,
    #[serde(skip)]
    keys: Vec<(u8, u8, u8, u8, u8, u16)>,
    #[serde(skip)]
    routes: Vec<SensorRoute>,
}

impl BackupModel {
    fn read(
        path: PathBuf,
        archive_member: Option<String>,
        model: Model,
    ) -> Result<(Self, Vec<String>)> {
        let source = source_label(&path, archive_member.as_deref());
        let name = model
            .field("model.name")
            .ok_or_else(|| Error::Invalid(format!("{source}: no decoded model name")))?
            .value
            .clone();
        let mut keys: Vec<_> = model.sensors().iter().map(crate::Sensor::key).collect();
        keys.sort_unstable();
        let mut routes: Vec<_> = model
            .sensors()
            .iter()
            .map(|s| {
                (
                    s.module,
                    s.band,
                    s.routing,
                    s.sub_id,
                    s.physical_id,
                    s.name.to_lowercase(),
                )
            })
            .collect();
        routes.sort_unstable();
        let warnings = model
            .warnings()
            .iter()
            .map(|warning| format!("{source}: {warning}"))
            .collect();
        Ok((
            Self {
                path,
                archive_member,
                name,
                keys,
                routes,
            },
            warnings,
        ))
    }

    pub fn open(&self) -> Result<Model> {
        match &self.archive_member {
            Some(member) => open_zip_model(&self.path, member),
            None => Model::open(&self.path),
        }
    }

    pub fn label_under(&self, root: &Path) -> String {
        let path = self.path.strip_prefix(root).unwrap_or(&self.path);
        source_label(path, self.archive_member.as_deref())
    }

    fn model_path(&self) -> &Path {
        self.archive_member
            .as_deref()
            .and_then(|member| member.rsplit(['/', '\\']).next())
            .map_or(&self.path, Path::new)
    }

    fn stem(&self) -> &str {
        self.model_path()
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("")
    }
}

fn source_label(path: &Path, member: Option<&str>) -> String {
    match member {
        Some(member) => format!("{}::{member}", path.display()),
        None => path.display().to_string(),
    }
}

fn open_zip(path: &Path) -> Result<ZipArchive<BufReader<File>>> {
    let source = path.display();
    let file = File::open(path).map_err(|error| Error::Io(format!("{source}: {error}")))?;
    ZipArchive::new(BufReader::new(file))
        .map_err(|error| Error::Invalid(format!("{source}: {error}")))
}

fn open_zip_model(path: &Path, member: &str) -> Result<Model> {
    let source = source_label(path, Some(member));
    let mut zip = open_zip(path)?;
    let entry = zip
        .by_name(member)
        .map_err(|error| Error::Invalid(format!("{source}: {error}")))?;
    read_zip_model(entry).map_err(|error| Error::Invalid(format!("{source}: {error}")))
}

fn read_zip_model<R: Read>(entry: ZipFile<'_, R>) -> Result<Model> {
    const MAX_MODEL_BYTES: u64 = 16 * 1024 * 1024;
    let size = entry.size();
    if !entry.is_file() || size > MAX_MODEL_BYTES {
        return Err(Error::Invalid(
            "expected a regular model file up to 16 MiB".into(),
        ));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    entry.take(size + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size {
        return Err(Error::Invalid(
            "model entry size differs from ZIP directory".into(),
        ));
    }
    Model::parse_owned(bytes)
}

fn zip_models(
    path: &Path,
    warnings: &mut Vec<String>,
    include_model_warnings: bool,
) -> Result<Option<Vec<BackupModel>>> {
    let mut zip = open_zip(path)?;
    let mut models = None;
    for index in 0..zip.len() {
        let Some(Ok(name)) = zip.name_for_index(index) else {
            warnings.push(format!(
                "{}: unreadable ZIP member name at index {index}",
                path.display()
            ));
            continue;
        };
        if !is_zip_model_name(&name) {
            continue;
        }
        let name = name.into_owned();
        let models = models.get_or_insert_with(Vec::new);
        let source = source_label(path, Some(&name));
        let result = zip
            .by_index(index)
            .map_err(|error| Error::Invalid(error.to_string()))
            .and_then(read_zip_model)
            .map_err(|error| Error::Invalid(format!("{source}: {error}")))
            .and_then(|model| BackupModel::read(path.into(), Some(name), model));
        match result {
            Ok((model, model_warnings)) => {
                models.push(model);
                if include_model_warnings {
                    warnings.extend(model_warnings);
                }
            }
            Err(error) => warnings.push(error.to_string()),
        }
    }
    Ok(models)
}

fn is_zip_model_name(name: &str) -> bool {
    let mut parts = name.split(['/', '\\']);
    parts
        .by_ref()
        .any(|part| part.eq_ignore_ascii_case("models"))
        && parts
            .next_back()
            .is_some_and(|part| extension_is_bin(Path::new(part)))
}

#[derive(Clone, Debug)]
pub struct BackupSnapshot {
    pub date: String,
    pub directory: PathBuf,
    pub models: Vec<BackupModel>,
}

#[derive(Debug)]
pub struct BackupHistory {
    pub snapshots: Vec<BackupSnapshot>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    Matched,
    Ambiguous,
    Missing,
}

#[derive(Clone, Debug, Serialize)]
pub struct MatchCandidate {
    pub model_index: usize,
    pub model: BackupModel,
    pub evidence: Vec<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TimelineSnapshot {
    pub date: String,
    pub directory: PathBuf,
    pub snapshot_index: usize,
    pub status: MatchStatus,
    pub model: Option<BackupModel>,
    pub candidates: Vec<MatchCandidate>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TimelineChange {
    pub earlier: BackupModel,
    pub later: BackupModel,
    pub earlier_date: String,
    pub later_date: String,
    pub differences: Vec<Difference>,
    pub hidden_runtime: usize,
}

#[derive(Debug, Serialize)]
pub struct Timeline {
    pub snapshots: Vec<TimelineSnapshot>,
    pub changes: Vec<TimelineChange>,
    pub warnings: Vec<String>,
}

pub fn is_runtime_difference(difference: &Difference) -> bool {
    difference.path == "model.runtime"
}

pub fn is_derived_header_difference(difference: &Difference) -> bool {
    matches!(
        difference.path.as_str(),
        "header.crc" | "header.payload_length"
    )
}

impl BackupHistory {
    pub fn scan(root: &Path) -> Result<Self> {
        Self::scan_impl(root, true)
    }

    /// Limit warnings to discovery and read failures. Health reports already
    /// include coverage warnings for each successfully opened model.
    pub fn scan_for_health(root: &Path) -> Result<Self> {
        Self::scan_impl(root, false)
    }

    fn scan_impl(root: &Path, include_model_warnings: bool) -> Result<Self> {
        let root = std::path::absolute(root)?;
        let mut snapshots = BTreeMap::new();
        let mut warnings = Vec::new();
        let mut pending = vec![(root.clone(), None, false)];
        while let Some((directory, inherited, inside_models)) = pending.pop() {
            let model_root = directory
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("models"))
                && directory
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name.eq_ignore_ascii_case("radio"));
            let inside_models = inside_models || model_root;
            let snapshot = if inside_models {
                inherited
            } else {
                directory_date(&directory)
                    .map(|date| (date, directory.clone()))
                    .or(inherited)
            };
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if directory == root => {
                    return Err(Error::Io(format!("{}: {error}", root.display())));
                }
                Err(error) => {
                    warnings.push(format!("{}: {error}", directory.display()));
                    continue;
                }
            };
            if let Some(key) = snapshot.as_ref().filter(|_| model_root) {
                snapshots.entry(key.clone()).or_insert_with(Vec::new);
            }
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        warnings.push(format!("{}: {error}", directory.display()));
                        continue;
                    }
                };
                let path = entry.path();
                let kind = match entry.file_type() {
                    Ok(kind) => kind,
                    Err(error) => {
                        warnings.push(format!("{}: {error}", path.display()));
                        continue;
                    }
                };
                if kind.is_dir() {
                    pending.push((path, snapshot.clone(), inside_models));
                } else if kind.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
                {
                    let Some(date) = path
                        .file_stem()
                        .and_then(|stem| component_date(stem.to_str()?))
                    else {
                        continue;
                    };
                    match zip_models(&path, &mut warnings, include_model_warnings) {
                        Ok(Some(models)) => {
                            snapshots.insert((date, path), models);
                        }
                        Ok(None) => {}
                        Err(error) => {
                            warnings.push(error.to_string());
                            snapshots.insert((date, path), Vec::new());
                        }
                    }
                } else if inside_models && kind.is_file() && extension_is_bin(&path) {
                    let Some(key) = &snapshot else { continue };
                    let models = snapshots.entry(key.clone()).or_insert_with(Vec::new);
                    match Model::open(&path).and_then(|model| BackupModel::read(path, None, model))
                    {
                        Ok((model, model_warnings)) => {
                            models.push(model);
                            if include_model_warnings {
                                warnings.extend(model_warnings);
                            }
                        }
                        Err(error) => warnings.push(error.to_string()),
                    }
                }
            }
        }
        let snapshots: Vec<_> = snapshots
            .into_iter()
            .map(|((date, directory), mut models)| {
                models.sort_by(|a, b| {
                    (&a.path, &a.archive_member).cmp(&(&b.path, &b.archive_member))
                });
                BackupSnapshot {
                    date,
                    directory,
                    models,
                }
            })
            .collect();
        if snapshots.iter().all(|snapshot| snapshot.models.is_empty()) {
            warnings.sort();
            let detail = warnings
                .first()
                .map_or(String::new(), |warning| format!(" ({warning})"));
            return Err(Error::Invalid(format!(
                "{}: no supported ETHOS models in dated backup folders or ZIP archives{detail}",
                root.display()
            )));
        }
        warnings.sort();
        Ok(Self {
            snapshots,
            warnings,
        })
    }

    pub fn trace(
        &self,
        model: &str,
        selections: &BTreeMap<usize, usize>,
        include_runtime: bool,
    ) -> Result<Timeline> {
        let selector = Selector::new(model)?;
        let direct: Vec<_> = self
            .snapshots
            .iter()
            .map(|snapshot| ranked_candidates(snapshot, |model| selector.evidence(model)))
            .collect();
        let direct_anchor = direct
            .iter()
            .position(|candidates| matches!(candidates.as_slice(), [_]));
        let anchor = direct_anchor.or_else(|| selections.keys().next().copied());
        if anchor.is_none() && direct.iter().all(Vec::is_empty) {
            // A directly selected legacy member was omitted from the index.
            if let (Some((archive, member)), Some(absolute)) = (selector.archive, &selector.path) {
                if let Some(snapshot) = self.snapshots.iter().find(|snapshot| {
                    &snapshot.directory == absolute || snapshot.directory.ends_with(archive)
                }) {
                    if is_zip_model_name(member) {
                        open_zip_model(&snapshot.directory, member)?;
                    }
                }
            }
            return Err(Error::Invalid(format!("no backup matches model {model:?}")));
        }
        if let Some((index, selected)) =
            anchor.and_then(|index| selections.get(&index).map(|selected| (index, *selected)))
        {
            if selector.path.is_some()
                && !direct[index].is_empty()
                && !direct[index]
                    .iter()
                    .any(|candidate| candidate.model_index == selected)
            {
                return Err(Error::Invalid(format!(
                    "backup selection {index}={selected} conflicts with the selected model path"
                )));
            }
        }
        self.build_timeline(direct, anchor, selections, include_runtime)
    }

    pub fn trace_from(
        &self,
        snapshot_index: usize,
        model_index: usize,
        selections: &BTreeMap<usize, usize>,
        include_runtime: bool,
    ) -> Result<Timeline> {
        let Some(model) = self
            .snapshots
            .get(snapshot_index)
            .and_then(|s| s.models.get(model_index))
        else {
            return Err(Error::Invalid(format!(
                "invalid starting backup {snapshot_index}={model_index}"
            )));
        };
        if selections
            .get(&snapshot_index)
            .is_some_and(|selected| *selected != model_index)
        {
            return Err(Error::Invalid(
                "selection conflicts with the starting backup model".into(),
            ));
        }
        let mut direct = vec![Vec::new(); self.snapshots.len()];
        direct[snapshot_index].push(MatchCandidate {
            model_index,
            model: model.clone(),
            evidence: vec!["starting model"],
        });
        self.build_timeline(direct, Some(snapshot_index), selections, include_runtime)
    }

    fn build_timeline(
        &self,
        direct: Vec<Vec<MatchCandidate>>,
        anchor: Option<usize>,
        selections: &BTreeMap<usize, usize>,
        include_runtime: bool,
    ) -> Result<Timeline> {
        for (&snapshot, &model) in selections {
            if self
                .snapshots
                .get(snapshot)
                .and_then(|s| s.models.get(model))
                .is_none()
            {
                return Err(Error::Invalid(format!(
                    "invalid backup selection {snapshot}={model}"
                )));
            }
        }
        let mut snapshots: Vec<_> = self
            .snapshots
            .iter()
            .zip(direct)
            .enumerate()
            .map(|(index, (snapshot, candidates))| timeline_snapshot(snapshot, index, candidates))
            .collect();
        if let Some(anchor) = anchor {
            if let Some(&selected) = selections.get(&anchor) {
                snapshots[anchor] = self.confirmed(anchor, selected);
            }
            for indices in [
                (0..anchor).rev().collect::<Vec<_>>(),
                (anchor + 1..snapshots.len()).collect(),
            ] {
                let mut reference = snapshots[anchor].model.clone().expect("matched anchor");
                for index in indices {
                    let snapshot = &self.snapshots[index];
                    let entry = if let Some(&selected) = selections.get(&index) {
                        self.confirmed(index, selected)
                    } else {
                        let candidates =
                            ranked_candidates(snapshot, |model| model_evidence(&reference, model));
                        timeline_snapshot(snapshot, index, candidates)
                    };
                    if let Some(model) = &entry.model {
                        reference = model.clone();
                    }
                    snapshots[index] = entry;
                }
            }
        }
        let mut changes = Vec::new();
        let mut warnings = self.warnings.clone();
        // Keep just one decoded model between comparisons and never bridge an unresolved date.
        let mut previous = None;
        for snapshot in &snapshots {
            let Some(current) = &snapshot.model else {
                previous = None;
                continue;
            };
            let model = match current.open() {
                Ok(model) => model,
                Err(error) => {
                    previous = None;
                    warnings.push(error.to_string());
                    continue;
                }
            };
            if let Some((earlier, earlier_date, earlier_model)) = previous.take() {
                let mut hidden_runtime = 0;
                let differences = compare(&earlier_model, &model)
                    .into_iter()
                    .filter(|diff| {
                        if !include_runtime && is_runtime_difference(diff) {
                            hidden_runtime += 1;
                            return false;
                        }
                        !is_derived_header_difference(diff)
                    })
                    .collect();
                changes.push(TimelineChange {
                    earlier,
                    later: current.clone(),
                    earlier_date,
                    later_date: snapshot.date.clone(),
                    differences,
                    hidden_runtime,
                });
            }
            previous = Some((current.clone(), snapshot.date.clone(), model));
        }
        Ok(Timeline {
            snapshots,
            changes,
            warnings,
        })
    }

    fn confirmed(&self, index: usize, selected: usize) -> TimelineSnapshot {
        let snapshot = &self.snapshots[index];
        timeline_snapshot(
            snapshot,
            index,
            vec![MatchCandidate {
                model_index: selected,
                model: snapshot.models[selected].clone(),
                evidence: vec!["confirmed selection"],
            }],
        )
    }
}

fn timeline_snapshot(
    snapshot: &BackupSnapshot,
    index: usize,
    candidates: Vec<MatchCandidate>,
) -> TimelineSnapshot {
    let (status, model) = match candidates.as_slice() {
        [] => (MatchStatus::Missing, None),
        [candidate] if candidate.evidence.contains(&"similar name") => {
            (MatchStatus::Ambiguous, None)
        }
        [candidate] => (MatchStatus::Matched, Some(candidate.model.clone())),
        _ => (MatchStatus::Ambiguous, None),
    };
    TimelineSnapshot {
        date: snapshot.date.clone(),
        directory: snapshot.directory.clone(),
        snapshot_index: index,
        status,
        model,
        candidates,
    }
}

struct Selector<'a> {
    text: &'a str,
    path: Option<PathBuf>,
    archive: Option<(&'a str, &'a str)>,
}

impl<'a> Selector<'a> {
    fn new(text: &'a str) -> Result<Self> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("provide a model name or filename".into()));
        }
        let archive = text.split_once("::").filter(|(path, _)| {
            Path::new(path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        });
        let path_text = archive.map_or(text, |(path, _)| path);
        let path = (archive.is_some() || path_text.contains(['/', '\\']))
            .then(|| std::path::absolute(path_text))
            .transpose()?;
        Ok(Self {
            text,
            path,
            archive,
        })
    }

    fn evidence(&self, model: &BackupModel) -> (u8, Vec<&'static str>) {
        if let Some(path) = &self.path {
            let matches_path = match (self.archive, model.archive_member.as_deref()) {
                (Some((archive, wanted)), Some(member)) => {
                    (&model.path == path || model.path.ends_with(archive))
                        && same_name(&member.replace('\\', "/"), &wanted.replace('\\', "/"))
                }
                (None, Some(member)) => {
                    Path::new(&member.replace('\\', "/")).ends_with(self.text.replace('\\', "/"))
                }
                (None, None) => &model.path == path || model.path.ends_with(self.text),
                (Some(_), None) => false,
            };
            return if matches_path {
                (1, vec!["selected path"])
            } else {
                (0, vec![])
            };
        }
        let mut evidence = Vec::new();
        if same_name(self.text, &model.name) {
            evidence.push("model name");
        }
        if same_name(self.text, model.stem())
            || model
                .model_path()
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| same_name(self.text, name))
        {
            evidence.push("filename");
        }
        (u8::from(!evidence.is_empty()), evidence)
    }
}

fn ranked_candidates(
    snapshot: &BackupSnapshot,
    evidence: impl Fn(&BackupModel) -> (u8, Vec<&'static str>),
) -> Vec<MatchCandidate> {
    let mut highest = 0;
    let mut candidates = Vec::new();
    for (model_index, model) in snapshot.models.iter().enumerate() {
        let (rank, evidence) = evidence(model);
        if rank > highest {
            highest = rank;
            candidates.clear();
        }
        if rank != 0 && rank == highest {
            candidates.push(MatchCandidate {
                model_index,
                model: model.clone(),
                evidence,
            });
        }
    }
    candidates
}

fn model_evidence(reference: &BackupModel, model: &BackupModel) -> (u8, Vec<&'static str>) {
    let filename = same_name(reference.stem(), model.stem());
    let model_name = same_name(&reference.name, &model.name);
    let keys = !reference.keys.is_empty() && reference.keys == model.keys;
    let route = !reference.routes.is_empty() && reference.routes == model.routes;
    let mut evidence = Vec::new();
    if filename {
        evidence.push("filename");
    }
    if model_name {
        evidence.push("model name");
    }
    if keys {
        evidence.push("telemetry keys");
    }
    if route && !keys {
        evidence.push("telemetry routes and sensor names");
    }
    let rank = match (filename, model_name, keys, route) {
        (true, true, _, _) => 5,
        (true, _, _, _) | (_, true, _, _) => 4,
        (_, _, true, _) => 3,
        (_, _, _, true) => 2,
        _ if similar_name(&reference.name, &model.name)
            || similar_name(reference.stem(), model.stem()) =>
        {
            evidence.push("similar name");
            1
        }
        _ => 0,
    };
    (rank, evidence)
}

fn same_name(left: &str, right: &str) -> bool {
    let left = left.trim();
    !left.is_empty() && left.to_lowercase() == right.trim().to_lowercase()
}

// A one-character edit or short suffix suggests a match that needs confirmation.
fn similar_name(left: &str, right: &str) -> bool {
    let left: Vec<_> = left.trim().to_lowercase().chars().collect();
    let right: Vec<_> = right.trim().to_lowercase().chars().collect();
    let (short, long) = if left.len() <= right.len() {
        (&left, &right)
    } else {
        (&right, &left)
    };
    if short.len() < 4 {
        return false;
    }
    match long.len() - short.len() {
        0 => short.iter().zip(long).filter(|(a, b)| a != b).count() == 1,
        1 => {
            let start = short
                .iter()
                .zip(long)
                .position(|(a, b)| a != b)
                .unwrap_or(short.len());
            short[start..] == long[start + 1..]
        }
        2 | 3 => long.starts_with(short),
        _ => false,
    }
}

fn extension_is_bin(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bin"))
}

fn directory_date(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    if let Some(date) = component_date(name) {
        return Some(date);
    }
    let parent = path.parent()?;
    calendar_date(
        number(parent.parent()?.file_name()?.to_str()?, 4)?,
        number(parent.file_name()?.to_str()?, 2)?,
        number(name, 2)?,
    )
}

fn component_date(name: &str) -> Option<String> {
    let bytes = name.as_bytes();
    for start in 0..bytes.len() {
        if start > 0 && bytes[start - 1].is_ascii_digit() {
            continue;
        }
        let Some(year) = name.get(start..start + 4).and_then(|s| number(s, 4)) else {
            continue;
        };
        let separated = bytes
            .get(start + 4)
            .is_some_and(|b| matches!(b, b'-' | b'_' | b'.' | b' '));
        let month_at = start + if separated { 5 } else { 4 };
        let day_at = month_at + if separated { 3 } else { 2 };
        if separated && bytes.get(month_at + 2) != bytes.get(start + 4) {
            continue;
        }
        let suffix = name.get(day_at + 2..).unwrap_or_default();
        let time = backup_time(suffix);
        if suffix.as_bytes().first().is_some_and(u8::is_ascii_digit) && time.is_none() {
            continue;
        }
        if let (Some(month), Some(day)) = (
            name.get(month_at..month_at + 2).and_then(|s| number(s, 2)),
            name.get(day_at..day_at + 2).and_then(|s| number(s, 2)),
        ) {
            if let Some(date) = calendar_date(year, month, day) {
                return Some(match time {
                    Some(time) => format!("{date} {time}"),
                    None => date,
                });
            }
        }
    }
    None
}

fn backup_time(suffix: &str) -> Option<String> {
    let suffix = suffix.trim_start_matches(['T', 't', '-', '_', '.', ' ']);
    let bytes = suffix.as_bytes();
    let separated = bytes
        .get(2)
        .is_some_and(|b| matches!(b, b'-' | b'_' | b'.' | b':'));
    let minute_at = if separated { 3 } else { 2 };
    let hour = number(suffix.get(..2)?, 2)?;
    let minute = number(suffix.get(minute_at..minute_at + 2)?, 2)?;
    let minute_end = minute_at + 2;
    let numeric_tail = bytes.get(minute_end).is_some_and(u8::is_ascii_digit);
    let second_at = minute_end + usize::from(separated);
    let second_field = suffix
        .get(second_at..second_at + 2)
        .and_then(|s| number(s, 2));
    let has_seconds = if separated {
        bytes.get(minute_end) == bytes.get(2) && second_field.is_some()
    } else {
        numeric_tail
    };
    let seconds = if has_seconds {
        let second = second_field?;
        if bytes.get(second_at + 2).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        second
    } else {
        if numeric_tail {
            return None;
        }
        0
    };
    (hour < 24 && minute < 60 && seconds < 60)
        .then(|| format!("{hour:02}:{minute:02}:{seconds:02}"))
}

fn number(text: &str, width: usize) -> Option<u32> {
    if text.len() == width && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

fn calendar_date(year: u32, month: u32, day: u32) -> Option<String> {
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => return None,
    };
    (year > 0 && (1..=days).contains(&day)).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_date_and_time_components() {
        for (folder, expected) in [
            ("archive/2026/02/08", Some("2026-02-08")),
            ("Suite - 2026-2-08", None),
            ("20260208090327", Some("2026-02-08 09:03:27")),
            ("ETHOS_20260610-2004", Some("2026-06-10 20:04:00")),
            ("ETHOS_202611281019_7DD8", Some("2026-11-28 10:19:00")),
            ("Backup_2026.02.08_18.47.02", Some("2026-02-08 18:47:02")),
            ("東京 2026-02-08T09-03-27", Some("2026-02-08 09:03:27")),
            ("2026-02-29", None),
            ("2024-02-29", Some("2024-02-29")),
            ("120260208", None),
        ] {
            assert_eq!(
                directory_date(Path::new(folder)).as_deref(),
                expected,
                "{folder}"
            );
        }
    }

    #[test]
    fn sorts_same_day_by_time_and_does_not_bridge_an_empty_snapshot() {
        let root = tempfile::tempdir().unwrap();
        let example = include_bytes!("../../../fixtures/throttle-before.bin");
        for folder in [
            "a/2026-02-08_18-00-00/radio/models",
            "b/2026-02-08_12-00-00/radio/models",
            "c/2026-02-08_09-00-00/radio/models",
        ] {
            let models = root.path().join(folder);
            fs::create_dir_all(&models).unwrap();
            if !folder.starts_with('b') {
                fs::write(models.join("bench.bin"), example).unwrap();
            }
        }
        let history = BackupHistory::scan(root.path()).unwrap();
        let timeline = history.trace("bench.bin", &BTreeMap::new(), false).unwrap();
        let snapshots: Vec<_> = timeline
            .snapshots
            .iter()
            .map(|snapshot| (snapshot.date.as_str(), snapshot.status))
            .collect();
        assert_eq!(
            snapshots,
            [
                ("2026-02-08 09:00:00", MatchStatus::Matched),
                ("2026-02-08 12:00:00", MatchStatus::Missing),
                ("2026-02-08 18:00:00", MatchStatus::Matched),
            ]
        );
        assert!(timeline.changes.is_empty());
    }

    #[test]
    fn scans_loose_models_only_under_radio_models() {
        let root = tempfile::tempdir().unwrap();
        let backup = root.path().join("2026-02-08");
        let example = include_bytes!("../../../fixtures/throttle-before.bin");
        for (relative, bytes) in [
            ("radio.bin", b"not a model".as_slice()),
            ("flash/radio.bin", b"not a model"),
            ("radio/radio.bin", b"not a model"),
            ("firmware/update.bin", b"not a model"),
            ("scripts/tool.bin", b"not a model"),
            ("flat-model.bin", example),
            ("other/models/ignored.bin", example),
            ("radio/models/Gliders/2026-05-01/airframe.BIN", example),
        ] {
            let path = backup.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let invalid = backup.join("radio/models/invalid.bin");
        fs::write(&invalid, b"not a model").unwrap();
        let history = BackupHistory::scan(root.path()).unwrap();
        assert_eq!(history.snapshots.len(), 1);
        let snapshot = &history.snapshots[0];
        assert_eq!(snapshot.date, "2026-02-08");
        assert_eq!(snapshot.models.len(), 1);
        assert_eq!(snapshot.models[0].path.file_name().unwrap(), "airframe.BIN");
        assert_eq!(history.warnings.len(), 1);
        assert!(history.warnings[0].contains("invalid.bin"));
    }
}
