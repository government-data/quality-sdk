//! Why a manifest is refused.

/// A manifest the agent must not act on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    /// Not the YAML this crate reads (a wrong type or value of a key it
    /// knows, a missing field). A key it does not know is ignored
    /// ([`crate::Manifest::unknown_keys`]).
    #[error("the module manifest is malformed: {0}")]
    Malformed(String),
    /// It reads but breaks a rule (a name that cannot be used, a
    /// capability declared twice, a path outside the module…).
    #[error("the module manifest is invalid: {0}")]
    Invalid(String),
}
