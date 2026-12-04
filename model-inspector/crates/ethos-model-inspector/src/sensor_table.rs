use crate::session::{Row, Target};
use std::cmp::Ordering;

/// Values for sorting a sensor independently of its displayed slot and status.
pub struct SensorOrder {
    name: String,
    ids: [Option<u16>; 2],
    route: Option<(u8, u8, u8, u8)>,
}

impl SensorOrder {
    pub fn new(name: &str, route: Option<(u8, u8, u8, u8)>, cells: &[String; 4]) -> Self {
        let hex = |s: &str| {
            let s = s.trim();
            u16::from_str_radix(
                s.strip_prefix("0x")
                    .or_else(|| s.strip_prefix("0X"))
                    .unwrap_or(s),
                16,
            )
            .ok()
        };
        Self {
            name: name.to_lowercase(),
            ids: [hex(&cells[1]), hex(&cells[2])],
            route,
        }
    }
}

#[derive(Default)]
pub struct SensorQuery {
    pub filters: [String; 4],
    /// Column and ascending direction. None uses the radio's slot order.
    pub sort: Option<(usize, bool)>,
}

impl SensorQuery {
    pub fn toggle_sort(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((old, true)) if old == column => Some((column, false)),
            Some((old, false)) if old == column => None,
            _ => Some((column, true)),
        };
    }

    pub fn clear_filters(&mut self) {
        self.filters.iter_mut().for_each(String::clear);
    }

    pub fn has_filters(&self) -> bool {
        self.filters.iter().any(|filter| !filter.trim().is_empty())
    }

    pub fn apply(&self, rows: &mut Vec<Row>) {
        let filters = self.filters.each_ref().map(|s| s.trim().to_lowercase());
        rows.retain(|row| {
            row.cells
                .iter()
                .zip(&filters)
                .enumerate()
                .all(|(column, (value, filter))| {
                    let filter = if matches!(column, 1 | 2) {
                        filter.strip_prefix("0x").unwrap_or(filter)
                    } else {
                        filter
                    };
                    filter.is_empty() || value.to_lowercase().contains(filter)
                })
        });
        rows.sort_by(|left, right| {
            let slot = |r: &Row| r.target.as_ref().map(Target::slot_order);
            let order = match (self.sort, &left.sensor_order, &right.sensor_order) {
                (Some((column, asc)), Some(a), Some(b)) => match column {
                    0 => direction(a.name.cmp(&b.name), asc),
                    1 | 2 => numeric_order(a.ids[column - 1], b.ids[column - 1], asc),
                    3 if a.route.is_none() && b.route.is_none() => {
                        direction(left.cells[3].cmp(&right.cells[3]), asc)
                    }
                    3 => numeric_order(a.route, b.route, asc),
                    _ => Ordering::Equal,
                },
                _ => Ordering::Equal,
            };
            order.then_with(|| slot(left).cmp(&slot(right)))
        });
    }
}

fn direction(order: Ordering, ascending: bool) -> Ordering {
    if ascending {
        order
    } else {
        order.reverse()
    }
}

// Sensors without a numeric value stay below the numeric rows in either direction.
fn numeric_order<T: Ord>(left: Option<T>, right: Option<T>, ascending: bool) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => direction(left.cmp(&right), ascending),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, View};
    use ethos_model::SensorDraft;
    use std::path::Path;

    fn session(fixture: &str) -> Session {
        let mut session = Session::default();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(fixture);
        session.open(&path, None).unwrap();
        session
    }

    fn ordered(session: &Session, query: &SensorQuery) -> Vec<Target> {
        let mut rows = session.rows(&View::ManageSensors, "");
        query.apply(&mut rows);
        rows.into_iter().map(|row| row.target.unwrap()).collect()
    }

    #[test]
    fn all_four_column_filters_match_their_own_cell() {
        let session = session("xact-matrix.bin");
        let mut query = SensorQuery::default();
        assert_eq!(ordered(&session, &query).len(), 96);
        query.filters = ["pRoBe", "0X03", "0x680f", "SuB 6"].map(str::to_owned);
        assert_eq!(ordered(&session, &query), [Target::Sensor(95)]);
        query.filters[1] = "680F".into();
        assert!(ordered(&session, &query).is_empty());
        query.clear_filters();
        assert!(!query.has_filters());
        assert_eq!(ordered(&session, &query).len(), 96);
    }

    #[test]
    fn sensor_name_ties_keep_slot_order_and_headers_sort_typed_ids_and_routes() {
        use Target::{Draft, Sensor};
        let mut session = session("layout-references.bin");
        for (sub, physical, application) in [("10", "a", "fff"), ("2", "10", "1000")] {
            session
                .create_draft(SensorDraft {
                    values: ["", "0", "0", "0", sub, physical, application].map(str::to_owned),
                })
                .unwrap();
        }
        let mut query = SensorQuery::default();
        query.toggle_sort(0);
        assert_eq!(
            ordered(&session, &query),
            [Draft(0), Draft(1), Sensor(0), Sensor(1)]
        );
        query.toggle_sort(0);
        assert_eq!(
            ordered(&session, &query),
            [Sensor(0), Sensor(1), Draft(0), Draft(1)]
        );
        query.toggle_sort(1);
        assert_eq!(
            ordered(&session, &query),
            [Sensor(0), Sensor(1), Draft(0), Draft(1)]
        );
        query.toggle_sort(1);
        assert_eq!(
            ordered(&session, &query),
            [Draft(1), Draft(0), Sensor(1), Sensor(0)]
        );
        query.toggle_sort(2);
        assert_eq!(
            ordered(&session, &query),
            [Draft(0), Draft(1), Sensor(1), Sensor(0)]
        );
        query.toggle_sort(3);
        assert_eq!(
            ordered(&session, &query),
            [Sensor(1), Draft(1), Draft(0), Sensor(0)]
        );
        query.toggle_sort(3);
        assert_eq!(
            ordered(&session, &query),
            [Sensor(0), Draft(0), Draft(1), Sensor(1)]
        );
        query.toggle_sort(3);
        assert_eq!(query.sort, None);
        assert_eq!(
            ordered(&session, &query),
            [Sensor(0), Sensor(1), Draft(0), Draft(1)]
        );
    }

    #[test]
    fn a_sensor_without_a_numeric_id_stays_below_sortable_ids_in_both_directions() {
        let session = session("mixed-telemetry-before.bin");
        let mut query = SensorQuery::default();
        for _ in 0..2 {
            query.toggle_sort(2);
            assert_eq!(
                ordered(&session, &query),
                [Target::Sensor(1), Target::Sensor(0)]
            );
        }
        query.filters[3] = "diy".into();
        assert_eq!(ordered(&session, &query), [Target::Sensor(0)]);
    }
}
