//! A provided capability's `endpoint` (decision 0009, amended 2026-11-30):
//! checked when read, expanded with the master's machine name.

use module_manifest::{expand_endpoint, Manifest, ManifestError, ENDPOINT_AGENT};

fn provider(endpoint: &str) -> Result<Manifest, ManifestError> {
    Manifest::parse(&format!(
        "name: qsvtrino\nversion: 1.0.0\nprovides:\n  capabilities:\n    - name: sql-query\n      \
         version: 1\n      protocols: [trino-client-protocol]\n      properties:\n        \
         token-audience: trino\n        endpoint: {endpoint}\n"
    ))
}

#[test]
fn an_https_endpoint_with_the_core_placeholder_is_read() {
    let m = provider("\"https://trino.{core}\"").unwrap();
    assert_eq!(
        m.agent_needed(),
        Some(semver::Version::parse(ENDPOINT_AGENT).unwrap())
    );
    for ok in ["https://trino.{core}:8443/v1", "https://query.example.org"] {
        provider(&format!("{ok:?}")).unwrap();
    }
}

#[test]
fn a_malformed_endpoint_is_refused() {
    for bad in [
        "\"http://trino.{core}\"",
        "\"https://{name}.x\"",
        "\"https://Trino.{core}\"",
        "\"https://user@trino.{core}\"",
        "\"https://trino.{core}/?q=1\"",
        "\"https://trino.{core}:0\"",
        "\"https://trino.{core}:http\"",
        "\"https://\"",
        "\"https://trino.{core}/{core}\"",
        "443",
    ] {
        let e = provider(bad).unwrap_err();
        assert!(matches!(e, ManifestError::Invalid(_)), "{bad}: {e}");
    }
}

#[test]
fn a_provider_without_endpoint_needs_no_newer_agent() {
    let m = Manifest::parse(
        "name: qsvtrino\nversion: 1.0.0\nprovides: { capabilities: [{ name: sql-query, \
         version: 1, protocols: [trino-client-protocol], properties: { token-audience: trino } }] }\n",
    )
    .unwrap();
    assert_eq!(m.agent_needed(), None);
}

#[test]
fn the_core_placeholder_becomes_the_master_name() {
    let e = expand_endpoint("https://trino.{core}", "QD-Master").unwrap();
    assert_eq!(e.url, "https://trino.qd-master");
    assert_eq!(e.host, "trino.qd-master");
    let e = expand_endpoint("https://trino.{core}:8443/v1", "qd-master").unwrap();
    assert_eq!(e.host, "trino.qd-master");
    assert!(expand_endpoint("https://trino.{core}", "a b").is_err());
}
