//! Each master module's `hosts.yml` (decision 0013, amendment of
//! 2026-11-30): a Compose override beside the module's `.env`, with an
//! `extra_hosts` entry `<name>:<address>` for every name of every other
//! live machine the core lists (`GET /updater/v1/machines`), on each of the
//! module's services that runs on the master and has its own network
//! namespace (not one with `network_mode`): Docker's DNS does not read the
//! host's `/etc/hosts`, so a module reaches the lake machine
//! (`QD_LAKE_GATE`) or a worker by name only through it. The same file
//! `qd-node` writes for a role's modules from its registry answer. The
//! master itself is not listed: its modules map its names themselves.
//!
//! [`crate::compose::command`] adds it after `compose.yml` when it [`fits`],
//! so every `up` reads it; the agent writes it before each round and, when
//! it changed, brings the module's running services up again so they take
//! it ([`crate::compose::DockerCompose::sync_hosts`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The file, in `<install>/<module>/`.
pub const FILE: &str = "hosts.yml";

/// Another live machine: its certificate's names and its address.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Host {
    pub names: Vec<String>,
    pub address: String,
}

#[derive(Deserialize)]
struct ComposeFile {
    #[serde(default)]
    services: BTreeMap<String, Service>,
}

#[derive(Deserialize)]
struct Service {
    #[serde(default)]
    network_mode: Option<String>,
}

/// Where `module`'s file goes.
pub fn path(install: &Path, module: &str) -> PathBuf {
    install.join(module).join(FILE)
}

/// The override's text for the services of `compose` that `runs` keeps; a
/// name or address that cannot be written is left out.
pub fn override_text(
    compose: &str,
    runs: &dyn Fn(&str) -> bool,
    hosts: &[Host],
) -> Result<String, String> {
    let file: ComposeFile =
        serde_saphyr::from_str(compose).map_err(|e| format!("compose.yml: {e}"))?;
    let entries: Vec<String> = hosts
        .iter()
        .filter(|h| h.address.parse::<std::net::Ipv4Addr>().is_ok())
        .flat_map(|h| {
            h.names
                .iter()
                .filter(|n| is_dns_name(n))
                .map(move |n| format!("{}:{}", n.to_ascii_lowercase(), h.address))
        })
        .collect();
    let mut text = String::from("services:\n");
    let mut any = false;
    for (name, service) in &file.services {
        if service.network_mode.is_some() || !runs(name) {
            continue;
        }
        any = true;
        text.push_str(&format!("  {name}:\n    extra_hosts:"));
        if entries.is_empty() {
            text.push_str(" []\n");
        } else {
            text.push('\n');
            for e in &entries {
                text.push_str(&format!("      - \"{e}\"\n"));
            }
        }
    }
    if !any {
        text = "services: {}\n".into();
    }
    Ok(text)
}

/// Whether `module`'s file is there and names only services of its
/// current `compose.yml`: a file left from a version that had other
/// services is not used (Compose refuses a service with no image) until
/// the next round writes it again.
pub fn fits(install: &Path, module: &str) -> bool {
    let services = |path: PathBuf| -> Option<Vec<String>> {
        let text = std::fs::read_to_string(path).ok()?;
        let file: ComposeFile = serde_saphyr::from_str(&text).ok()?;
        Some(file.services.into_keys().collect())
    };
    let compose = install.join(module).join("current/compose.yml");
    match (services(path(install, module)), services(compose)) {
        (Some(ours), Some(all)) => ours.iter().all(|s| all.contains(s)),
        _ => false,
    }
}

/// Writes `text` as `module`'s file when it differs: whether it changed.
pub fn write(install: &Path, module: &str, text: &str) -> Result<bool, String> {
    let path = path(install, module);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    let partial = path.with_extension("yml.partial");
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

fn is_dns_name(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|l| {
            (1..=63).contains(&l.len())
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[cfg(test)]
#[path = "module_hosts_tests.rs"]
mod tests;
