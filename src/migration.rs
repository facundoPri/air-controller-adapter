//! Moving a Mac from the two-app reader (preview.4 to preview.7) to the
//! single app.
//!
//! Before, a separate "ACA Reader" helper (`dev.facundo.ReadyForAirCapture`)
//! ran as the background service and had its own Input Monitoring entry. Now
//! the background reader is ACA's own executable under a new launchd label,
//! so it shares ACA's signing identity and privacy entries. On launch ACA:
//!
//! 1. asks macOS whether the old service is still registered;
//! 2. if so, unregisters it, which also stops its process, and removes the
//!    old helper's privacy entries, which nothing uses any more;
//! 3. leaves a marker so setup explains, across a Reopen ACA, why macOS asks
//!    to approve the background item once more.
//!
//! ACA's own permissions and the data folder (configuration and mappings)
//! are never touched: they belong to ACA, which keeps its identity.
use crate::{service::Status, setup::Legacy};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// Written in the data folder once an old reader service was found.
pub const MARKER: &str = "upgraded-from-aca-reader";
/// The retired helper's bundle identifier.
pub const OLD_READER_ID: &str = "dev.facundo.ReadyForAirCapture";

/// Whether an old reader service in this state must be removed. `NotFound`
/// and `NotRegistered` mean macOS has nothing registered under the old label.
pub fn needs_removal(status: Status) -> bool {
    matches!(status, Status::Enabled | Status::RequiresApproval)
}

/// The steps one migration run performs, given the old service's status and
/// the result of unregistering it. Pure, so every path is testable.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    Nothing,
    Remove,
}
pub fn plan(old: Status) -> Plan {
    if needs_removal(old) {
        Plan::Remove
    } else {
        Plan::Nothing
    }
}

#[derive(Clone, Default)]
pub struct Migration {
    state: Arc<Mutex<Legacy>>,
    upgraded: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

impl Migration {
    /// `upgraded` comes from a marker left by an earlier run.
    pub fn new(root: &Path) -> Self {
        let migration = Self::default();
        migration
            .upgraded
            .store(root.join(MARKER).exists(), Ordering::Release);
        migration
    }
    pub fn state(&self) -> Legacy {
        self.state.lock().unwrap().clone()
    }
    pub fn upgraded(&self) -> bool {
        self.upgraded.load(Ordering::Acquire)
    }
    /// Setup finished: the explanation is no longer needed.
    pub fn forget(&self, root: &Path) {
        self.upgraded.store(false, Ordering::Release);
        let _ = std::fs::remove_file(root.join(MARKER));
    }
    /// Check for the old service and remove it, off the UI thread: both calls
    /// are synchronous round trips to macOS's service manager.
    #[cfg(all(target_os = "macos", feature = "managed-reader"))]
    pub fn start(&self, root: PathBuf) {
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = self.clone();
        std::thread::Builder::new()
            .name("aca-migration".into())
            .spawn(move || {
                this.run(
                    &root,
                    crate::service::legacy_status,
                    crate::service::unregister_legacy,
                    forget_old_reader_permissions,
                );
                this.running.store(false, Ordering::Release);
            })
            .expect("migration thread");
    }
    #[cfg(not(all(target_os = "macos", feature = "managed-reader")))]
    pub fn start(&self, _root: PathBuf) {}

    /// One migration run with injectable system calls.
    pub fn run(
        &self,
        root: &Path,
        status: impl Fn() -> Status,
        unregister: impl Fn() -> Result<(), String>,
        forget_permissions: impl Fn() -> Result<(), String>,
    ) {
        let old = status();
        if plan(old) == Plan::Nothing {
            *self.state.lock().unwrap() = Legacy::Gone;
            return;
        }
        let _ = std::fs::write(root.join(MARKER), b"");
        self.upgraded.store(true, Ordering::Release);
        *self.state.lock().unwrap() = Legacy::Removing;
        crate::launch_log::write(&format!(
            "migration: old ACA Reader service {old:?}; removing it"
        ));
        let result = unregister();
        crate::launch_log::write(&format!("migration: old service removed={result:?}"));
        *self.state.lock().unwrap() = match result {
            Ok(()) => {
                let forgot = forget_permissions();
                crate::launch_log::write(&format!(
                    "migration: old ACA Reader privacy entries reset={forgot:?}"
                ));
                Legacy::Gone
            }
            Err(error) => Legacy::Failed(error),
        };
    }
}

/// Remove the retired helper's privacy entries (its Input Monitoring row).
/// They belong to an identity nothing runs as any more. ACA's own entries
/// are left alone.
#[cfg(target_os = "macos")]
pub fn forget_old_reader_permissions() -> Result<(), String> {
    let output = std::process::Command::new("/usr/bin/tccutil")
        .args(["reset", "All", OLD_READER_ID])
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn only_a_registered_old_service_is_removed() {
        assert_eq!(plan(Status::Enabled), Plan::Remove);
        assert_eq!(plan(Status::RequiresApproval), Plan::Remove);
        for status in [Status::NotRegistered, Status::NotFound, Status::Unknown] {
            assert_eq!(plan(status), Plan::Nothing);
        }
    }

    #[test]
    fn a_clean_mac_is_left_alone() {
        let root = root();
        let m = Migration::new(&root);
        let unregistered = Cell::new(false);
        m.run(
            &root,
            || Status::NotFound,
            || {
                unregistered.set(true);
                Ok(())
            },
            || Ok(()),
        );
        assert!(!unregistered.get());
        assert_eq!(m.state(), Legacy::Gone);
        assert!(!m.upgraded());
        assert!(!root.join(MARKER).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_upgrade_removes_the_old_service_and_its_entries_and_keeps_data() {
        let root = root();
        let config = br#"{"version":3,"buttons":[]}"#;
        std::fs::write(root.join("config.json"), config).unwrap();
        let m = Migration::new(&root);
        let forgot = Cell::new(false);
        m.run(
            &root,
            || Status::Enabled,
            || Ok(()),
            || {
                forgot.set(true);
                Ok(())
            },
        );
        assert_eq!(m.state(), Legacy::Gone);
        assert!(forgot.get());
        assert!(m.upgraded());
        // The marker survives a Reopen ACA; the configuration is untouched.
        assert!(Migration::new(&root).upgraded());
        assert_eq!(std::fs::read(root.join("config.json")).unwrap(), config);
        m.forget(&root);
        assert!(!Migration::new(&root).upgraded());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_removal_is_reported_and_keeps_old_entries() {
        let root = root();
        let m = Migration::new(&root);
        let forgot = Cell::new(false);
        m.run(
            &root,
            || Status::RequiresApproval,
            || Err("Operation not permitted".into()),
            || {
                forgot.set(true);
                Ok(())
            },
        );
        assert_eq!(m.state(), Legacy::Failed("Operation not permitted".into()));
        // Entries are only forgotten once the service is really gone.
        assert!(!forgot.get());
        // A second run (Remove old reader) can still succeed.
        m.run(&root, || Status::RequiresApproval, || Ok(()), || Ok(()));
        assert_eq!(m.state(), Legacy::Gone);
        std::fs::remove_dir_all(root).unwrap();
    }
}
