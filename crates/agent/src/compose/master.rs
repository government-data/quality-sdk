//! The services a module runs on the master (decision 0013, section 1 and
//! its Consequences): those of its `compose.yml` that no role of its
//! manifest's `topology` lists. A role's services run only on the machines
//! that join with that role, so the master neither starts them nor holds
//! them to its health. A module without `topology` runs every service here.

use std::collections::{BTreeMap, BTreeSet};

use module_manifest::Manifest;
use serde::Deserialize;

use super::DockerCompose;

#[derive(Deserialize)]
struct ComposeFile {
    #[serde(default)]
    services: BTreeMap<String, serde_json::Value>,
}

/// Which of a module's services run on the master.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnMaster {
    /// Every service: the module declares no role.
    All,
    /// Only these (none when every service belongs to a role), sorted.
    Only(Vec<String>),
}

impl OnMaster {
    /// Whether `service` runs on the master.
    pub fn runs(&self, service: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(services) => services.iter().any(|s| s == service),
        }
    }
}

/// The master's services of `manifest`, from the module's `compose.yml`.
pub(super) fn on_master(manifest: &Manifest, compose: &str) -> Result<OnMaster, String> {
    let Some(topology) = &manifest.topology else {
        return Ok(OnMaster::All);
    };
    let file: ComposeFile = serde_saphyr::from_str(compose)
        .map_err(|e| format!("{}: compose.yml: {e}", manifest.name))?;
    let roles: BTreeSet<&str> = topology
        .roles
        .iter()
        .flat_map(|r| r.services.iter().map(String::as_str))
        .collect();
    Ok(OnMaster::Only(
        file.services
            .into_keys()
            .filter(|s| !roles.contains(s.as_str()))
            .collect(),
    ))
}

impl DockerCompose {
    /// `module`'s services on the master: every one without a manifest or
    /// without `topology`, else those of `current/compose.yml` no role lists.
    pub fn on_master(&self, module: &str) -> Result<OnMaster, String> {
        let Some(manifest) = crate::manifests::read(&self.install, module)? else {
            return Ok(OnMaster::All);
        };
        if manifest.topology.is_none() {
            return Ok(OnMaster::All);
        }
        let path = self.install.join(module).join("current/compose.yml");
        let compose =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        on_master(&manifest, &compose)
    }

    /// Whether every service of `module` belongs to a role, so nothing of it
    /// runs here: Compose is not called for it (its `compose.yml` may need
    /// values only its machines have).
    pub fn none_here(&self, module: &str) -> bool {
        self.on_master(module)
            .is_ok_and(|o| o == OnMaster::Only(Vec::new()))
    }
}

#[cfg(test)]
#[path = "master_tests.rs"]
mod tests;
