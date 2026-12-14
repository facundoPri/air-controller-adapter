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
//!    to enable the background item once more.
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
/// Written once the old helper's privacy entries were reset. Until then every
/// launch tries again, also when the old service was already removed by hand
/// (Connection → Remove background service in preview.7) or by an earlier run
/// that stopped before the reset.
pub const RESET_MARKER: &str = "old-reader-entries-reset";
/// Failed removals after which setup stops blocking on the old service and
/// only reports it.
pub const ATTEMPTS: u32 = 2;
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
    failures: Arc<std::sync::atomic::AtomicU32>,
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
                    || forget_old_reader_permissions(&root),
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
        if plan(old) == Plan::Remove {
            let _ = std::fs::write(root.join(MARKER), b"");
            self.upgraded.store(true, Ordering::Release);
            *self.state.lock().unwrap() = Legacy::Removing;
            crate::launch_log::write(&format!(
                "migration: old ACA Reader service {old:?}; removing it"
            ));
            let mut result = unregister();
            // A removal that timed out may still have completed.
            if result.is_err() && plan(status()) == Plan::Nothing {
                result = Ok(());
            }
            crate::launch_log::write(&format!("migration: old service removed={result:?}"));
            if let Err(error) = result {
                let failures = self.failures.fetch_add(1, Ordering::AcqRel) + 1;
                *self.state.lock().unwrap() = if failures >= ATTEMPTS {
                    Legacy::Stuck(error)
                } else {
                    Legacy::Failed(error)
                };
                // Entries are only reset once the old service is really gone.
                return;
            }
        }
        if !root.join(RESET_MARKER).exists() {
            let forgot = forget_permissions();
            crate::launch_log::write(&format!(
                "migration: old ACA Reader privacy entries reset={forgot:?}"
            ));
            if forgot.is_ok() {
                let _ = std::fs::write(root.join(RESET_MARKER), b"");
            }
        }
        *self.state.lock().unwrap() = Legacy::Gone;
    }
}

/// Remove the retired helper's privacy entries (its Input Monitoring row).
/// They belong to an identity nothing runs as any more. ACA's own entries
/// are left alone.
#[cfg(target_os = "macos")]
pub fn forget_old_reader_permissions(root: &Path) -> Result<(), String> {
    const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    forget_with(
        root,
        || {
            let output = std::process::Command::new("/usr/bin/tccutil")
                .args(["reset", "All", OLD_READER_ID])
                .output()
                .map_err(|e| e.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
            }
        },
        |app, register| {
            let _ = std::process::Command::new(LSREGISTER)
                .arg(if register { "-f" } else { "-u" })
                .arg(app)
                .output();
        },
    )
}

/// `tccutil` only resets an identifier macOS can resolve to an app. An
/// update replaces ACA.app in place, so the old helper inside it is gone and
/// its row stays behind, hidden but still granted. When the first reset
/// cannot resolve the identifier, register a placeholder app with the old
/// identifier just long enough to reset it, then remove the placeholder.
pub fn forget_with(
    root: &Path,
    reset: impl Fn() -> Result<(), String>,
    register: impl Fn(&Path, bool),
) -> Result<(), String> {
    let first = match reset() {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    let dir = root.join(".old-reader");
    let app = dir.join("ACA Reader.app");
    let result = write_placeholder(&app).and_then(|()| {
        register(&app, true);
        let result = reset();
        register(&app, false);
        result
    });
    let _ = std::fs::remove_dir_all(&dir);
    result.map_err(|second| format!("{first}; with a placeholder: {second}"))
}

fn write_placeholder(app: &Path) -> Result<(), String> {
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).map_err(|e| e.to_string())?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{OLD_READER_ID}</string>
<key>CFBundleName</key><string>ACA Reader</string>
<key>CFBundleExecutable</key><string>placeholder</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
"#
    );
    std::fs::write(app.join("Contents/Info.plist"), plist).map_err(|e| e.to_string())?;
    let exe = macos.join("placeholder");
    std::fs::write(&exe, "#!/bin/sh\n").map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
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
        // A Mac that never had the old reader still gets one reset, then never again.
        assert!(root.join(RESET_MARKER).exists());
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
        assert!(root.join(RESET_MARKER).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_old_entry_whose_app_is_gone_is_reset_through_a_placeholder() {
        let root = root();
        let app = root.join(".old-reader/ACA Reader.app");
        let registered = std::cell::RefCell::new(Vec::new());
        let result = forget_with(
            &root,
            || {
                // tccutil resolves the identifier only while the placeholder is registered.
                let plist = std::fs::read_to_string(app.join("Contents/Info.plist"));
                match (plist, registered.borrow().last()) {
                    (Ok(plist), Some((_, true))) if plist.contains(OLD_READER_ID) => Ok(()),
                    _ => Err("No such bundle identifier".into()),
                }
            },
            |path, on| registered.borrow_mut().push((path.to_path_buf(), on)),
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            *registered.borrow(),
            vec![(app.clone(), true), (app.clone(), false)]
        );
        assert!(!root.join(".old-reader").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_resolvable_old_entry_needs_no_placeholder() {
        let root = root();
        let registered = Cell::new(false);
        assert_eq!(
            forget_with(&root, || Ok(()), |_, _| registered.set(true)),
            Ok(())
        );
        assert!(!registered.get());
        let failed = forget_with(&root, || Err("denied".into()), |_, _| {});
        assert_eq!(failed, Err("denied; with a placeholder: denied".into()));
        assert!(!root.join(".old-reader").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_old_service_removed_by_hand_still_has_its_entries_reset_until_it_works() {
        let root = root();
        let m = Migration::new(&root);
        let resets = Cell::new(0);
        let reset = |ok: bool| {
            resets.set(resets.get() + 1);
            if ok {
                Ok(())
            } else {
                Err("tccutil failed".to_string())
            }
        };
        m.run(
            &root,
            || Status::NotRegistered,
            || unreachable!(),
            || reset(false),
        );
        assert_eq!(m.state(), Legacy::Gone);
        assert!(!root.join(RESET_MARKER).exists());
        m.run(
            &root,
            || Status::NotRegistered,
            || unreachable!(),
            || reset(true),
        );
        m.run(
            &root,
            || Status::NotRegistered,
            || unreachable!(),
            || reset(true),
        );
        assert_eq!(resets.get(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_removal_that_finished_late_counts_and_repeated_failures_stop_blocking() {
        let root = root();
        let m = Migration::new(&root);
        let calls = Cell::new(0);
        // Times out, but the second status check shows it is gone.
        m.run(
            &root,
            || {
                calls.set(calls.get() + 1);
                if calls.get() == 1 {
                    Status::Enabled
                } else {
                    Status::NotRegistered
                }
            },
            || Err("timed out".into()),
            || Ok(()),
        );
        assert_eq!(m.state(), Legacy::Gone);

        let root2 = super::tests::root();
        let m = Migration::new(&root2);
        for _ in 0..ATTEMPTS {
            m.run(
                &root2,
                || Status::Enabled,
                || Err("denied".into()),
                || Ok(()),
            );
        }
        assert_eq!(m.state(), Legacy::Stuck("denied".into()));
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(root2).unwrap();
    }
}
