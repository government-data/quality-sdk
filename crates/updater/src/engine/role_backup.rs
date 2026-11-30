//! A role's critical volume, backed up on the role's own machines
//! (decision 0020): after the master's own pieces, the host asks the core
//! to have every approved machine of the role dump the volume under the
//! master's backup id, and the backup is good only once the core says
//! every one of them checked its dump. A failure, or no answer within the
//! policy's time, fails the backup as any other piece. Asking again with
//! the same id is the same request, so the step can run twice.

use std::path::Path;
use std::time::Duration;

use super::{Host, Replica};

/// How often the core is asked while the machines dump.
pub const ROLE_BACKUP_POLL: Duration = Duration::from_secs(30);

/// What the core says of a role backup (`GET
/// /updater/v1/modules/{name}/role-backups/{id}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoleBackup {
    /// No installed module has a critical volume of a role's service.
    NotNeeded,
    /// A machine of the role has not reported yet.
    Pending,
    /// Every approved machine of each role checked its dump.
    Checked,
    /// A machine failed, or a role has no approved machine: why.
    Failed(String),
}

/// Wait until the role backup of `backup` is checked, at most `timeout`;
/// an error says why it is not.
pub(super) fn wait_role_backup(
    host: &dyn Host,
    backup: &Path,
    dump: &[Replica],
    timeout: Duration,
) -> Result<(), String> {
    let id = backup
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| format!("the backup {} has no name", backup.display()))?;
    let since = host.now();
    loop {
        let last_error = match host.role_backup(&id, dump) {
            Ok(RoleBackup::NotNeeded | RoleBackup::Checked) => return Ok(()),
            Ok(RoleBackup::Failed(why)) => {
                return Err(format!(
                    "a role's volume was not backed up on its machine: {why}"
                ))
            }
            Ok(RoleBackup::Pending) => None,
            Err(err) => {
                tracing::warn!("could not ask for the role backup: {err}");
                Some(err)
            }
        };
        let waited = (host.now() - since).to_std().unwrap_or_default();
        if waited >= timeout {
            let minutes = timeout.as_secs() / 60;
            return Err(match last_error {
                Some(err) => format!("no role backup checked within {minutes} min ({err})"),
                None => format!("no role backup checked within {minutes} min"),
            });
        }
        host.wait(ROLE_BACKUP_POLL);
    }
}
