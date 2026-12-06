use ethos_model::{Dependencies, DependencyLink, Error, ReferenceStatus, Result};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const COVERAGE: [&str; 2] = [
    "Only decoded model references are checked. Other uses may exist.",
    "Radio controls, trainer inputs, system events and external files are outside this graph.",
];

struct Selection<'a> {
    nodes: BTreeSet<&'a str>,
    edges: Vec<&'a DependencyLink>,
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

pub(super) fn export(graph: &Dependencies, target: Option<&str>, structured: bool) -> Result<()> {
    let Selection { nodes, edges } = select(graph, target)?;
    let labels: BTreeMap<_, _> = nodes
        .into_iter()
        .map(|path| (path, graph.label(path)))
        .collect();
    let coverage = COVERAGE
        .into_iter()
        .chain(graph.notes.iter().map(String::as_str));
    if structured {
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
        println!(
            "{}",
            json!({"target": target, "nodes": nodes, "edges": edges, "coverage": coverage.collect::<Vec<_>>()})
        );
    } else {
        if let Some(target) = target {
            println!("Dependency graph for {}", labels[target]);
        } else {
            println!("Full dependency graph");
        }
        println!("Objects ({})", labels.len());
        for label in labels.values() {
            println!("  {label}");
        }
        println!("References (referring object -> referenced object)");
        if edges.is_empty() {
            println!("  No known references.");
        }
        for edge in edges {
            println!(
                "  {} -> {} via {} [{}]",
                labels[edge.owner.as_str()],
                labels[edge.target.as_str()],
                edge.field,
                status_text(edge.status),
            );
        }
        println!("Coverage");
        for note in coverage {
            println!("  {note}");
        }
    }
    Ok(())
}
