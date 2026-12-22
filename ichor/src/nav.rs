//! Deterministic navigation tree ordering, filtering, and deadline classification.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{DeadlineStatus, Graph, NavFilter};

/// Days before a deadline to flag as `"near"`.
pub const NEAR_DEADLINE_DAYS: f64 = 14.0;
const MS_PER_DAY: f64 = 86_400_000.0;

/// One row in the navigation panel tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavEntry {
    pub id: i64,
    pub depth: usize,
    pub deadline_status: DeadlineStatus,
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant's civil-to-days conversion (days since Unix epoch 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = if month > 2 { month - 3 } else { month + 9 } as u64;
    let doy = (153 * m + 2) / 5 + (day as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Howard Hinnant's days-since-Unix-epoch to `(year, month, day)` conversion.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

/// Format an ISO-8601 date or timestamp for display using a caller-supplied UTC offset.
///
/// Date-only strings (`YYYY-MM-DD`) preserve their calendar date without shifting by
/// `offset_minutes` and omit `00:00`. The year is appended only when it differs from
/// `reference_year`. Unparseable inputs are returned verbatim.
pub fn format_deadline(iso: &str, offset_minutes: i32, reference_year: Option<i64>) -> String {
    let trimmed = iso.trim();
    let Some(epoch_ms) = parse_iso_epoch_ms(trimmed) else {
        return iso.to_string();
    };
    let is_date_only = trimmed.len() == 10;

    if is_date_only {
        let (year, month, day) = civil_from_days(epoch_ms.div_euclid(86_400_000));
        let mon = MONTHS_SHORT[(month - 1) as usize];
        return if reference_year.is_some_and(|ry| ry != year) {
            format!("Due: {mon} {day}, {year}")
        } else {
            format!("Due: {mon} {day}")
        };
    }

    let Some(local_ms) = epoch_ms.checked_add(i64::from(offset_minutes) * 60_000) else {
        return iso.to_string();
    };
    let local_secs = local_ms.div_euclid(1_000);
    let days = local_secs.div_euclid(86_400);
    let rem_secs = local_secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem_secs / 3_600;
    let minute = (rem_secs % 3_600) / 60;
    let mon = MONTHS_SHORT[(month - 1) as usize];

    if reference_year.is_some_and(|ry| ry != year) {
        format!("Due: {mon} {day}, {year} {hour:02}:{minute:02}")
    } else {
        format!("Due: {mon} {day} {hour:02}:{minute:02}")
    }
}

fn parse_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Parse an ISO-8601 date or timestamp into UTC epoch milliseconds without external crates.
///
/// Supports `YYYY-MM-DD`, `YYYY-MM-DDTHH:mm`, `YYYY-MM-DDTHH:mm:ss(.sss)?`, and optional
/// `Z` or `±HH:MM` offsets. Naive timestamps are interpreted as UTC.
pub fn parse_iso_epoch_ms(input: &str) -> Option<i64> {
    let s = input.trim();
    if s.len() < 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = parse_digits(&s[0..4])? as i64;
    let month = parse_digits(&s[5..7])?;
    let day = parse_digits(&s[8..10])?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }

    let mut hour: u32 = 0;
    let mut minute: u32 = 0;
    let mut second: u32 = 0;
    let mut millis: i64 = 0;
    let mut offset_minutes: i64 = 0;

    if s.len() > 10 {
        let sep = bytes[10];
        if sep != b'T' && sep != b't' && sep != b' ' {
            return None;
        }
        let rest = &s[11..];
        if rest.len() < 5 || rest.as_bytes()[2] != b':' {
            return None;
        }
        hour = parse_digits(&rest[0..2])?;
        minute = parse_digits(&rest[3..5])?;
        let mut idx = 5;

        if idx < rest.len() && rest.as_bytes()[idx] == b':' {
            if rest.len() < idx + 3 {
                return None;
            }
            second = parse_digits(&rest[idx + 1..idx + 3])?;
            idx += 3;

            if idx < rest.len() && rest.as_bytes()[idx] == b'.' {
                idx += 1;
                let frac_start = idx;
                while idx < rest.len() && rest.as_bytes()[idx].is_ascii_digit() {
                    idx += 1;
                }
                if idx == frac_start {
                    return None;
                }
                let frac = &rest[frac_start..idx];
                let mut padded = [b'0'; 3];
                for (i, b) in frac.bytes().take(3).enumerate() {
                    padded[i] = b;
                }
                millis = std::str::from_utf8(&padded).ok()?.parse().ok()?;
            }
        }

        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }

        let tz = &rest[idx..];
        if !tz.is_empty() && tz != "Z" && tz != "z" {
            let sign = match tz.as_bytes()[0] {
                b'+' => 1_i64,
                b'-' => -1_i64,
                _ => return None,
            };
            if tz.len() != 6 || tz.as_bytes()[3] != b':' {
                return None;
            }
            let oh = parse_digits(&tz[1..3])? as i64;
            let om = parse_digits(&tz[4..6])? as i64;
            if oh > 23 || om > 59 {
                return None;
            }
            offset_minutes = sign * (oh * 60 + om);
        }
    }

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + (hour as i64) * 3_600 + (minute as i64) * 60 + (second as i64);
    let utc_secs = secs - offset_minutes * 60;
    Some(utc_secs * 1_000 + millis)
}

