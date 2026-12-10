//! Shared read-only model and backup-archive discovery helpers.
use crate::{Error, Model, Result};
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};
use zip::{read::ZipFile, ZipArchive};

pub(crate) const MAX_MODEL_BYTES: u64 = 16 * 1024 * 1024;

pub(crate) fn source_label(path: &Path, member: Option<&str>) -> String {
    match member {
        Some(member) => format!("{}::{member}", path.display()),
        None => path.display().to_string(),
    }
}

pub(crate) fn relative_source_label(root: &Path, path: &Path, member: Option<&str>) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    source_label(path, member)
}

pub(crate) fn extension_is_bin(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bin"))
}

pub(crate) fn extension_is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}

pub(crate) fn is_zip_model_name(name: &str) -> bool {
    let mut parts = name.split(['/', '\\']);
    parts
        .by_ref()
        .any(|part| part.eq_ignore_ascii_case("models"))
        && parts
            .next_back()
            .is_some_and(|part| extension_is_bin(Path::new(part)))
}

pub(crate) fn is_radio_models_dir(directory: &Path) -> bool {
    directory
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("models"))
        && directory
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name.eq_ignore_ascii_case("radio"))
}

pub(crate) fn open_zip(path: &Path) -> Result<ZipArchive<BufReader<File>>> {
    let source = path.display();
    let file = File::open(path).map_err(|error| Error::Io(format!("{source}: {error}")))?;
    ZipArchive::new(BufReader::new(file))
        .map_err(|error| Error::Invalid(format!("{source}: {error}")))
}

pub(crate) fn read_zip_model<R: Read>(entry: ZipFile<'_, R>) -> Result<Model> {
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

/// Read a selected model member without extracting it to disk.
pub fn open_zip_model(path: &Path, member: &str) -> Result<Model> {
    let source = source_label(path, Some(member));
    let mut zip = open_zip(path)?;
    let entry = zip
        .by_name(member)
        .map_err(|error| Error::Invalid(format!("{source}: {error}")))?;
    read_zip_model(entry).map_err(|error| Error::Invalid(format!("{source}: {error}")))
}

/// List candidate model members in a ZIP selected directly by the user.
///
/// Unlike dated backup discovery, this also accepts standalone model bundles
/// with no models directory. Only the selected member needs to be decoded.
pub fn zip_model_members(path: &Path) -> Result<Vec<String>> {
    let mut zip = open_zip(path)?;
    let mut members = Vec::new();
    for index in 0..zip.len() {
        let Some(Ok(name)) = zip.name_for_index(index) else {
            continue;
        };
        if !extension_is_bin(Path::new(name.as_ref())) {
            continue;
        }
        let member = name.into_owned();
        if let Ok(entry) = zip.by_index_raw(index) {
            if entry.is_file() && entry.enclosed_name().is_some() {
                members.push(member);
            }
        }
    }
    members.sort_unstable();
    if members.is_empty() {
        return Err(Error::Invalid(format!(
            "{}: no model files (.bin) found in the ZIP archive",
            path.display()
        )));
    }
    Ok(members)
}

pub(crate) fn open_model_source(path: &Path, archive_member: Option<&str>) -> Result<Model> {
    match archive_member {
        Some(member) => open_zip_model(path, member),
        None => Model::open(path),
    }
}

pub(crate) enum ZipEntryOutcome {
    Model { member: String, model: Model },
    EntryError { member: String, error: Error },
    UnreadableName { index: usize },
}

pub(crate) struct ZipScan {
    pub has_model_entries: bool,
    pub entries: Vec<ZipEntryOutcome>,
}

pub(crate) fn scan_zip_models(path: &Path) -> Result<ZipScan> {
    let mut zip = open_zip(path)?;
    let mut has_model_entries = false;
    let mut entries = Vec::new();
    for index in 0..zip.len() {
        let Some(Ok(name)) = zip.name_for_index(index) else {
            entries.push(ZipEntryOutcome::UnreadableName { index });
            continue;
        };
        if !is_zip_model_name(&name) {
            continue;
        }
        has_model_entries = true;
        let member = name.into_owned();
        let outcome = zip
            .by_index(index)
            .map_err(|error| Error::Invalid(error.to_string()))
            .and_then(read_zip_model);
        match outcome {
            Ok(model) => entries.push(ZipEntryOutcome::Model { member, model }),
            Err(error) => entries.push(ZipEntryOutcome::EntryError { member, error }),
        }
    }
    Ok(ZipScan {
        has_model_entries,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{write::SimpleFileOptions, ZipWriter};

    #[test]
    fn explicitly_selected_zip_lists_nested_and_standalone_model_members() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("models.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let options = SimpleFileOptions::default();
        let model = include_bytes!("../../../fixtures/throttle-before.bin");
        for (member, bytes) in [
            ("top-level.BIN", model.as_slice()),
            ("radio/models/Nested/throttle.bin", model.as_slice()),
            ("radio/models/unsupported.bin", b"unsupported"),
            ("radio/models/README.txt", b"models"),
        ] {
            zip.start_file(member, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.add_directory("empty.bin/", options).unwrap();
        zip.finish().unwrap();
        let original_archive = std::fs::read(&path).unwrap();

        assert_eq!(
            zip_model_members(&path).unwrap(),
            [
                "radio/models/Nested/throttle.bin",
                "radio/models/unsupported.bin",
                "top-level.BIN"
            ]
        );
        assert_eq!(
            open_zip_model(&path, "top-level.BIN").unwrap().to_bytes(),
            model
        );
        let err = open_zip_model(&path, "radio/models/unsupported.bin").unwrap_err();
        assert!(err.to_string().contains("radio/models/unsupported.bin"));
        assert_eq!(std::fs::read(&path).unwrap(), original_archive);
    }
}
