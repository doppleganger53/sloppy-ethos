use clap::{Args, Parser, Subcommand};
use ethos_model::timeline::{BackupHistory, MatchStatus};
use ethos_model::{compare, Difference, Edit, Error, HealthReport, Model, Result};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "ethos-model",
    version,
    about = "Inspect, compare and repair ETHOS model files offline"
)]
struct Options {
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Inspect {
        file: PathBuf,
    },
    /// Check for duplicate S.Port keys and missing references.
    ///
    /// Exit 0 for no known defects, 1 for a failed read or incomplete scan,
    /// 2 for invalid arguments, or 3 for detected defects. An incomplete scan
    /// takes precedence over defects and retains results for readable models.
    Health {
        /// One model file or a folder containing dated backups and ZIP archives.
        #[arg(value_name = "FILE_OR_BACKUPS_ROOT")]
        path: PathBuf,
    },
    /// Inspect all original bytes behind one decoded field or opaque region.
    Bytes {
        file: PathBuf,
        field: String,
    },
    Diff {
        before: PathBuf,
        after: PathBuf,
    },
    /// Compare a model across dated backup folders and ZIP archives.
    Timeline {
        /// Folder containing dated backup folders or ZIP archives.
        backups_root: PathBuf,
        /// Internal model name, filename, path, or archive.zip::models/file.bin.
        #[arg(long, value_name = "NAME_OR_FILE")]
        model: String,
        /// Include stored model runtime changes.
        #[arg(long)]
        include_runtime: bool,
        /// Confirm a match using the displayed zero-based snapshot and model indices.
        #[arg(long, value_name = "SNAPSHOT_INDEX=MODEL_INDEX", value_parser = parse_selection)]
        select: Vec<(usize, usize)>,
    },
    Preview {
        file: PathBuf,
        #[command(flatten)]
        edits: Changes,
    },
    Repair {
        file: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[command(flatten)]
        edits: Changes,
    },
    Validate {
        file: PathBuf,
        #[arg(long)]
        runtime: PathBuf,
        #[arg(long)]
        adapter: Option<PathBuf>,
    },
}
#[derive(Args)]
struct Changes {
    /// Decimal slot:hex Physical ID:hex Application ID. A dash preserves that ID.
    #[arg(long="set",value_name="SLOT:PHYS:APP",value_parser=parse_edit,required=true)]
    sensors: Vec<Edit>,
}
fn parse_edit(s: &str) -> std::result::Result<Edit, String> {
    let parts: Vec<_> = s.split(':').collect();
    let [slot, physical, app] = parts.as_slice() else {
        return Err("expected SLOT:PHYS:APP, e.g. 0:03:6802".into());
    };
    let slot = slot
        .parse::<usize>()
        .map_err(|_| "slot must be a zero-based decimal number")?;
    fn id(s: &str, width: usize) -> std::result::Result<Option<u16>, String> {
        if s == "-" {
            return Ok(None);
        }
        let s = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        if s.is_empty() || s.len() > width || !s.bytes().all(|v| v.is_ascii_hexdigit()) {
            return Err(format!("expected up to {width} hexadecimal digits or -"));
        }
        u16::from_str_radix(s, 16)
            .map(Some)
            .map_err(|e| e.to_string())
    }
    Ok(Edit {
        slot,
        physical_id: id(physical, 2)?.map(|v| v as u8),
        application_id: id(app, 4)?,
    })
}

fn parse_selection(s: &str) -> std::result::Result<(usize, usize), String> {
    let message = "expected zero-based indices as SNAPSHOT_INDEX=MODEL_INDEX, e.g. 2=0";
    let (snapshot, model) = s.split_once('=').ok_or(message)?;
    Ok((
        snapshot.parse().map_err(|_| message)?,
        model.parse().map_err(|_| message)?,
    ))
}

