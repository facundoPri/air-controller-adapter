//! Read-only permission observations; no prompts or mutations during polling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Access {
    #[default]
    Unknown,
    Denied,
    Granted,
    Verified,
}
impl Access {
    pub fn from_hid(value: u8) -> Self {
        match value {
            0 => Self::Granted,
            1 => Self::Denied,
            _ => Self::Unknown,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Not checked",
            Self::Denied => "Denied",
            Self::Granted => "Permission granted",
            Self::Verified => "Reading verified",
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Snapshot {
    pub input: Access,
    pub accessibility: bool,
    pub bluetooth: Access,
}
impl Snapshot {
    pub fn observe() -> Self {
        Self {
            input: input(),
            accessibility: crate::native_input::trusted(),
            bluetooth: optional("bluetooth"),
        }
    }
}
impl Access {
    pub fn allowed(self) -> bool {
        matches!(self, Self::Granted | Self::Verified)
    }
}

pub fn input() -> Access {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "IOKit", kind = "framework")]
        unsafe extern "C" {
            fn IOHIDCheckAccess(request: u32) -> u32;
        }
        Access::from_hid(unsafe { IOHIDCheckAccess(1) } as u8)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Access::Unknown
    }
}
pub fn optional(kind: &str) -> Access {
    #[cfg(target_os = "macos")]
    unsafe {
        use std::ffi::c_void;
        #[link(name = "CoreBluetooth", kind = "framework")]
        unsafe extern "C" {}
        #[link(name = "objc")]
        unsafe extern "C" {
            fn objc_getClass(name: *const std::ffi::c_char) -> *mut c_void;
            fn sel_registerName(name: *const std::ffi::c_char) -> *mut c_void;
            fn objc_msgSend(receiver: *mut c_void, selector: *mut c_void) -> *mut c_void;
        }
        let value = if kind == "bluetooth" {
            let call: unsafe extern "C" fn(*mut c_void, *mut c_void) -> isize =
                std::mem::transmute(objc_msgSend as *const ());
            call(
                objc_getClass(c"CBManager".as_ptr()),
                sel_registerName(c"authorization".as_ptr()),
            )
        } else {
            return Access::Unknown;
        };
        match value {
            3 => Access::Granted,
            1 | 2 => Access::Denied,
            _ => Access::Unknown,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = kind;
        Access::Unknown
    }
}
/// Transport handshake alone never proves the helper can read the remote.
pub fn capture_observation(reported: Access, service: bool, packets: bool) -> Access {
    if !service {
        Access::Unknown
    } else if reported == Access::Denied {
        Access::Denied
    } else if packets {
        Access::Verified
    } else {
        reported
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handshake_does_not_grant_input_permission() {
        assert_eq!(
            capture_observation(Access::Denied, true, false),
            Access::Denied
        );
        assert_eq!(
            capture_observation(Access::Granted, true, false),
            Access::Granted
        );
        assert_eq!(
            capture_observation(Access::Granted, true, true),
            Access::Verified
        );
        assert_eq!(
            capture_observation(Access::Granted, false, true),
            Access::Unknown
        );
    }
}

pub fn open_settings(pane: &str) -> Result<String, String> {
    let url = match pane {
        "input" => "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent",
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        "bluetooth" => "x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth",
        "radio" => "x-apple.systempreferences:com.apple.BluetoothSettings",
        "automation" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation"
        }
        _ => return Err("Unknown panel".into()),
    };
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| e.to_string())
        .and_then(|s| {
            if s.success() {
                Ok(if pane == "radio" {
                    "Bluetooth Settings opened. Select the intended remote to connect or disconnect.".into()
                } else {
                    "Settings opened. Enable the specified app and check again.".into()
                })
            } else {
                Err("Could not open Settings".into())
            }
        })
}

/// Called only in response to an explicit setup/capture request, never during polling.
#[cfg(target_os = "macos")]
pub fn request_input() -> bool {
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOHIDRequestAccess(request: u32) -> bool;
    }
    unsafe { IOHIDRequestAccess(1) }
}

