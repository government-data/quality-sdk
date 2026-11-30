//! A critical volume of a role's service (decision 0020): dumped on the
//! role's machines, so the agent never copies it on the master, and a
//! manifest with one needs an agent that asks the core for it.

use module_manifest::{Manifest, ROLE_BACKUP_AGENT};

const LAKE: &str = "name: lake-rustfs\nversion: 0.7.0\ndata:\n  volumes:\n    \
    - { name: rustfs-data, service: rustfs, path: /data, backup: replica }\n    \
    - { name: cache, service: rustfs, path: /cache, critical: false }\n    \
    - { name: admin-state, service: admin-local, path: /state }\n\
    topology:\n  roles:\n    - { name: lake, services: [rustfs, gate], strategy: all }\n    \
    - { name: lake-replica, services: [rustfs, gate], strategy: all }\n";

#[test]
fn a_critical_volume_of_a_role_s_service_is_named_once_per_role() {
    let m = Manifest::parse(LAKE).unwrap();
    let named: Vec<(&str, &str)> = m
        .role_volumes()
        .map(|(r, v)| (r.name.as_str(), v.name.as_str()))
        .collect();
    assert_eq!(
        named,
        [("lake", "rustfs-data"), ("lake-replica", "rustfs-data")]
    );
    assert!(m.role_runs("rustfs") && m.role_runs("gate"));
    assert!(!m.role_runs("admin-local"));
    let needed = m.agent_needed().unwrap();
    assert_eq!(needed, semver::Version::parse(ROLE_BACKUP_AGENT).unwrap());
}

#[test]
fn without_roles_nothing_is_a_role_s_volume() {
    let m = Manifest::parse(
        "name: docs\nversion: 0.2.0\ndata:\n  volumes:\n    \
         - { name: site, service: web, path: /srv }\n",
    )
    .unwrap();
    assert_eq!(m.role_volumes().count(), 0);
    assert!(!m.role_runs("web"));
}
