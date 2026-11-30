//! A module's internal hosts (decision 0019 point 6): names of the
//! installation's internal domain that reach one of its services through
//! the master's Traefik, by TLS passthrough on `websecure`.
//!
//! ```yaml
//! internal_hosts:
//!   - { prefix: mimir, service: gate, port: 8443 }
//! ```
//!
//! The agent writes, in the module's route file, a TCP router
//! `HostSNI(<prefix>.<internal>)` to `<service>:<port>`. The prefix must be
//! one the installation's CA puts in the master's certificate: the core
//! refuses others, since only it knows that list.

use serde::Deserialize;

use crate::validate::{check_service, check_unique, invalid};
use crate::ManifestError;

/// The most internal hosts a module declares.
pub const MAX_INTERNAL_HOSTS: usize = 8;

/// One of `internal_hosts`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InternalHost {
    /// The first label of the host: `<prefix>.<internal>`.
    pub prefix: String,
    /// The service of its `compose.yml` that terminates TLS.
    pub service: String,
    pub port: u16,
}

/// At most [`MAX_INTERNAL_HOSTS`]; each prefix one DNS label (`[a-z0-9-]`,
/// 1 to 63, no `-` at either end) and once; a Compose service; a port
/// above 0.
pub(crate) fn validate(hosts: &[InternalHost]) -> Result<(), ManifestError> {
    let what = "internal_hosts";
    if hosts.len() > MAX_INTERNAL_HOSTS {
        return Err(invalid(format!("{what}: at most {MAX_INTERNAL_HOSTS}")));
    }
    for h in hosts {
        let p = &h.prefix;
        let ok = (1..=63).contains(&p.len())
            && !p.starts_with('-')
            && !p.ends_with('-')
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok {
            return Err(invalid(format!(
                "{what}: {p:?} is not one DNS label of [a-z0-9-]"
            )));
        }
        check_service(&format!("{what} {p}"), &h.service)?;
        if h.port == 0 {
            return Err(invalid(format!("{what} {p}: the port is 1 to 65535")));
        }
    }
    check_unique(what, hosts.iter().map(|h| h.prefix.as_str()))
}