fn run(opts: Options) -> Result<ExitCode> {
    let structured = opts.json;
    match opts.command {
        Command::Inspect { file } => {
            let m = Model::open(&file)?;
            if structured {
                println!(
                    "{}",
                    json!({"fields":m.fields(),"sensors":m.sensors(),"warnings":m.warnings()})
                );
            } else {
                for f in m.fields() {
                    let tag = if f.is_opaque() {
                        "  [opaque]"
                    } else if f.is_unresolved_enum() {
                        "  [unresolved enum]"
                    } else if f.editable {
                        "  editable"
                    } else {
                        ""
                    };
                    println!(
                        "{}  {} = {}  [0x{:X}..0x{:X}){tag}",
                        f.section, f.path, f.value, f.range.start, f.range.end,
                    );
                }
                for warning in m.warnings() {
                    println!("Unverified: {warning}");
                }
            }
        }
        Command::Health { path } => return health(path, structured),
        Command::Bytes { file, field } => {
            let m = Model::open(&file)?;
            let f = m
                .fields()
                .into_iter()
                .find(|f| f.path == field)
                .ok_or_else(|| Error::Invalid(format!("{field}: unknown field path")))?;
            let data = m
                .raw(f.range.clone())
                .expect("parsed field is in original bytes");
            if structured {
                println!("{}", json!({"path":f.path,"range":f.range,"bytes":data}));
            } else {
                for (n, line) in data.chunks(16).enumerate() {
                    println!(
                        "{:08X}  {}",
                        f.range.start + 16 * n,
                        line.iter()
                            .map(|v| format!("{v:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                }
            }
        }
        Command::Diff { before, after } => {
            let l = Model::open(&before)?;
            let r = Model::open(&after)?;
            let ds = compare(&l, &r);
            if structured {
                println!(
                    "{}",
                    json!({"differences":ds,"before_warnings":l.warnings(),"after_warnings":r.warnings()})
                );
            } else {
                for warning in l.warnings().iter().chain(r.warnings()) {
                    println!("Unverified: {warning}");
                }
                if ds.is_empty() {
                    println!("No stored differences.");
                }
                for d in ds {
                    print_difference("", &d);
                }
            }
        }
        Command::Timeline {
            backups_root,
            model,
            include_runtime,
            select,
        } => timeline(backups_root, &model, include_runtime, select, structured)?,
        Command::Preview { file, edits } => change(file, None, edits, structured)?,
        Command::Repair {
            file,
            output,
            edits,
        } => change(file, Some(output), edits, structured)?,
        Command::Validate {
            file,
            runtime,
            adapter,
        } => {
            let report = ethos_model_validation::validate_in_ethos(
                &file,
                &runtime,
                &adapter.unwrap_or_else(ethos_model_validation::default_adapter),
            )?;
            if structured {
                println!("{}", json!(report));
            } else {
                print!("{report}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_difference(indent: &str, d: &Difference) {
    println!(
        "{indent}{}  {}  {}  {} -> {}",
        d.section,
        d.kind,
        d.path,
        d.before.as_deref().unwrap_or("--"),
        d.after.as_deref().unwrap_or("--")
    );
}

fn print_health(report: &HealthReport) {
    println!("Defects in decoded settings: {}", report.defects.len());
    for defect in &report.defects {
        println!("  Defect: {}", defect.description());
    }
    for note in &report.coverage {
        println!("  Coverage: {note}");
    }
    for object in &report.unused {
        println!("  Info: no known references to {object}");
    }
}

fn health_status(defect_count: usize) -> ExitCode {
    if defect_count == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn health(path: PathBuf, structured: bool) -> Result<ExitCode> {
    if !path.is_dir() {
        let report = Model::open(&path)?.health();
        if structured {
            println!("{}", json!(report));
        } else {
            print_health(&report);
        }
        return Ok(health_status(report.defects.len()));
    }

    let root = std::path::absolute(path)?;
    let history = BackupHistory::scan_for_health(&root)?;
    let mut warnings = history.warnings;
    let mut models = Vec::new();
    let mut checked = 0;
    let mut defect_count = 0;
    for snapshot in history.snapshots {
        for source in snapshot.models {
            let model = match source.open() {
                Ok(model) => model,
                Err(error) => {
                    warnings.push(error.to_string());
                    continue;
                }
            };
            let report = model.health();
            checked += 1;
            defect_count += report.defects.len();
            if structured {
                let source = serde_json::to_value(source)
                    .map_err(|e| Error::Invalid(format!("could not serialize backup path: {e}")))?;
                models.push(json!({"date":snapshot.date,"model":source,"report":report}));
            } else {
                println!(
                    "{}  {}  ({})",
                    snapshot.date,
                    source.name,
                    source.label_under(&root)
                );
                print_health(&report);
            }
        }
    }
    if structured {
        println!("{}", json!({"models":models,"warnings":warnings}));
    } else {
        println!("Models checked: {checked}. Total defects: {defect_count}.");
        for warning in &warnings {
            eprintln!("Incomplete scan: {warning}");
        }
    }
    Ok(if warnings.is_empty() {
        health_status(defect_count)
    } else {
        ExitCode::FAILURE
    })
}

fn timeline(
    root: PathBuf,
    model: &str,
    include_runtime: bool,
    select: Vec<(usize, usize)>,
    structured: bool,
) -> Result<()> {
    let mut selections = BTreeMap::new();
    for (snapshot, model) in select {
        if selections.insert(snapshot, model).is_some() {
            return Err(Error::Invalid(format!(
                "supply only one --select per snapshot (repeated index {snapshot})"
            )));
        }
    }
    let root = std::path::absolute(root)?;
    let history = BackupHistory::scan(&root)?;
    let timeline = history.trace(model, &selections, include_runtime)?;
    if structured {
        let output = serde_json::to_string(&timeline)
            .map_err(|e| Error::Invalid(format!("could not serialize timeline: {e}")))?;
        println!("{output}");
        return Ok(());
    }
    for warning in &timeline.warnings {
        eprintln!("Warning: {warning}");
    }
    for snapshot in &timeline.snapshots {
        let date = &snapshot.date;
        let source = snapshot
            .directory
            .strip_prefix(&root)
            .unwrap_or(&snapshot.directory);
        match snapshot.status {
            MatchStatus::Matched => {
                if let Some(model) = &snapshot.model {
                    println!("{date}  {}  ({})", model.name, model.label_under(&root));
                }
            }
            MatchStatus::Ambiguous => {
                println!("{date}  Ambiguous match ({})", source.display());
                for candidate in &snapshot.candidates {
                    println!(
                        "  --select {}={}  {}  ({}) [{}]",
                        snapshot.snapshot_index,
                        candidate.model_index,
                        candidate.model.name,
                        candidate.model.label_under(&root),
                        candidate.evidence.join(", ")
                    );
                }
            }
            MatchStatus::Missing => {
                println!("{date}  No matching model ({})", source.display());
            }
        }
    }
    if timeline.changes.is_empty() {
        println!("No adjacent matched backups to compare.");
    }
    for change in &timeline.changes {
        println!();
        println!("{} -> {}", change.earlier_date, change.later_date);
        if change.earlier_date == change.later_date {
            println!(
                "  {} -> {}",
                change.earlier.label_under(&root),
                change.later.label_under(&root)
            );
        }
        if change.differences.is_empty() {
            println!("  No visible setting changes.");
        }
        for difference in &change.differences {
            print_difference("  ", difference);
        }
        if change.hidden_runtime > 0 {
            println!(
                "  {} runtime differences hidden. Use --include-runtime to show them.",
                change.hidden_runtime
            );
        }
    }
    Ok(())
}

fn change(file: PathBuf, output: Option<PathBuf>, edits: Changes, structured: bool) -> Result<()> {
    if edits.sensors.is_empty() {
        return Err(Error::Invalid("supply at least one --set".into()));
    }
    let m = Model::open(&file)?;
    let changes = m.preview(&edits.sensors)?;
    if let Some(p) = &output {
        m.save_copy(p, &edits.sensors)?;
    }
    if structured {
        println!("{}", json!({"output":output,"changes":changes}));
    } else {
        for e in &changes {
            println!("{}  {} -> {}", e.path, e.before, e.after);
        }
        if changes.is_empty() {
            println!("No changes.");
        }
        if let Some(p) = &output {
            println!("Verified copy: {}", p.display());
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    let opts = Options::parse();
    let json = opts.json;
    match run(opts) {
        Ok(code) => code,
        Err(e) => {
            if json {
                eprintln!("{}", json!({"error":e.to_string()}));
            } else {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}
