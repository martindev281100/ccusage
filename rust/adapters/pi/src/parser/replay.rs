use std::collections::{HashMap, HashSet};

use super::{PiEntryLink, PiReplayUsagePath, PiUsageRecord, PiUsageSignature};
use crate::cli::CostMode;

pub(super) fn matching_replay_prefix<'a>(
    child_usage: impl Iterator<Item = &'a PiUsageSignature>,
    child_inherited_usage: usize,
    parent_usage: impl Iterator<Item = &'a PiUsageSignature>,
    fork_timestamp: crate::TimestampMs,
) -> usize {
    child_usage
        .zip(parent_usage.take_while(|usage| usage.timestamp <= fork_timestamp))
        .enumerate()
        .take_while(|(index, (child, parent))| {
            // NOTE(2026-12-03, omp 19.4.1, #2629): omp `/tan` zeroes the billed cost of every entry it copies from the parent. A copy inside the marked inherited prefix matches its paid original on everything but cost.
            if *index < child_inherited_usage {
                child.matches_ignoring_billed_cost(parent)
            } else {
                child == parent
            }
        })
        .count()
}
enum PiLeafSelection {
    Cleared,
    Entry(String),
    Invalid,
}

fn entry_leaf_selection(link: &PiEntryLink) -> PiLeafSelection {
    match &link.active_leaf_id {
        None => link
            .id
            .clone()
            .map_or(PiLeafSelection::Invalid, PiLeafSelection::Entry),
        Some(serde_json::Value::Null) => PiLeafSelection::Cleared,
        Some(serde_json::Value::String(id)) => PiLeafSelection::Entry(id.clone()),
        Some(_) => PiLeafSelection::Invalid,
    }
}

fn self_selected_leaf_id(link: &PiEntryLink) -> Option<&str> {
    let id = link.id.as_deref()?;
    match &link.active_leaf_id {
        None => Some(id),
        Some(serde_json::Value::String(active_id)) if active_id == id => Some(id),
        _ => None,
    }
}

pub(super) fn replay_usage_path(
    links: Vec<PiEntryLink>,
    usage: &[PiUsageRecord],
) -> PiReplayUsagePath {
    // NOTE(2026-08-29, #1662): Version 1 Pi sessions predate entry links. Their physical order is the only available replay history.
    if links
        .iter()
        .all(|link| link.id.is_none() && link.parent_id.is_none())
    {
        return PiReplayUsagePath::Linear;
    }
    let leaf_selection = links
        .last()
        .map(entry_leaf_selection)
        .unwrap_or(PiLeafSelection::Invalid);
    let fallback_leaf_id = links
        .iter()
        .rev()
        .find_map(self_selected_leaf_id)
        .map(str::to_owned);
    let mut parents_by_id = HashMap::new();
    for link in links {
        let Some(id) = link.id else {
            return PiReplayUsagePath::Invalid;
        };
        if parents_by_id.insert(id.clone(), link.parent_id).is_some() {
            return PiReplayUsagePath::Invalid;
        }
    }
    // NOTE(2026-08-29, #1662): Pi writes the current leaf last and leaves abandoned siblings earlier in the file. omp instead replays the final entry's leaf selection: a missing `activeLeafId` selects the entry itself, `null` clears the leaf, and a captured leaf that no longer exists falls back to the newest self-selecting entry.
    let mut entry_id = match leaf_selection {
        PiLeafSelection::Cleared => return PiReplayUsagePath::Active(Vec::new()),
        PiLeafSelection::Invalid => return PiReplayUsagePath::Invalid,
        PiLeafSelection::Entry(id) if parents_by_id.contains_key(&id) => id,
        PiLeafSelection::Entry(_) => {
            let Some(id) = fallback_leaf_id else {
                return PiReplayUsagePath::Active(Vec::new());
            };
            id
        }
    };
    if parents_by_id
        .values()
        .flatten()
        .any(|parent| !parents_by_id.contains_key(parent))
        || has_cyclic_entry_links(&parents_by_id)
    {
        return PiReplayUsagePath::Invalid;
    }

    let usage_by_id = usage
        .iter()
        .enumerate()
        .filter_map(|(index, usage)| usage.entry_id.as_deref().map(|id| (id, index)))
        .collect::<HashMap<_, _>>();
    let mut active_usage = Vec::new();
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(entry_id.clone()) {
            return PiReplayUsagePath::Invalid;
        }
        if let Some(&usage_index) = usage_by_id.get(entry_id.as_str()) {
            active_usage.push(usage_index);
        }
        let Some(parent_id) = parents_by_id.get(&entry_id) else {
            return PiReplayUsagePath::Invalid;
        };
        let Some(parent_id) = parent_id else {
            break;
        };
        entry_id = parent_id.clone();
    }
    active_usage.reverse();
    PiReplayUsagePath::Active(active_usage)
}

fn has_cyclic_entry_links(parents_by_id: &HashMap<String, Option<String>>) -> bool {
    let mut validated = HashSet::new();
    for start in parents_by_id.keys() {
        if validated.contains(start) {
            continue;
        }

        let mut path = HashSet::new();
        let mut entry_id = start.clone();
        while !validated.contains(&entry_id) {
            if !path.insert(entry_id.clone()) {
                return true;
            }
            let Some(parent_id) = parents_by_id.get(&entry_id) else {
                return true;
            };
            let Some(parent_id) = parent_id else {
                break;
            };
            entry_id = parent_id.clone();
        }
        validated.extend(path);
    }
    false
}

pub(super) fn replay_billed_cost_bits(mode: CostMode, cost: f64) -> Option<u64> {
    if mode == CostMode::Calculate {
        return None;
    }
    Some(if cost == 0.0 {
        0.0_f64.to_bits()
    } else {
        cost.to_bits()
    })
}
