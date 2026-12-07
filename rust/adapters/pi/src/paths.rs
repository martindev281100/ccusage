use std::{
    collections::BTreeSet,
    env,
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

use ccusage_adapter_common::{
    dir_entries,
    roots::{self, RootsEnv},
};
use ccusage_core::{Diagnostics, cli::environment::Environment};

use crate::Result;

const PI_AGENT_DIR_ENV: &str = "PI_AGENT_DIR";

const OMP_CONFIG_DIR_ENV: &str = "PI_CONFIG_DIR";
const OMP_AGENT_DIR_ENV: &str = "PI_CODING_AGENT_DIR";
const OMP_XDG_DATA_HOME_ENV: &str = "XDG_DATA_HOME";
const OMP_APP_DIR: &str = "omp";

pub fn paths(sessions_path: Option<&str>, agent_dir: Option<&str>) -> Result<Vec<PathBuf>> {
    let stores = sessions_path.and_then(roots::from_list);
    let agents = agent_dir.and_then(roots::from_list);
    if stores.is_some() || agents.is_some() {
        let agent_stores = agents
            .into_iter()
            .flatten()
            .map(|agent| agent.join("sessions"));
        return Ok(roots::directories(
            stores.into_iter().flatten().chain(agent_stores),
        ));
    }
    let candidates: Vec<PathBuf> = RootsEnv::List(PI_AGENT_DIR_ENV)
        .configured()
        .unwrap_or_else(|| {
            roots::default_candidates(false, || {
                crate::cli::home::home_dir()
                    .map(|home| home.join(".pi/agent/sessions"))
                    .into_iter()
                    .collect()
            })
        });
    Ok(roots::directories(candidates))
}

/// Existing default, custom-agent, profile, and migrated XDG OMP session roots.
/// Unified reports scan every root rather than only the active profile so usage
/// remains counted after switching profiles or directory layouts.
pub fn omp_default_paths() -> Result<Vec<PathBuf>> {
    let environment = Environment::current();
    let Some(home) = crate::cli::home::home_dir_in(&environment) else {
        return Ok(Vec::new());
    };
    let config_dir = environment
        .var_os(OMP_CONFIG_DIR_ENV)
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| ".omp".into());
    // NOTE: omp uses path.join(home, PI_CONFIG_DIR); unlike path.resolve, a
    // leading slash in PI_CONFIG_DIR does not discard the home prefix.
    let config_root = join_under_home(&home, Path::new(&config_dir));
    let xdg_app_root = xdg_app_root(&environment);
    let agent_dir_override = environment
        .var_os(OMP_AGENT_DIR_ENV)
        .filter(|path| !path.is_empty())
        .and_then(|path| resolve_from_current_dir(&path));
    let default_agent_dir = config_root.join("agent");
    let mut candidates = Vec::new();

    if let Some(xdg_app_root) = &xdg_app_root {
        candidates.push(xdg_app_root.join("sessions"));
    }
    candidates.push(default_agent_dir.join("sessions"));
    if let Some(agent_dir) = agent_dir_override {
        candidates.push(agent_dir.join("sessions"));
    }

    let mut profile_roots = vec![config_root.join("profiles")];
    if let Some(xdg_app_root) = &xdg_app_root {
        profile_roots.push(xdg_app_root.join("profiles"));
    }
    for profile in profile_names(profile_roots) {
        if let Some(xdg_app_root) = &xdg_app_root {
            candidates.push(
                xdg_app_root
                    .join("profiles")
                    .join(&profile)
                    .join("sessions"),
            );
        }
        candidates.push(
            config_root
                .join("profiles")
                .join(profile)
                .join("agent/sessions"),
        );
    }

    Ok(existing_non_overlapping_paths(candidates))
}

fn join_under_home(home: &Path, raw: &Path) -> PathBuf {
    let mut joined = normalize_path(home);
    for component in raw.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
            Component::ParentDir => {
                if !joined.pop() && !joined.has_root() {
                    joined.push(component.as_os_str());
                }
            }
            Component::Normal(_) => joined.push(component.as_os_str()),
        }
    }
    joined
}

fn resolve_from_current_dir(raw: &OsStr) -> Option<PathBuf> {
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Some(normalize_path(&path));
    }
    env::current_dir()
        .ok()
        .map(|current_dir| normalize_path(&current_dir.join(path)))
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {
                normalized.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() && !normalized.has_root() {
                    normalized.push(component.as_os_str());
                }
            }
            Component::Normal(_) => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

fn xdg_app_root(environment: &Environment) -> Option<PathBuf> {
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return None;
    }
    let data_home = environment.var_os(OMP_XDG_DATA_HOME_ENV)?;
    if data_home.is_empty() {
        return None;
    }
    let app_root = PathBuf::from(data_home).join(OMP_APP_DIR);
    app_root.exists().then_some(app_root)
}