/// One permission ACA can walk someone through, named by the app that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grant {
    /// ACA reads the remote while you edit buttons.
    AppInput,
    /// ACA performs actions and types with the virtual keyboard.
    AppAccessibility,
    /// ACA searches for and pairs a new remote.
    AppBluetooth,
    /// ACA's background reader (ACA's own executable, run by launchd) reads
    /// the remote while actions are on. It shares ACA's Input Monitoring
    /// entry, so this is the same switch as `AppInput`, seen from the reader.
    ReaderInput,
}
impl Grant {
    pub const ALL: [Grant; 4] = [
        Grant::AppInput,
        Grant::ReaderInput,
        Grant::AppAccessibility,
        Grant::AppBluetooth,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::AppInput => "ACA · Input Monitoring",
            Self::ReaderInput => "ACA background reader · Input Monitoring",
            Self::AppAccessibility => "ACA · Accessibility",
            Self::AppBluetooth => "ACA · Bluetooth",
        }
    }
    /// What breaks without it, in one line.
    pub fn purpose(self) -> &'static str {
        match self {
            Self::AppInput => {
                "Lets ACA see every remote button while you edit and identify buttons."
            }
            Self::ReaderInput => {
                "The same ACA switch, as the background reader sees it: your actions and the keyboard need it."
            }
            Self::AppAccessibility => {
                "Lets ACA perform actions, move the pointer and type with the virtual keyboard."
            }
            Self::AppBluetooth => {
                "Only for Pair a remote. An already connected remote works without it."
            }
        }
    }
    fn pane(self) -> &'static str {
        match self {
            Self::AppInput | Self::ReaderInput => "input",
            Self::AppAccessibility => "accessibility",
            Self::AppBluetooth => "bluetooth",
        }
    }
    fn list(self) -> &'static str {
        match self {
            Self::AppInput | Self::ReaderInput => "Input Monitoring",
            // macOS 27 titles this list "Device Control and Data Access".
            Self::AppAccessibility => "Accessibility (Device Control and Data Access)",
            Self::AppBluetooth => "Bluetooth",
        }
    }
    fn subject(self) -> &'static str {
        "ACA"
    }
    /// The bundle that belongs in this list, when ACA runs from its app.
    pub fn bundle(self) -> Option<std::path::PathBuf> {
        app_bundle(&std::env::current_exe().ok()?)
    }
    /// Whether this permission is allowed in `snapshot` plus the reader's report.
    pub fn met(self, snapshot: Snapshot, reader: Access) -> Option<bool> {
        let tri = |a: Access| match a {
            Access::Unknown => None,
            Access::Denied => Some(false),
            Access::Granted | Access::Verified => Some(true),
        };
        match self {
            Self::AppInput => tri(snapshot.input),
            Self::ReaderInput => tri(reader),
            Self::AppAccessibility => Some(snapshot.accessibility),
            Self::AppBluetooth => tri(snapshot.bluetooth),
        }
    }
}

/// macOS runs a quarantined app that was not moved from its download folder
/// from a randomized read-only copy ("App Translocation").
pub fn translocated() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().contains("/AppTranslocation/"))
}

