use clap::{Args, Parser, Subcommand};
use ethos_model::fleet::{
    parse_application_id, parse_physical_id, parse_routing, FleetIndex, SportFilter,
};
use ethos_model::timeline::{BackupHistory, MatchStatus};
use ethos_model::{compare, Difference, Edit, Error, GraphFormat, HealthReport, Model, Result};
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
    /// Export decoded model dependencies in text or JSON.
    Graph {
        /// One model file.
        file: PathBuf,
        /// Follow references to and from this object path, e.g. timers[0].
        #[arg(long, value_name = "OBJECT_PATH")]
        target: Option<String>,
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
    /// Find models in a folder that use a given S.Port sensor identity.
    FleetFind {
        /// Models folder, radio backup folder, or folder containing backup ZIP archives.
        models_dir: PathBuf,
        /// Hexadecimal S.Port Physical ID (00..1B).
        #[arg(long, value_name = "HEX", value_parser = parse_physical_arg)]
        physical_id: Option<u8>,
        /// Hexadecimal S.Port Application ID (0000..FFFF).
        #[arg(long, value_name = "HEX", value_parser = parse_application_arg)]
        application_id: Option<u16>,
        /// Optional telemetry module index.
        #[arg(long)]
        module: Option<u8>,
        /// Optional telemetry RF band index.
        #[arg(long)]
        band: Option<u8>,
        /// Optional hexadecimal RF routing byte.
        #[arg(long, value_name = "HEX", value_parser = parse_routing_arg)]
        routing: Option<u8>,
        /// Optional telemetry Sub-ID.
        #[arg(long)]
        sub_id: Option<u8>,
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

fn parse_physical_arg(s: &str) -> std::result::Result<u8, String> {
    parse_physical_id(s).map_err(|error| error.to_string())
}

fn parse_application_arg(s: &str) -> std::result::Result<u16, String> {
    parse_application_id(s).map_err(|error| error.to_string())
}

fn parse_routing_arg(s: &str) -> std::result::Result<u8, String> {
    parse_routing(s).map_err(|error| error.to_string())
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
        Command::Graph { file, target } => {
            Model::open(&file)?.dependencies().write_graph(
                target.as_deref(),
                if structured {
                    GraphFormat::Json
                } else {
                    GraphFormat::Text
                },
                std::io::stdout().lock(),
            )?;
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
        Command::FleetFind {
            models_dir,
            physical_id,
            application_id,
            module,
            band,
            routing,
            sub_id,
        } => fleet_find(
            models_dir,
            SportFilter {
                physical_id,
                application_id,
                module,
                band,
                routing,
                sub_id,
            },
            structured,
        )?,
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

fn fleet_find(models_dir: PathBuf, filter: SportFilter, structured: bool) -> Result<()> {
    filter.validate()?;
    let index = FleetIndex::scan(&models_dir)?;
    let report = index.find(&filter)?;
    if structured {
        let output = serde_json::to_string(&report)
            .map_err(|e| Error::Invalid(format!("could not serialize fleet search: {e}")))?;
        println!("{output}");
        return Ok(());
    }

    let root = &report.root;
    let total_models = report.matched.len() + report.unaffected.len();
    println!("Query: {}", report.filter.describe());
    println!(
        "Scanned: {total_models} models ({} matched, {} slots; {} unaffected; {} unreadable or unsupported)",
        report.matched.len(),
        report.matched_slot_count(),
        report.unaffected.len(),
        report.unreadable.len()
    );
    println!();
    println!("Matched models ({}):", report.matched.len());
    if report.matched.is_empty() {
        println!("  None.");
    }
    for entry in &report.matched {
        let model = &entry.model;
        let mode = if model.editable { "" } else { " [read only]" };
        println!(
            "  {}  ({})  [{}]{mode}",
            display_model_name(&model.name),
            model.label_under(root),
            model.board
        );
        for warning in &model.warnings {
            println!("    Warning: {warning}");
        }
        for sensor in &entry.matches {
            let unit = sensor
                .unit
                .as_deref()
                .map(|unit| format!(" [{unit}]"))
                .unwrap_or_default();
            let access = match (sensor.editable_physical_id, sensor.editable_application_id) {
                (true, true) => "editable: phys, app",
                (true, false) => "editable: phys only",
                (false, true) => "editable: app only",
                (false, false) => "read only",
            };
            println!(
                "    slot {}  {}  phys {:02X}  app {:04X}  {}{unit}  ({access})",
                sensor.slot,
                sensor.name,
                sensor.physical_id,
                sensor.application_id,
                sensor.route_summary(),
            );
        }
    }

    println!();
    println!("Unaffected models ({}):", report.unaffected.len());
    if report.unaffected.is_empty() {
        println!("  None.");
    }
    for model in &report.unaffected {
        let mode = if model.editable { "" } else { " [read only]" };
        println!(
            "  {}  ({})  [{}]{mode}  ({} S.Port sensors)",
            display_model_name(&model.name),
            model.label_under(root),
            model.board,
            model.sport_sensor_count
        );
    }

    println!();
    println!(
        "Unreadable or unsupported files ({}):",
        report.unreadable.len()
    );
    if report.unreadable.is_empty() {
        println!("  None.");
    }
    for entry in &report.unreadable {
        println!(
            "  [{}] {}  {}",
            entry.kind,
            entry.label_under(root),
            entry.reason
        );
    }
    Ok(())
}

fn display_model_name(name: &str) -> &str {
    if name.trim().is_empty() {
        "(unnamed)"
    } else {
        name
    }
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
