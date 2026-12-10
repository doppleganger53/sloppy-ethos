use crate::{Dependencies, DependencyLink, Error, ReferenceStatus, Result};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::{io::Write, path::Path};
use tempfile::NamedTempFile;

const COVERAGE: [&str; 2] = [
    "Only decoded model references are checked. Other uses may exist.",
    "Radio controls, trainer inputs, system events and external files are outside this graph.",
];

struct Selection<'a> {
    nodes: BTreeSet<&'a str>,
    edges: Vec<&'a DependencyLink>,
}

#[derive(Clone, Copy)]
pub enum GraphFormat {
    Text,
    Json,
}

fn reachable<'a>(
    target: &'a str,
    neighbors: &'a BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<&'a str> {
    let mut visited = BTreeSet::from([target]);
    let mut pending = vec![target];
    while let Some(path) = pending.pop() {
        if let Some(paths) = neighbors.get(path) {
            for neighbor in paths {
                if visited.insert(neighbor.as_str()) {
                    pending.push(neighbor);
                }
            }
        }
    }
    visited
}

fn select<'a>(graph: &'a Dependencies, target: Option<&'a str>) -> Result<Selection<'a>> {
    let (mut nodes, edges) = if let Some(target) = target {
        if !graph.names.contains_key(target) && !graph.incoming.contains_key(target) {
            return Err(Error::Invalid(format!(
                "{target}: unknown dependency object path"
            )));
        }
        // Follow each direction independently. Reversing direction mid-walk
        // would pull in other uses of a dependency and unrelated branches.
        let downstream = reachable(target, &graph.outgoing);
        let upstream = reachable(target, &graph.incoming);
        let edges = graph
            .links
            .iter()
            .filter(|link| {
                downstream.contains(link.owner.as_str()) || upstream.contains(link.target.as_str())
            })
            .collect::<Vec<_>>();
        (BTreeSet::from([target]), edges)
    } else {
        (
            graph.names.keys().map(String::as_str).collect(),
            graph.links.iter().collect(),
        )
    };
    for edge in &edges {
        nodes.extend([edge.owner.as_str(), edge.target.as_str()]);
    }
    Ok(Selection { nodes, edges })
}

fn status_text(status: ReferenceStatus) -> &'static str {
    match status {
        ReferenceStatus::Resolved => "resolved",
        ReferenceStatus::Missing => "missing",
        ReferenceStatus::Unknown => "unresolved",
    }
}

impl Dependencies {
    /// Write the full graph or both chains of references for a known object.
    pub fn write_graph(
        &self,
        target: Option<&str>,
        format: GraphFormat,
        mut writer: impl Write,
    ) -> Result<()> {
        let Selection { nodes, edges } = select(self, target)?;
        let labels: BTreeMap<_, _> = nodes
            .into_iter()
            .map(|path| (path, self.label(path)))
            .collect();
        let coverage = COVERAGE
            .into_iter()
            .chain(self.notes.iter().map(String::as_str));
        if matches!(format, GraphFormat::Json) {
            let nodes: Vec<_> = labels
                .iter()
                .map(|(path, label)| json!({"path": path, "label": label}))
                .collect();
            let edges: Vec<_> = edges
                .iter()
                .map(|edge| {
                    json!({
                        "from": edge.owner, "to": edge.target, "field": edge.field,
                        "status": status_text(edge.status),
                    })
                })
                .collect();
            writeln!(
                writer,
                "{}",
                json!({"target": target, "nodes": nodes, "edges": edges, "coverage": coverage.collect::<Vec<_>>()})
            )?;
        } else {
            if let Some(target) = target {
                writeln!(writer, "Dependency graph for {}", labels[target])?;
            } else {
                writeln!(writer, "Full dependency graph")?;
            }
            writeln!(writer, "Objects ({})", labels.len())?;
            for label in labels.values() {
                writeln!(writer, "  {label}")?;
            }
            writeln!(writer, "References (referring object -> referenced object)")?;
            if edges.is_empty() {
                writeln!(writer, "  No known references.")?;
            }
            for edge in edges {
                writeln!(
                    writer,
                    "  {} -> {} via {} [{}]",
                    labels[edge.owner.as_str()],
                    labels[edge.target.as_str()],
                    edge.field,
                    status_text(edge.status),
                )?;
            }
            writeln!(writer, "Coverage")?;
            for note in coverage {
                writeln!(writer, "  {note}")?;
            }
        }
        Ok(())
    }

    /// Publish a complete graph at a new path.
    pub fn save_graph(&self, path: &Path, target: Option<&str>, format: GraphFormat) -> Result<()> {
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let save = || -> Result<()> {
            let mut temp = NamedTempFile::new_in(directory)?;
            self.write_graph(target, format, &mut temp)?;
            temp.persist_noclobber(path).map_err(|error| error.error)?;
            Ok(())
        };
        save().map_err(|error| Error::Io(format!("{}: {error}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn save_graph_publishes_complete_output_only_at_a_new_path() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("dependencies.json");
        let graph = Dependencies::default();

        assert!(graph
            .save_graph(&path, Some("unknown"), GraphFormat::Json)
            .is_err());
        assert!(!path.exists());
        graph.save_graph(&path, None, GraphFormat::Json).unwrap();
        let bytes = fs::read(&path).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(report["nodes"], json!([]));
        assert!(graph.save_graph(&path, None, GraphFormat::Text).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(root.path().read_dir().unwrap().count(), 1);
    }
}
