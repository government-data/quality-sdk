//! A provided capability's `endpoint` property (decision 0009, amended
//! 2026-11-30): where its consumers reach it, an `https://` URL whose host
//! may hold `{core}`, the master's machine name. The agent writes it,
//! expanded, into each consumer's `.env`.

use crate::ManifestError;

/// The property's key in a provided capability's `properties`.
pub const ENDPOINT: &str = "endpoint";
/// The placeholder for the master's machine name.
pub const CORE_PLACEHOLDER: &str = "{core}";

const SCHEME: &str = "https://";

/// A provider's endpoint with `{core}` replaced: the URL and its host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub url: String,
    pub host: String,
}

/// The host of an `https://` URL with no user, query or fragment: lower
/// case letters, digits, `-` and `.`, then an optional port.
fn parse(url: &str) -> Result<(&str, &str), String> {
    let rest = url
        .strip_prefix(SCHEME)
        .ok_or_else(|| format!("{url:?} is not an https:// URL"))?;
    if rest.contains(['@', '?', '#']) || rest.contains(|c: char| !c.is_ascii_graphic()) {
        return Err(format!(
            "{url:?} has a user, a query, a fragment or a space"
        ));
    }
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = match authority.rsplit_once(':') {
        Some((h, port)) => {
            port.parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or_else(|| format!("{url:?} has no valid port"))?;
            h
        }
        None => authority,
    };
    Ok((host, path))
}

fn plain_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with(['.', '-'])
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

/// Whether `value` is an endpoint the agent can expand: checked when a
/// manifest is read.
pub(crate) fn check(what: &str, value: &serde_json::Value) -> Result<(), ManifestError> {
    let bad = |why: String| ManifestError::Invalid(format!("{what}: endpoint {why}"));
    let url = value
        .as_str()
        .ok_or_else(|| bad("must be a string".into()))?;
    let (host, path) = parse(url).map_err(bad)?;
    if path.contains(['{', '}']) || !plain_host(&host.replace(CORE_PLACEHOLDER, "core")) {
        return Err(bad(format!(
            "{url:?}: its host is lower case letters, digits, '-', '.' and {CORE_PLACEHOLDER} only"
        )));
    }
    Ok(())
}

/// `url` with each `{core}` replaced by `core` (the master's machine
/// name), and its host; refused when the result is not a plain host.
pub fn expand(url: &str, core: &str) -> Result<Endpoint, String> {
    let url = url.replace(CORE_PLACEHOLDER, &core.to_ascii_lowercase());
    let (host, _) = parse(&url)?;
    if !plain_host(host) {
        return Err(format!("{url:?} has no host a container can map"));
    }
    let host = host.to_string();
    Ok(Endpoint { url, host })
}
