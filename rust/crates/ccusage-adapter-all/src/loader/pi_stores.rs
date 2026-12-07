use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use ccusage_adapter_common::source::SourceOptions;

use super::ResolvedNamedPiStore;
use crate::{Result, adapter::pi, cli::NamedPiStore};

pub(super) fn resolve_named_pi_store_paths(
    stores: &[NamedPiStore],
    default_pi: SourceOptions<'_>,
) -> Result<Vec<ResolvedNamedPiStore>> {
    let mut owners = BTreeMap::<PathBuf, String>::new();
    for path in pi::default_paths(default_pi.pi_path, default_pi.pi_agent_dir)? {
        owners.insert(path_key(&path), "default pi store".to_string());
    }

    let mut resolved = Vec::with_capacity(stores.len());
    for store in stores {
        let mut paths = Vec::new();
        let mut collision_owners = BTreeSet::new();
        for path in pi::named_store_paths(&store.path)? {
            let key = path_key(&path);
            if let Some(owner) = overlapping_owner(&owners, &key) {
                collision_owners.insert(owner);
                continue;
            }
            owners.insert(key, format!("pi.stores name '{}'", store.name));
            paths.push(path);
        }

        if !collision_owners.is_empty() {
            return Err(crate::cli_error(format!(
                "Invalid ccusage config: pi.stores name '{}' paths overlap {}",
                store.name,
                collision_owners.into_iter().collect::<Vec<_>>().join(", ")
            )));
        }

        resolved.push(ResolvedNamedPiStore {
            name: store.name.clone(),
            paths,
            excluded_paths: Vec::new(),
        });
    }

    // NOTE: an explicit pi.stores entry named `omp` owns OMP accounting, so
    // automatic discovery is disabled rather than competing with the user's
    // explicit path selection.
    if resolved.iter().any(|store| store.name == "omp") {
        return Ok(resolved);
    }

    let mut automatic_paths = Vec::new();
    let mut automatic_excluded_paths = BTreeSet::new();
    for root in pi::omp_default_paths()? {
        let root_key = path_key(&root);
        // An equal or broader explicit root already reads the candidate.
        if owners.keys().any(|owned| root_key.starts_with(owned)) {
            continue;
        }
        // The automatic candidate is broader than these explicit roots. Keep
        // scanning it, but filter their subtrees at load time so calls remain
        // attributed to their configured owner exactly once.
        automatic_excluded_paths.extend(
            owners
                .keys()
                .filter(|owned| owned.starts_with(&root_key))
                .cloned(),
        );
        automatic_paths.push(root);
    }
    if !automatic_paths.is_empty() {
        resolved.push(ResolvedNamedPiStore {
            name: "omp".to_string(),
            paths: automatic_paths,
            excluded_paths: automatic_excluded_paths.into_iter().collect(),
        });
    }

    Ok(resolved)
}

fn overlapping_owner(owners: &BTreeMap<PathBuf, String>, key: &Path) -> Option<String> {
    overlapping_owner_entry(owners, key).map(|(_, owner)| owner)
}

fn overlapping_owner_entry<'a>(
    owners: &'a BTreeMap<PathBuf, String>,
    key: &Path,
) -> Option<(&'a PathBuf, String)> {
    owners
        .iter()
        .find(|(owned, _)| paths_overlap(key, owned))
        .map(|(owned, owner)| (owned, owner.clone()))
}

fn path_key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}