/// Classify a deadline relative to `now_epoch_ms` (returns `Ok` if unset, invalid, or no clock).
pub fn deadline_status(deadline_iso: Option<&str>, now_epoch_ms: Option<i64>) -> DeadlineStatus {
    let (Some(iso), Some(now_ms)) = (deadline_iso, now_epoch_ms) else {
        return DeadlineStatus::Ok;
    };
    let Some(deadline_ms) = parse_iso_epoch_ms(iso) else {
        return DeadlineStatus::Ok;
    };
    let diff_days = ((deadline_ms - now_ms) as f64) / MS_PER_DAY;
    if diff_days < 0.0 {
        DeadlineStatus::Overdue
    } else if diff_days <= NEAR_DEADLINE_DAYS {
        DeadlineStatus::Near
    } else {
        DeadlineStatus::Ok
    }
}

/// Build the deterministic DFS navigation tree order, filtered by `filter`.
pub fn build_nav_tree(
    graph: &Graph,
    filter: &NavFilter,
    now_epoch_ms: Option<i64>,
) -> Vec<NavEntry> {
    let mut raw: Vec<(i64, usize)> = Vec::new();
    let mut visited: BTreeSet<i64> = BTreeSet::new();

    fn visit(
        graph: &Graph,
        node_id: i64,
        depth: usize,
        visited: &mut BTreeSet<i64>,
        out: &mut Vec<(i64, usize)>,
    ) {
        if !visited.insert(node_id) {
            return;
        }
        if !graph.nodes.iter().any(|n| n.id == node_id) {
            return;
        }
        out.push((node_id, depth));
        if let Some(children) = graph.adjacency.get(&node_id) {
            for &child_id in children {
                visit(graph, child_id, depth + 1, visited, out);
            }
        }
    }

    for &root_id in &graph.root_ids {
        visit(graph, root_id, 0, &mut visited, &mut raw);
    }
    for node in &graph.nodes {
        if visited.insert(node.id) {
            raw.push((node.id, 0));
        }
    }

    let lower_search = filter.search.to_lowercase();
    raw.into_iter()
        .filter_map(|(id, depth)| {
            let node = graph.get_node(id)?;
            if !lower_search.is_empty() && !node.name.to_lowercase().contains(&lower_search) {
                return None;
            }
            if filter.important && node.important != Some(true) {
                return None;
            }
            let status = deadline_status(node.deadline.as_deref(), now_epoch_ms);
            if filter.deadline && status == DeadlineStatus::Ok {
                return None;
            }
            if filter.done && node.done == Some(true) {
                return None;
            }
            Some(NavEntry {
                id,
                depth,
                deadline_status: status,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GraphNode;

    #[test]
    fn parses_iso_dates_and_offsets() {
        assert_eq!(parse_iso_epoch_ms("1970-01-01"), Some(0));
        assert_eq!(parse_iso_epoch_ms("1970-01-01T00:00:01.250Z"), Some(1_250));
        assert_eq!(parse_iso_epoch_ms("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(parse_iso_epoch_ms("2024-02-29"), Some(1_709_164_800_000));
        assert_eq!(parse_iso_epoch_ms("2026-02-29"), None);
        assert_eq!(parse_iso_epoch_ms("not-a-date"), None);
    }

    #[test]
    fn classifies_deadline_buckets() {
        let now = parse_iso_epoch_ms("2026-05-10T00:00:00Z").unwrap();
        assert_eq!(
            deadline_status(Some("2026-05-09T23:59:59Z"), Some(now)),
            DeadlineStatus::Overdue
        );
        assert_eq!(
            deadline_status(Some("2026-05-24T00:00:00Z"), Some(now)),
            DeadlineStatus::Near
        );
        assert_eq!(
            deadline_status(Some("2026-05-25T00:00:00Z"), Some(now)),
            DeadlineStatus::Ok
        );
        assert_eq!(
            deadline_status(Some("2026-05-01"), None),
            DeadlineStatus::Ok
        );
    }

    #[test]
    fn builds_and_filters_nav_tree() {
        let now = parse_iso_epoch_ms("2026-05-10T00:00:00Z").unwrap();
        let graph = Graph::try_from_nodes(vec![
            GraphNode {
                id: 1,
                name: "Root".into(),
                important: Some(true),
                subtask_ids: Some(vec![2, 3]),
                ..Default::default()
            },
            GraphNode {
                id: 2,
                name: "Urgent Child".into(),
                deadline: Some("2026-05-12T00:00:00Z".into()),
                ..Default::default()
            },
            GraphNode {
                id: 3,
                name: "Done Child".into(),
                done: Some(true),
                ..Default::default()
            },
        ])
        .unwrap();

        let all = build_nav_tree(&graph, &NavFilter::default(), Some(now));
        assert_eq!(
            all.iter().map(|e| (e.id, e.depth)).collect::<Vec<_>>(),
            vec![(1, 0), (2, 1), (3, 1)]
        );
        assert_eq!(all[1].deadline_status, DeadlineStatus::Near);

        let filtered = build_nav_tree(
            &graph,
            &NavFilter {
                search: "child".into(),
                done: true,
                ..Default::default()
            },
            Some(now),
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, 2);
    }

    #[test]
    fn civil_from_days_inverts_days_from_civil() {
        for (y, m, d) in [
            (1969, 12, 31),
            (1970, 1, 1),
            (2000, 2, 29),
            (2024, 2, 29),
            (2026, 5, 30),
            (2026, 12, 31),
        ] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
    }

    #[test]
    fn formats_deadlines_with_offset_and_smart_year() {
        // Same year omits year.
        assert_eq!(
            format_deadline("2026-05-30T23:59:00Z", -420, Some(2026)),
            "Due: May 30 16:59"
        );
        // Crossing midnight backwards into previous day.
        assert_eq!(
            format_deadline("2026-05-30T02:30:00Z", -420, Some(2026)),
            "Due: May 29 19:30"
        );
        // Different year includes year.
        assert_eq!(
            format_deadline("2027-01-01T01:00:00Z", 330, Some(2026)),
            "Due: Jan 1, 2027 06:30"
        );
        // Date-only preserves calendar date regardless of offset and omits 00:00.
        assert_eq!(
            format_deadline("2026-05-30", -480, Some(2026)),
            "Due: May 30"
        );
        assert_eq!(
            format_deadline("2027-05-30", -480, Some(2026)),
            "Due: May 30, 2027"
        );
        // Unparseable string returned verbatim.
        assert_eq!(format_deadline("not-a-date", 0, Some(2026)), "not-a-date");
    }
}
