//! Where a module reaches the capabilities it requires (decision 0009,
//! amended 2026-11-30): each installed provider's declared `endpoint`,
//! written into the consumer's `.env` as `QD_CAP_<NAME>_URL`, `_HOST`
//! and, when the provider declares one, `_AUDIENCE`. Nothing is assumed:
//! a provider that declares no endpoint gives no line.

use module_manifest::{expand_endpoint, Manifest, ENDPOINT};

/// The prefix of every `.env` key this module writes: all are the agent's.
pub const PREFIX: &str = "QD_CAP_";

/// A required capability's provider endpoint, as declared (`{core}` not
/// yet replaced).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consumed {
    pub capability: String,
    pub endpoint: String,
    pub audience: Option<String>,
}

/// The endpoints of what `m` requires, from its providers among
/// `installed` (by name and version), in the order `m` requires them.
pub fn consumed(m: &Manifest, installed: &[Manifest]) -> Vec<Consumed> {
    m.requires
        .capabilities
        .iter()
        .filter_map(|r| {
            let provided = installed
                .iter()
                .filter(|p| p.name != m.name)
                .flat_map(|p| &p.provides.capabilities)
                .find(|p| p.name == r.name && p.version == r.version)?;
            let text = |key: &str| provided.properties.get(key)?.as_str().map(str::to_string);
            Some(Consumed {
                capability: r.name.clone(),
                endpoint: text(ENDPOINT)?,
                audience: text("token-audience"),
            })
        })
        .collect()
}

/// The `.env` lines of `consumed`, with `{core}` as `core` (the master's
/// machine name).
pub fn env_lines(consumed: &[Consumed], core: &str) -> Result<Vec<(String, String)>, String> {
    let mut lines = Vec::new();
    for c in consumed {
        let key = format!(
            "{PREFIX}{}",
            c.capability.to_ascii_uppercase().replace('-', "_")
        );
        let e = expand_endpoint(&c.endpoint, core)
            .map_err(|e| format!("{}'s endpoint: {e}", c.capability))?;
        lines.push((format!("{key}_URL"), e.url));
        lines.push((format!("{key}_HOST"), e.host));
        if let Some(a) = &c.audience {
            lines.push((format!("{key}_AUDIENCE"), a.clone()));
        }
    }
    Ok(lines)
}

/// [`env_lines`] with the master's name from the installation's values
/// (`QD_CORE_NAME`); none when nothing is consumed.
pub fn with_core_values(
    consumed: &[Consumed],
    core: &[(&str, String)],
) -> Result<Vec<(String, String)>, String> {
    if consumed.is_empty() {
        return Ok(Vec::new());
    }
    let name = core.iter().find(|(k, _)| *k == "QD_CORE_NAME");
    env_lines(
        consumed,
        &name.ok_or("the core's values have no QD_CORE_NAME")?.1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(text: &str) -> Manifest {
        Manifest::parse(text).unwrap()
    }

    const TRINO: &str = "name: engine-trino\nversion: 0.1.4\nprovides: { capabilities: [\
        { name: sql-query, version: 1, protocols: [q], properties: \
        { token-audience: trino, endpoint: 'https://trino.{core}' } }, \
        { name: trino-cluster, version: 484, protocols: [i], properties: \
        { endpoint: 'https://trino.{core}' } }] }\n";
    const BI: &str = "name: bi\nversion: 0.2.0\nrequires: { capabilities: [\
        { name: sql-query, version: 1, protocols: [q] }, { name: lake, version: 1, protocols: [s3] }] }\n";

    #[test]
    fn a_required_capability_gets_its_provider_endpoint_host_and_audience() {
        let c = consumed(&manifest(BI), &[manifest(TRINO)]);
        assert_eq!(
            c.len(),
            1,
            "only what it requires, from a declared endpoint"
        );
        let lines = env_lines(&c, "qd-master").unwrap();
        assert_eq!(
            lines,
            [
                (
                    "QD_CAP_SQL_QUERY_URL".into(),
                    "https://trino.qd-master".into()
                ),
                ("QD_CAP_SQL_QUERY_HOST".into(), "trino.qd-master".into()),
                ("QD_CAP_SQL_QUERY_AUDIENCE".into(), "trino".into()),
            ]
        );
    }

    #[test]
    fn no_endpoint_declared_or_another_version_gives_no_line() {
        let plain = TRINO.replace(", endpoint: 'https://trino.{core}'", "");
        assert!(consumed(&manifest(BI), &[manifest(&plain)]).is_empty());
        let v2 = BI.replace("sql-query, version: 1", "sql-query, version: 2");
        assert!(consumed(&manifest(&v2), &[manifest(TRINO)]).is_empty());
    }

    #[test]
    fn a_core_name_that_is_no_host_is_refused() {
        let c = consumed(&manifest(BI), &[manifest(TRINO)]);
        assert!(env_lines(&c, "qd master").is_err());
    }
}
