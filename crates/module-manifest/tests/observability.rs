//! Decision 0019's keys: a requirement's `stores`,
//! `topology.every_machine` and `internal_hosts`.

use module_manifest::{
    store_bucket, store_secrets, Manifest, ManifestError, EVERY_MACHINE_AGENT,
    INTERNAL_HOSTS_AGENT, STORES_AGENT,
};

const OBSERVABILITY: &str = "\
name: observability
version: 0.1.0
requires:
  capabilities:
    - { name: lake, version: 1, protocols: [s3, mtls-gate], stores: [logs, metrics] }
topology:
  every_machine: { services: [alloy] }
internal_hosts:
  - { prefix: mimir, service: gate, port: 8443 }
  - { prefix: loki, service: gate, port: 8444 }
";

fn refused(text: &str) -> String {
    match Manifest::parse(text) {
        Err(ManifestError::Invalid(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn with_stores(name: &str, capability: &str, stores: &str) -> String {
    format!(
        "name: {name}\nversion: 0.1.0\nrequires:\n  capabilities:\n    \
         - {{ name: {capability}, version: 1, protocols: [s3], stores: {stores} }}\n"
    )
}

#[test]
fn the_observability_module_declares_its_stores_every_machine_and_hosts() {
    let m = Manifest::parse(OBSERVABILITY).unwrap();
    assert_eq!(m.stores().collect::<Vec<_>>(), ["logs", "metrics"]);
    assert_eq!(m.every_machine().unwrap().services, ["alloy"]);
    assert!(m.topology.as_ref().unwrap().roles.is_empty());
    assert_eq!(m.internal_hosts.len(), 2);
    assert_eq!(m.internal_hosts[0].prefix, "mimir");
    assert_eq!(m.internal_hosts[0].service, "gate");
    assert_eq!(m.internal_hosts[1].port, 8444);
}

#[test]
fn a_store_has_a_bucket_and_two_issued_files() {
    assert_eq!(
        store_bucket("observability", "logs"),
        "qd-store-observability-logs"
    );
    assert_eq!(
        store_secrets("logs"),
        ["lake-store-logs-access-key", "lake-store-logs-secret-key"]
    );
}

#[test]
fn without_the_keys_nothing_changes() {
    let m = Manifest::parse("name: docs\nversion: 0.2.0\n").unwrap();
    assert_eq!(m.stores().count(), 0);
    assert!(m.every_machine().is_none());
    assert!(m.internal_hosts.is_empty());
}

#[test]
fn only_the_lake_requirement_has_stores() {
    let why = refused(&with_stores("observability", "query", "[logs]"));
    assert!(why.contains("only the \"lake\""), "{why}");
}

#[test]
fn a_store_name_is_short_lower_case_and_once() {
    for stores in [
        "[Logs]",
        "[logs_1]",
        "[\"\"]",
        "[a-very-long-store-name-of-33-char]",
    ] {
        let why = refused(&with_stores("observability", "lake", stores));
        assert!(why.contains("of [a-z0-9-]"), "{stores}: {why}");
    }
    let why = refused(&with_stores("observability", "lake", "[logs, logs]"));
    assert!(why.contains("twice"), "{why}");
    let why = refused(&with_stores("observability", "lake", "[a, b, c, d, e]"));
    assert!(why.contains("at most 4"), "{why}");
    Manifest::parse(&with_stores("observability", "lake", "[a, b, c, d]")).unwrap();
}

#[test]
fn a_store_bucket_must_be_a_bucket_name() {
    // '_' in the module's name cannot be in a bucket's.
    let why = refused(&with_stores("obs_grafana", "lake", "[logs]"));
    assert!(why.contains("'_'"), "{why}");
    // Longer than 63 bytes.
    let long = "m".repeat(50);
    let why = refused(&with_stores(&long, "lake", "[metrics]"));
    assert!(why.contains("not a bucket's name"), "{why}");
    for stores in ["[logs-]", "[-logs]"] {
        let why = refused(&with_stores("observability", "lake", stores));
        assert!(why.contains("not a bucket's name"), "{stores}: {why}");
    }
}

#[test]
fn no_generated_secret_takes_a_store_file() {
    let text = format!(
        "{OBSERVABILITY}secrets:\n  generate:\n    - {{ name: lake-store-logs-access-key }}\n"
    );
    let why = refused(&text);
    assert!(why.contains("the agent issues"), "{why}");
}

#[test]
fn every_machine_names_services_of_no_role() {
    let base = "name: observability\nversion: 0.1.0\ntopology:\n";
    for (every, expected) in [
        ("  every_machine: { services: [] }\n", "1 to 32"),
        ("  every_machine: { services: [alloy, alloy] }\n", "twice"),
        (
            "  every_machine: { services: [\"-x\"] }\n",
            "not a Compose service",
        ),
    ] {
        let why = refused(&format!("{base}{every}"));
        assert!(why.contains(expected), "{every}: {why}");
    }
    let why = refused(&format!(
        "{base}  roles:\n    - {{ name: lake, services: [rustfs, alloy], strategy: all }}\n\
         \x20 every_machine: {{ services: [alloy] }}\n"
    ));
    assert!(why.contains("also a service of the role \"lake\""), "{why}");
    let text = format!("{base}  every_machine: {{ services: [alloy], roles: [lake] }}\n");
    assert_eq!(
        Manifest::parse(&text).unwrap().unknown_keys,
        ["topology.every_machine.roles"]
    );
}

#[test]
fn an_internal_host_is_one_label_a_service_and_a_port() {
    let base = "name: observability\nversion: 0.1.0\ninternal_hosts:\n";
    for (hosts, expected) in [
        ("  - { prefix: Mimir, service: gate, port: 8443 }\n", "DNS label"),
        ("  - { prefix: mimir.x, service: gate, port: 8443 }\n", "DNS label"),
        ("  - { prefix: -mimir, service: gate, port: 8443 }\n", "DNS label"),
        ("  - { prefix: \"\", service: gate, port: 8443 }\n", "DNS label"),
        ("  - { prefix: mimir, service: \"g ate\", port: 8443 }\n", "not a Compose service"),
        ("  - { prefix: mimir, service: gate, port: 0 }\n", "1 to 65535"),
        (
            "  - { prefix: mimir, service: gate, port: 1 }\n  - { prefix: mimir, service: gate, port: 2 }\n",
            "twice",
        ),
    ] {
        let why = refused(&format!("{base}{hosts}"));
        assert!(why.contains(expected), "{hosts}: {why}");
    }
    for hosts in [
        "  - { prefix: mimir, service: gate, port: 70000 }\n",
        "  - { prefix: mimir, service: gate }\n",
    ] {
        assert!(
            matches!(
                Manifest::parse(&format!("{base}{hosts}")),
                Err(ManifestError::Malformed(_))
            ),
            "{hosts}"
        );
    }
    let tls = format!("{base}  - {{ prefix: mimir, service: gate, port: 1, tls: true }}\n");
    assert_eq!(
        Manifest::parse(&tls).unwrap().unknown_keys,
        ["internal_hosts.0.tls"]
    );
    let nine: String = (0..9)
        .map(|i| format!("  - {{ prefix: h{i}, service: gate, port: 1 }}\n"))
        .collect();
    assert!(refused(&format!("{base}{nine}")).contains("at most 8"));
}

#[test]
fn each_key_needs_its_agent() {
    let v = |s: &str| semver::Version::parse(s).unwrap();
    let m = Manifest::parse(OBSERVABILITY).unwrap();
    let highest = [STORES_AGENT, EVERY_MACHINE_AGENT, INTERNAL_HOSTS_AGENT]
        .map(v)
        .into_iter()
        .max();
    assert_eq!(m.agent_needed(), highest);
    let hosts =
        "name: x\nversion: 0.1.0\ninternal_hosts:\n  - { prefix: loki, service: gate, port: 1 }\n";
    assert_eq!(
        Manifest::parse(hosts).unwrap().agent_needed(),
        Some(v(INTERNAL_HOSTS_AGENT))
    );
    let stores = with_stores("observability", "lake", "[logs]");
    assert_eq!(
        Manifest::parse(&stores).unwrap().agent_needed(),
        Some(v(STORES_AGENT))
    );
}