fn profile_names(roots: impl IntoIterator<Item = PathBuf>) -> BTreeSet<std::ffi::OsString> {
    let diagnostics = Diagnostics::new("omp");
    roots
        .into_iter()
        .flat_map(|root| dir_entries(&root, &diagnostics))
        .filter(|(path, _)| path.is_dir())
        .filter_map(|(path, _)| path.file_name().map(std::ffi::OsStr::to_os_string))
        .collect()
}

fn existing_non_overlapping_paths(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut candidates = paths
        .into_iter()
        .filter(|path| path.is_dir())
        .map(|path| (canonical_path(&path), path))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|(key, _)| key.components().count());

    let mut accepted_keys: Vec<PathBuf> = Vec::new();
    let mut accepted_paths = Vec::new();
    for (key, path) in candidates {
        // Resolving aliases and ancestor roots prevents scanning the same
        // session tree twice.
        if accepted_keys
            .iter()
            .any(|accepted| paths_overlap(&key, accepted))
        {
            continue;
        }
        accepted_keys.push(key);
        accepted_paths.push(path);
    }
    accepted_paths
}

fn canonical_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| normalize_path(path))
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}

pub fn named_store_paths(raw: &str) -> Result<Vec<PathBuf>> {
    Ok(roots::from_list(raw).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ccusage_test_support::{Environment, fs_fixture};

    #[test]
    fn default_store_keeps_a_project_named_sessions() {
        let fixture = fs_fixture!({});
        let store = fixture.create_dir_all(".pi/agent/sessions");
        fixture.create_dir_all(".pi/agent/sessions/sessions");
        fixture.create_dir_all(".pi/agent/sessions/another-project");
        ccusage_test_support::Environment::with_vars([
            ("HOME", Some(fixture.root().into())),
            (PI_AGENT_DIR_ENV, None),
        ])
        .run(|| {
            assert_eq!(paths(None, None).unwrap(), vec![store]);
        })
    }

    #[test]
    fn named_store_path_expands_home_directory() {
        let fixture = fs_fixture!({});
        let store = fixture.create_dir_all(".omp/agent/sessions");
        Environment::with_var("HOME", fixture.root()).run(|| {
            let paths = named_store_paths("~/.omp/agent/sessions").unwrap();

            assert_eq!(paths, vec![store]);
        })
    }

    #[test]
    fn explicit_paths_keep_a_project_named_sessions() {
        let fixture = fs_fixture!({});
        let store = fixture.create_dir_all("pi-store");
        fixture.create_dir_all("pi-store/sessions");
        fixture.create_dir_all("pi-store/another-project");
        let raw = store.display().to_string();

        assert_eq!(paths(Some(&raw), None).unwrap(), vec![store.clone()]);
        assert_eq!(named_store_paths(&raw).unwrap(), vec![store.clone()]);
        Environment::with_var(PI_AGENT_DIR_ENV, &raw).run(|| {
            assert_eq!(paths(None, None).unwrap(), vec![store]);
        })
    }

    #[test]
    fn agent_directory_option_reads_each_sessions_store() {
        let fixture = fs_fixture!({});
        let agent = fixture.create_dir_all(".pi/agent");
        let sessions = fixture.create_dir_all(".pi/agent/sessions");
        let other = fixture.create_dir_all("other-store");
        let without_sessions = fixture.create_dir_all("empty-agent");
        let agents = format!("{},{}", agent.display(), without_sessions.display());
        Environment::with_vars([
            ("HOME", Some(fixture.root().into())),
            (PI_AGENT_DIR_ENV, Some(other.clone().into())),
        ])
        .run(|| {
            assert_eq!(paths(None, Some(&agents)).unwrap(), vec![sessions.clone()]);
            assert_eq!(
                paths(None, Some("~/.pi/agent")).unwrap(),
                vec![sessions.clone()]
            );
            assert_eq!(
                paths(Some(&other.display().to_string()), Some(&agents)).unwrap(),
                vec![other.clone(), sessions]
            );
        })
    }

    #[test]
    fn named_store_path_matches_pi_path_list_semantics() {
        let fixture = fs_fixture!({});
        let first = fixture.create_dir_all("first/sessions");
        let second = fixture.create_dir_all("second/sessions");
        let missing = fixture.path("missing/sessions");

        let raw = format!(
            " {}, {}, {}, {} ",
            first.display(),
            second.display(),
            first.display(),
            missing.display()
        );
        let paths = named_store_paths(&raw).unwrap();

        assert_eq!(paths, vec![first, second]);
    }

    #[test]
    fn configured_and_environment_paths_expand_home() {
        let fixture = fs_fixture!({});
        let store = fixture.create_dir_all(".pi/agent/sessions/project-a");
        let store = store.parent().unwrap().to_path_buf();
        ccusage_test_support::Environment::with_vars([
            ("HOME", Some(fixture.root().into())),
            (PI_AGENT_DIR_ENV, Some(" ~/.pi/agent/sessions ".into())),
        ])
        .run(|| {
            assert_eq!(paths(None, None).unwrap(), vec![store.clone()]);
            assert_eq!(
                paths(Some(" , , "), Some(" , ")).unwrap(),
                vec![store.clone()]
            );
            assert_eq!(
                paths(Some("~/.pi/agent/sessions"), None).unwrap(),
                vec![store]
            );
        })
    }

    fn isolated_omp_environment(
        fixture: &ccusage_test_support::Fixture,
        xdg_data_home: Option<&Path>,
    ) -> Environment {
        Environment::with_vars([
            ("HOME", Some(fixture.root().as_os_str().to_os_string())),
            ("USERPROFILE", None),
            ("HOMEDRIVE", None),
            ("HOMEPATH", None),
            (OMP_CONFIG_DIR_ENV, None),
            (OMP_AGENT_DIR_ENV, None),
            (
                OMP_XDG_DATA_HOME_ENV,
                xdg_data_home.map(|path| path.as_os_str().to_os_string()),
            ),
        ])
    }

    #[test]
    fn omp_default_paths_discover_default_and_inactive_profiles() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all(".omp/agent/sessions");
        let work_store = fixture.create_dir_all(".omp/profiles/work/agent/sessions");
        let hobby_store = fixture.create_dir_all(".omp/profiles/hobby/agent/sessions");

        isolated_omp_environment(&fixture, None).run(|| {
            assert_eq!(
                omp_default_paths().unwrap(),
                vec![default_store, hobby_store, work_store]
            );
        });
    }

    #[test]
    fn omp_config_dir_is_joined_under_home_even_when_absolute() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all("omp-root/agent/sessions");
        let environment = Environment::with_vars([
            ("HOME", Some(fixture.root().as_os_str().to_os_string())),
            ("USERPROFILE", None),
            (OMP_CONFIG_DIR_ENV, Some("/omp-root".into())),
            (OMP_AGENT_DIR_ENV, None),
            (OMP_XDG_DATA_HOME_ENV, None),
        ]);

        environment.run(|| {
            assert_eq!(omp_default_paths().unwrap(), vec![default_store]);
        });
    }

    #[test]
    fn omp_agent_dir_adds_a_custom_sessions_store() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all(".omp/agent/sessions");
        fixture.create_dir_all("custom-agent");
        let custom_store = fixture.create_dir_all("custom-agent/sessions");
        let environment = Environment::with_vars([
            ("HOME", Some(fixture.root().as_os_str().to_os_string())),
            ("USERPROFILE", None),
            (OMP_CONFIG_DIR_ENV, None),
            (
                OMP_AGENT_DIR_ENV,
                Some(fixture.path("custom-agent").as_os_str().to_os_string()),
            ),
            (OMP_XDG_DATA_HOME_ENV, None),
        ]);

        environment.run(|| {
            let mut paths = omp_default_paths().unwrap();
            paths.sort();
            let mut expected = vec![default_store, custom_store];
            expected.sort();
            assert_eq!(paths, expected);
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn omp_default_paths_include_the_migrated_xdg_layout() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all(".omp/agent/sessions");
        let xdg_store = fixture.create_dir_all("xdg/omp/sessions");
        let xdg_profile_store = fixture.create_dir_all("xdg/omp/profiles/work/sessions");
        let xdg_data_home = fixture.path("xdg");

        isolated_omp_environment(&fixture, Some(&xdg_data_home)).run(|| {
            assert_eq!(
                omp_default_paths().unwrap(),
                vec![xdg_store, default_store, xdg_profile_store]
            );
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn omp_xdg_layout_is_ignored_until_omp_migrates_into_it() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all(".omp/agent/sessions");
        fixture.create_dir_all("xdg");
        let xdg_data_home = fixture.path("xdg");

        isolated_omp_environment(&fixture, Some(&xdg_data_home)).run(|| {
            assert_eq!(omp_default_paths().unwrap(), vec![default_store]);
        });
    }

    #[cfg(unix)]
    #[test]
    fn omp_default_paths_skip_alias_and_nested_duplicate_roots() {
        let fixture = fs_fixture!({});
        let default_store = fixture.create_dir_all(".omp/agent/sessions");
        fixture.create_dir_all("linked-agent");
        std::os::unix::fs::symlink(&default_store, fixture.path("linked-agent/sessions")).unwrap();
        let environment = Environment::with_vars([
            ("HOME", Some(fixture.root().as_os_str().to_os_string())),
            ("USERPROFILE", None),
            (OMP_CONFIG_DIR_ENV, None),
            (
                OMP_AGENT_DIR_ENV,
                Some(fixture.path("linked-agent").as_os_str().to_os_string()),
            ),
            (OMP_XDG_DATA_HOME_ENV, None),
        ]);

        environment.run(|| {
            assert_eq!(omp_default_paths().unwrap(), vec![default_store]);
        });
    }
}
