//! The core's own module ([`crate::CORE`]) starts before every other
//! module: its Traefik makes the networks the others declare `external`.
//! The update engine's order names no module (decision 0003); the agent
//! moves the core to the front of it, still after any module that
//! provides a capability the core requires.

use module_manifest::Manifest;
use updater::engine::OfferedPackage;

use crate::CORE;

/// `order` with the core moved forward to just after the last module
/// before it for which `provides_for_core` holds (to the front when none
/// does). Every other module keeps its place relative to the rest: a
/// module that requires the core's capabilities was already after it.
pub fn core_first(mut order: Vec<String>, provides_for_core: impl Fn(&str) -> bool) -> Vec<String> {
    let Some(at) = order.iter().position(|m| m == CORE) else {
        return order;
    };
    let to = order[..at]
        .iter()
        .rposition(|m| provides_for_core(m))
        .map_or(0, |i| i + 1);
    let core = order.remove(at);
    order.insert(to, core);
    order
}

/// The packages' modules in [`updater::engine::apply_order`]'s order, the
/// core first ([`core_first`]).
pub fn packages_core_first(ordered: &[OfferedPackage]) -> Vec<String> {
    let requires: &[String] = ordered
        .iter()
        .find(|p| p.module == CORE)
        .map_or(&[], |p| &p.requires);
    let names = ordered.iter().map(|p| p.module.clone()).collect();
    core_first(names, |m| {
        ordered
            .iter()
            .filter(|p| p.module == m)
            .flat_map(|p| &p.provides)
            .any(|c| requires.contains(c))
    })
}

/// `order` the core first ([`core_first`]) from the modules' manifests
/// (`manifest`), as an update puts its version: a module without one
/// provides nothing.
pub fn manifests_core_first(
    order: Vec<String>,
    manifest: impl Fn(&str) -> Result<Option<Manifest>, String>,
) -> Result<Vec<String>, String> {
    if !order.iter().any(|m| m == CORE) {
        return Ok(order);
    }
    let requires: Vec<String> = manifest(CORE)?
        .map(|m| {
            m.requires
                .capabilities
                .into_iter()
                .map(|c| c.name)
                .collect()
        })
        .unwrap_or_default();
    let mut providers = Vec::new();
    for m in order.iter().filter(|m| *m != CORE) {
        let provides = manifest(m)?.is_some_and(|x| {
            x.provides
                .capabilities
                .iter()
                .any(|c| requires.contains(&c.name))
        });
        if provides {
            providers.push(m.clone());
        }
    }
    Ok(core_first(order, |m| providers.iter().any(|p| p == m)))
}

#[cfg(test)]
mod tests {
    use updater::engine::apply_order;

    use super::*;

    fn package(module: &str, provides: &[&str], requires: &[&str]) -> OfferedPackage {
        let names = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect();
        OfferedPackage {
            module: module.into(),
            key: format!("packages/{module}.tar.gz"),
            sha256: "0".repeat(64),
            provides: names(provides),
            requires: names(requires),
        }
    }

    #[test]
    fn the_core_starts_first_and_the_requires_still_order_the_rest() {
        let packages = [
            package("engine-trino", &[], &["sql-query"]),
            package("docs", &[], &[]),
            package(CORE, &["oidc"], &[]),
            package("query-trino", &["sql-query"], &["oidc"]),
        ];
        let order = packages_core_first(&apply_order(&packages).unwrap());
        assert_eq!(order, [CORE, "docs", "query-trino", "engine-trino"]);
    }

    #[test]
    fn a_core_that_requires_a_module_starts_right_after_it() {
        let packages = [
            package("docs", &[], &[]),
            package("lake-rustfs", &["object-store"], &[]),
            package(CORE, &[], &["object-store"]),
        ];
        let order = packages_core_first(&apply_order(&packages).unwrap());
        assert_eq!(order, ["docs", "lake-rustfs", CORE]);
        let order = core_first(order, |_| false);
        assert_eq!(order, [CORE, "docs", "lake-rustfs"]);
    }

    const STORE: &str = "{ name: object-store, version: 1, protocols: [s3] }";

    #[test]
    fn an_update_puts_the_core_first_from_the_manifests() {
        let manifest = |m: &str| -> Result<Option<Manifest>, String> {
            let extra = match m {
                CORE => format!("requires: {{ capabilities: [{STORE}] }}"),
                "lake-rustfs" => format!("provides: {{ capabilities: [{STORE}] }}"),
                "bi" => return Ok(None),
                _ => String::new(),
            };
            Manifest::parse(&format!("name: {m}\nversion: 1.0.0\n{extra}\n"))
                .map(Some)
                .map_err(|e| e.to_string())
        };
        let order = ["bi", "docs", "lake-rustfs", CORE, "query-trino"].map(String::from);
        assert_eq!(
            manifests_core_first(order.to_vec(), manifest).unwrap(),
            ["bi", "docs", "lake-rustfs", CORE, "query-trino"]
        );
        let order = ["bi", "docs", CORE].map(String::from);
        assert_eq!(
            manifests_core_first(order.to_vec(), manifest).unwrap(),
            [CORE, "bi", "docs"]
        );
    }

    #[test]
    fn an_order_without_the_core_is_kept() {
        let order = vec!["docs".to_string(), "bi".to_string()];
        assert_eq!(core_first(order.clone(), |_| true), order);
    }
}