/// The `.app` bundle that contains `exe` (`ACA.app/Contents/MacOS/<exe>`), if any.
pub fn app_bundle(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let bundle = exe.ancestors().nth(3)?;
    let inside =
        exe.parent()?.file_name()? == "MacOS" && exe.parent()?.parent()?.file_name()? == "Contents";
    (inside && bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Explicit "Grant" for one permission: let macOS add the entry where it can,
/// open the exact Settings list and float the app's icon beside it.
pub fn grant(kind: Grant) -> Result<String, String> {
    grant_together(&[kind])
}

/// Grant permissions that live in the same Settings list in one go: one
/// list opens and the helper shows every app that still needs it, so the
/// person drags them in together instead of being asked for one, then the
/// other. Requests for the reader travel through its own connection.
pub fn grant_together(kinds: &[Grant]) -> Result<String, String> {
    let Some(&first) = kinds.first() else {
        return Err("Nothing to grant".into());
    };
    debug_assert!(kinds.iter().all(|k| k.pane() == first.pane()));
    #[cfg(target_os = "macos")]
    for kind in kinds {
        match kind {
            // Both calls only prompt the first time and add ACA, switched off, to the list.
            Grant::AppInput => match input() {
                Access::Granted | Access::Verified if kinds.len() == 1 => {
                    return Ok("Input Monitoring is already allowed for ACA.".into());
                }
                // The first request waits behind macOS's own prompt, so it must
                // not hold the window; its answer still arrives through polling.
                Access::Unknown => {
                    std::thread::spawn(request_input);
                }
                _ => {}
            },
            Grant::AppAccessibility => {
                unsafe extern "C" {
                    fn aca_request_accessibility() -> bool;
                }
                if unsafe { aca_request_accessibility() } && kinds.len() == 1 {
                    return Ok("Accessibility is already allowed for ACA.".into());
                }
            }
            Grant::AppBluetooth | Grant::ReaderInput => {}
        }
    }
    open_settings(first.pane())?;
    // ACA and its background reader share one entry: ask for it once.
    let mut names = kinds.iter().map(|k| k.subject()).collect::<Vec<_>>();
    names.dedup();
    let one = names.len() == 1;
    let who = names.join(" and ");
    let title = if one {
        first.title().to_string()
    } else {
        format!("{who} · {}", first.list())
    };
    let detail = if one && first.pane() == "input" && cfg!(feature = "managed-reader") {
        format!(
            "In {}, switch on {who}. One switch covers ACA and its background reader.",
            first.list(),
        )
    } else if one {
        format!(
            "In {}, switch on {}. {}",
            first.list(),
            who,
            first.purpose()
        )
    } else {
        format!(
            "In {}, switch on {}. Both are part of ACA and both need it.",
            first.list(),
            who
        )
    };
    let mut bundles = kinds.iter().filter_map(|k| k.bundle()).collect::<Vec<_>>();
    bundles.dedup();
    if bundles.len() == names.len() {
        show_guide(&title, &detail, &bundles);
        Ok(format!(
            "Settings opened on {}. Switch on {who}, or drag {} from the small ACA window into the list. This updates by itself.",
            first.list(),
            if one { "its icon" } else { "their icons" },
        ))
    } else {
        Ok(format!(
            "Settings opened on {}. Switch on {who}; if missing, choose + and add it. This updates by itself.",
            first.list(),
        ))
    }
}

fn show_guide(title: &str, detail: &str, bundles: &[std::path::PathBuf]) {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{CString, c_char};
        unsafe extern "C" {
            fn aca_permission_guide_show(
                title: *const c_char,
                detail: *const c_char,
                paths: *const c_char,
            );
        }
        let clean = |s: &str| CString::new(s.replace('\0', "")).unwrap_or_default();
        let paths = bundles
            .iter()
            .map(|b| b.to_string_lossy().replace('\n', " "))
            .collect::<Vec<_>>()
            .join("\n");
        let (t, d, p) = (clean(title), clean(detail), clean(&paths));
        unsafe { aca_permission_guide_show(t.as_ptr(), d.as_ptr(), p.as_ptr()) }
        unsafe extern "C" {
            fn aca_permission_guide_visible() -> bool;
        }
        crate::launch_log::write(&format!(
            "permission helper for {} visible={}",
            bundles
                .iter()
                .map(|b| b.file_name().unwrap_or_default().to_string_lossy())
                .collect::<Vec<_>>()
                .join("+"),
            unsafe { aca_permission_guide_visible() }
        ));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (title, detail, bundles);
}

/// Hide the floating helper, for example once its permission is allowed.
pub fn close_guide() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn aca_permission_guide_close();
        }
        unsafe { aca_permission_guide_close() }
    }
}

#[cfg(test)]
mod grant_tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn finds_the_enclosing_app_only_for_bundled_executables() {
        assert_eq!(
            app_bundle(Path::new(
                "/Applications/ACA.app/Contents/MacOS/ReadyForAirStudio"
            )),
            Some("/Applications/ACA.app".into())
        );
        assert_eq!(
            app_bundle(Path::new("/repo/target/debug/ready-for-air")),
            None
        );
        assert_eq!(
            app_bundle(Path::new("/x/Tool.app/Contents/Helpers/tool")),
            None
        );
    }
    #[test]
    fn each_permission_reads_its_own_process() {
        let snapshot = Snapshot {
            input: Access::Granted,
            accessibility: false,
            bluetooth: Access::Unknown,
        };
        // ACA's own grant never stands in for the reader's, and vice versa.
        assert_eq!(Grant::AppInput.met(snapshot, Access::Denied), Some(true));
        assert_eq!(
            Grant::ReaderInput.met(snapshot, Access::Denied),
            Some(false)
        );
        assert_eq!(
            Grant::ReaderInput.met(snapshot, Access::Verified),
            Some(true)
        );
        assert_eq!(
            Grant::AppAccessibility.met(snapshot, Access::Granted),
            Some(false)
        );
        assert_eq!(Grant::AppBluetooth.met(snapshot, Access::Granted), None);
    }
}
