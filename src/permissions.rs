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
    /// The embedded ACA Reader reads the remote while actions are on.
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
            Self::ReaderInput => "ACA Reader · Input Monitoring",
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
                "Lets the background reader receive every button so your actions and the keyboard run."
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
        if self == Self::ReaderInput {
            "ACA Reader"
        } else {
            "ACA"
        }
    }
    /// The bundle that belongs in this list, when ACA runs from its app.
    pub fn bundle(self) -> Option<std::path::PathBuf> {
        let app = app_bundle(&std::env::current_exe().ok()?)?;
        Some(if self == Self::ReaderInput {
            app.join("Contents/Library/Helpers/ACA Reader.app")
        } else {
            app
        })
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
    #[cfg(target_os = "macos")]
    match kind {
        // Both calls only prompt the first time and add ACA, switched off, to the list.
        Grant::AppInput => match input() {
            Access::Granted | Access::Verified => {
                return Ok("Input Monitoring is already allowed for ACA.".into());
            }
            // The first request waits behind macOS's own prompt, so it must
            // not hold the window; its answer still arrives through polling.
            Access::Unknown => {
                std::thread::spawn(request_input);
            }
            Access::Denied => {}
        },
        Grant::AppAccessibility => {
            unsafe extern "C" {
                fn aca_request_accessibility() -> bool;
            }
            if unsafe { aca_request_accessibility() } {
                return Ok("Accessibility is already allowed for ACA.".into());
            }
        }
        Grant::AppBluetooth | Grant::ReaderInput => {}
    }
    open_settings(kind.pane())?;
    let detail = format!(
        "In {}, switch on {}. {}",
        kind.list(),
        kind.subject(),
        kind.purpose()
    );
    match kind.bundle() {
        Some(bundle) => {
            show_guide(kind.title(), &detail, &bundle);
            Ok(format!(
                "Settings opened on {}. Switch on {}, or drag its icon from the small ACA window into the list. This status updates by itself.",
                kind.list(),
                kind.subject()
            ))
        }
        None => Ok(format!(
            "Settings opened on {}. Switch on {}; if it is missing, choose + and add it. This status updates by itself.",
            kind.list(),
            kind.subject()
        )),
    }
}

fn show_guide(title: &str, detail: &str, bundle: &std::path::Path) {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{CString, c_char};
        unsafe extern "C" {
            fn aca_permission_guide_show(
                title: *const c_char,
                detail: *const c_char,
                path: *const c_char,
            );
        }
        let clean = |s: &str| CString::new(s.replace('\0', "")).unwrap_or_default();
        let (t, d, p) = (
            clean(title),
            clean(detail),
            clean(&bundle.to_string_lossy()),
        );
        unsafe { aca_permission_guide_show(t.as_ptr(), d.as_ptr(), p.as_ptr()) }
        unsafe extern "C" {
            fn aca_permission_guide_visible() -> bool;
        }
        crate::launch_log::write(&format!(
            "permission helper for {} visible={}",
            bundle.file_name().unwrap_or_default().to_string_lossy(),
            unsafe { aca_permission_guide_visible() }
        ));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (title, detail, bundle);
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
