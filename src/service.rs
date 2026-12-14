//! Managed reader contract. Registration, permission and HID readiness are separate facts.
pub const PROTOCOL_VERSION: u64 = 4;

#[derive(Debug, Clone)]
pub struct Handshake {
    pub build: String,
}
impl Handshake {
    pub fn current() -> Self {
        Self {
            build: option_env!("ACA_BUILD_ID").unwrap_or("unpackaged").into(),
        }
    }
    pub fn accepts(&self, protocol: u64, build: &str) -> Result<(), String> {
        if protocol != PROTOCOL_VERSION || build != self.build {
            return Err("The installed reader belongs to another ACA build. Stop ACA, remove its service, then enable this version.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Status {
    #[default]
    Unknown,
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Not checked",
            Self::NotRegistered => "Not enabled",
            Self::Enabled => "Enabled",
            Self::RequiresApproval => "Approval required in Login Items & Extensions",
            Self::NotFound => "No registered service found",
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Register,
    OpenSettings,
    Connect,
    Wait,
}
#[derive(Default)]
pub struct Setup {
    attempted: bool,
}
impl Setup {
    pub fn advance(&mut self, status: Status) -> Step {
        match status {
            Status::NotRegistered | Status::NotFound if !self.attempted => {
                self.attempted = true;
                Step::Register
            }
            Status::RequiresApproval => Step::OpenSettings,
            Status::Enabled => Step::Connect,
            _ => Step::Wait,
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        ffi::{CStr, CString, c_char, c_void},
        os::fd::FromRawFd,
        os::unix::net::UnixStream,
    };
    unsafe extern "C" {
        fn aca_service_status() -> i32;
        fn aca_service_register(error: *mut c_char, cap: usize) -> i32;
        fn aca_service_unregister(error: *mut c_char, cap: usize) -> i32;
        fn aca_service_settings();
        fn aca_legacy_service_status() -> i32;
        fn aca_legacy_service_unregister(error: *mut c_char, cap: usize) -> i32;
        fn aca_stable_identity() -> i32;
        fn aca_channel_connect(fd: *mut i32, error: *mut c_char, cap: usize) -> *mut c_void;
        fn aca_channel_drop(channel: *mut c_void);
        fn aca_service_run(error: *mut c_char, cap: usize) -> i32;
        fn aca_session_active(uid: u32, session: u32) -> bool;
    }
    fn operation(call: unsafe extern "C" fn(*mut c_char, usize) -> i32) -> Result<(), String> {
        let mut error = [0; 2048];
        if unsafe { call(error.as_mut_ptr(), error.len()) } == 0 {
            Ok(())
        } else {
            Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                .to_string_lossy()
                .into_owned())
        }
    }
    fn status_from(code: i32) -> Status {
        match code {
            0 => Status::NotRegistered,
            1 => Status::Enabled,
            2 => Status::RequiresApproval,
            3 => Status::NotFound,
            _ => Status::Unknown,
        }
    }
    pub fn status() -> Status {
        status_from(unsafe { aca_service_status() })
    }
    /// The separate "ACA Reader" service registered by preview.4 to preview.7.
    pub fn legacy_status() -> Status {
        status_from(unsafe { aca_legacy_service_status() })
    }
    pub fn unregister_legacy() -> Result<(), String> {
        operation(aca_legacy_service_unregister)
    }
    pub fn signed() -> bool {
        unsafe { aca_stable_identity() != 0 }
    }
    pub fn register() -> Result<(), String> {
        if !signed() {
            return Err("This build is ad-hoc signed. Use a stable Apple-signed ACA.app to enable its background service.".into());
        }
        operation(aca_service_register)
    }
    pub fn unregister() -> Result<(), String> {
        operation(aca_service_unregister)
    }
    pub fn open_settings() {
        unsafe { aca_service_settings() }
    }
    pub fn run() -> Result<(), String> {
        crate::hardware::initialize_hid_on_main_thread()?;
        operation(aca_service_run)
    }
    pub fn session_active(uid: u32, session: u32) -> bool {
        unsafe { aca_session_active(uid, session) }
    }
    pub struct Channel(*mut c_void);
    // Ownership moves with the HID worker. Native callbacks synchronize their own state.
    unsafe impl Send for Channel {}
    impl Channel {
        pub fn connect() -> Result<(Self, UnixStream), String> {
            match Self::connect_once() {
                // After an update the reader may still run the previous
                // executable; it exits on this answer and launchd starts the
                // new one, so one retry reaches the matching build.
                Err(e) if is_stale_reader(&e) => {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    Self::connect_once()
                }
                result => result,
            }
        }
        fn connect_once() -> Result<(Self, UnixStream), String> {
            let mut fd = -1;
            let mut error = [0; 2048];
            let channel = unsafe { aca_channel_connect(&mut fd, error.as_mut_ptr(), error.len()) };
            if channel.is_null() {
                return Err(unsafe { CStr::from_ptr(error.as_ptr()) }
                    .to_string_lossy()
                    .into_owned());
            }
            Ok((Self(channel), unsafe { UnixStream::from_raw_fd(fd) }))
        }
    }
    impl Drop for Channel {
        fn drop(&mut self) {
            unsafe { aca_channel_drop(self.0) }
        }
    }
    fn is_stale_reader(error: &str) -> bool {
        error.contains("Reader version mismatch") || error.contains("from another ACA build")
    }
    #[unsafe(no_mangle)]
    extern "C" fn aca_build_id() -> *const c_char {
        static BUILD: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
        BUILD
            .get_or_init(|| CString::new(Handshake::current().build).unwrap())
            .as_ptr()
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn aca_accept_handshake(protocol: u64, build: *const c_char) -> bool {
        if build.is_null() {
            return false;
        }
        unsafe extern "C" {
            fn strnlen(value: *const c_char, max: usize) -> usize;
        }
        if unsafe { strnlen(build, 65) } > 64 {
            return false;
        }
        let build = unsafe { CStr::from_ptr(build) }.to_string_lossy();
        Handshake::current().accepts(protocol, &build).is_ok()
    }
    #[unsafe(no_mangle)]
    extern "C" fn aca_reader_session(fd: i32, uid: u32, session: u32) {
        // Never unwind across the C boundary; dropping the stream releases HID on every exit.
        let result = std::panic::catch_unwind(|| {
            crate::capture::serve_authenticated(
                unsafe { UnixStream::from_raw_fd(fd) },
                uid,
                session,
            )
        });
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("ACA reader released: {error}"),
            Err(_) => eprintln!("ACA reader panic; session released"),
        }
        if crate::capture::access_may_be_stale() {
            // launchd restarts the reader on ACA's next connection, and only a
            // new process sees Input Monitoring that was allowed meanwhile.
            eprintln!("ACA reader exiting so its next start rechecks Input Monitoring");
            std::process::exit(0);
        }
    }
}
#[cfg(target_os = "macos")]
pub use mac::*;

/// `SMAppService.status` is a synchronous XPC round trip to smd. On the
/// owner's Mac it blocked ACA's UI thread for about 80 ms once a second,
/// which made every loading animation stutter. One watcher thread asks
/// instead; the UI reads its last answer and when it was taken.
#[cfg(target_os = "macos")]
pub mod watch {
    use super::Status;
    use std::{
        sync::{Condvar, Mutex, OnceLock},
        time::{Duration, Instant},
    };
    struct Shared {
        last: Mutex<(Status, Option<Instant>, bool)>,
        wake: Condvar,
    }
    fn shared() -> &'static Shared {
        static SHARED: OnceLock<Shared> = OnceLock::new();
        SHARED.get_or_init(|| {
            std::thread::Builder::new()
                .name("aca-service-status".into())
                .spawn(|| {
                    loop {
                        let shared = shared();
                        // Clear a pending refresh first and stamp the time the
                        // question was asked, so an answer that was already
                        // in flight never looks newer than a later event.
                        shared.last.lock().unwrap().2 = false;
                        let asked = Instant::now();
                        let status = super::status();
                        let mut last = shared.last.lock().unwrap();
                        last.0 = status;
                        last.1 = Some(asked);
                        let _ = shared
                            .wake
                            .wait_timeout_while(last, Duration::from_secs(1), |l| !l.2)
                            .unwrap();
                    }
                })
                .expect("service status thread");
            Shared {
                last: Mutex::new((Status::Unknown, None, false)),
                wake: Condvar::new(),
            }
        })
    }
    /// The last observed status and when it was observed; never blocks on smd.
    pub fn cached() -> (Status, Option<Instant>) {
        let last = shared().last.lock().unwrap();
        (last.0, last.1)
    }
    /// Ask again now, e.g. after registering or removing the service.
    pub fn refresh() {
        let shared = shared();
        shared.last.lock().unwrap().2 = true;
        shared.wake.notify_all();
    }
}

#[cfg(target_os = "macos")]
pub fn command(command: &str) -> Result<String, String> {
    match command {
        "--build-info" => Ok(format!(
            "{} {}",
            if cfg!(feature = "service-probe") {
                "service-probe"
            } else if cfg!(feature = "managed-reader") {
                "managed-reader"
            } else {
                "legacy"
            },
            Handshake::current().build
        )),
        "--service-status" => Ok(format!(
            "Service: {:?}\nStable Apple signing identity: {}\nBuild: {}\nCapture: unverified",
            status(),
            signed(),
            Handshake::current().build
        )),
        "--enable-service" => {
            match status() {
                Status::Enabled => {}
                Status::RequiresApproval => {}
                _ => register()?,
            }
            Ok(format!(
                "Service: {:?}. Approve ACA in System Settings > General > Login Items & Extensions if requested. Capture remains unverified.",
                status()
            ))
        }
        "--remove-service" => {
            if status() != Status::NotRegistered {
                unregister()?;
            }
            Ok("ACA background service removed. User mappings were preserved.".into())
        }
        "--probe-reader" => probe(),
        _ => Err("Unknown service command".into()),
    }
}
#[cfg(target_os = "macos")]
fn probe() -> Result<String, String> {
    use std::time::{Duration, Instant};
    if status() != Status::Enabled {
        return Err("Enable and approve ACA's background service before testing capture.".into());
    }
    let mut broker = crate::capture::Broker::managed();
    broker.tick()?;
    if !broker.available() {
        return Err("No authenticated reader handshake".into());
    }
    println!(
        "Authenticated XPC and reader handshake: passed; Input Monitoring: {:?}",
        broker.input_access
    );
    let api = hidapi::HidApi::new().map_err(|e| e.to_string())?;
    let devices = crate::hardware::physical_devices(
        api.device_list()
            .filter(|d| {
                crate::hardware::is_remote(d.product_string(), d.vendor_id(), d.product_id())
            })
            .map(|d| (d.path().to_string_lossy().into_owned(), d)),
    );
    if devices.len() != 1 {
        return Err(format!(
            "Expected exactly one MR-01 interface, observed {}. Close other ACA versions, wake the remote and retry.",
            devices.len()
        ));
    }
    let descriptor = broker.open(&devices[0].path().to_string_lossy())?;
    println!(
        "Exclusive MR-01 open: passed; descriptor: {} bytes. Press remote buttons for 20 seconds.",
        descriptor.len()
    );
    let until = Instant::now() + Duration::from_secs(20);
    let mut reports = 0;
    while Instant::now() < until {
        match broker.read()? {
            Some(crate::capture::CaptureRead::Report(bytes)) => {
                reports += 1;
                println!("Report {reports}: {} bytes", bytes.len());
            }
            Some(crate::capture::CaptureRead::DeviceLost(error)) => return Err(error),
            None => {}
        }
    }
    broker.close()?;
    if reports == 0 {
        return Err("Exclusive open and release succeeded, but no reports arrived. Report delivery and action forwarding remain unverified.".into());
    }
    Ok(format!(
        "Received {reports} reports through the authenticated service. HID close acknowledged. This diagnostic does not execute mappings; validate forwarding separately in ACA."
    ))
}

/// Liveness watchdog shared by managed and legacy transports. A healthy managed
/// session has no wall-clock expiry; authorization remains subject to revocation.
pub struct CaptureLease {
    heartbeat: std::time::Duration,
}
impl CaptureLease {
    pub fn new(now: std::time::Duration) -> Self {
        Self { heartbeat: now }
    }
    pub fn heartbeat(&mut self, now: std::time::Duration) {
        self.heartbeat = now;
    }
    pub fn check(&self, now: std::time::Duration, active_session: bool) -> Result<(), String> {
        if !active_session {
            return Err("User session is no longer active; remote released".into());
        }
        if now.saturating_sub(self.heartbeat) > std::time::Duration::from_secs(2) {
            return Err("ACA heartbeat expired; remote released".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod packaging_tests {
    //! The reader is wired in three places that must agree: the build script
    //! (its launchd plists), the native adapter (labels and protocol) and the
    //! Rust constants. A mismatch only shows on a signed install, so check it here.
    const BUILD: &str = include_str!("../script/build_unified.sh");
    const NATIVE: &str = include_str!("../native/service.m");

    fn plist<'a>(name: &str) -> &'a str {
        let start = BUILD
            .find(&format!("LaunchDaemons/{name}\" <<'PLIST'"))
            .unwrap_or_else(|| panic!("{name} is not written by the build"));
        let rest = &BUILD[start..];
        &rest[..rest[1..].find("\nPLIST").unwrap()]
    }

    #[test]
    fn the_native_protocol_matches_rust() {
        assert!(NATIVE.contains(&format!(
            "static const uint64_t ACAProtocol = {};",
            super::PROTOCOL_VERSION
        )));
        assert!(!NATIVE.contains("\"protocol\", 3"));
    }

    #[test]
    fn the_reader_is_acas_own_executable_under_the_new_label() {
        let reader = plist("dev.facundo.ACA.Reader.plist");
        assert!(reader.contains("<key>Label</key><string>dev.facundo.ACA.Reader</string>"));
        assert!(
            reader.contains(
                "<key>BundleProgram</key><string>Contents/MacOS/ReadyForAirStudio</string>"
            )
        );
        assert!(reader.contains("<string>--service</string>"));
        assert!(reader.contains("<key>dev.facundo.ACA.Reader</key><true/>"));
        assert!(NATIVE.contains("Plist = @\"dev.facundo.ACA.Reader.plist\""));
        assert!(NATIVE.contains("Service = \"dev.facundo.ACA.Reader\""));
        // Both ends require ACA's own signing identity.
        assert!(NATIVE.contains("Identity = @\"dev.facundo.ReadyForAirStudio\""));
        assert!(!NATIVE.contains("peer_requirement(@\"dev.facundo.ReadyForAirCapture\")"));
        #[cfg(feature = "managed-reader")]
        assert!(crate::session::READER_PLIST.ends_with("/dev.facundo.ACA.Reader.plist"));
        // No separate helper bundle is built any more.
        assert!(!BUILD.contains("Helpers/ACA Reader.app"));
        assert!(!BUILD.contains("--bin ready-air-capture"));
    }

    #[test]
    fn the_old_label_ships_only_to_be_removed() {
        let old = plist("dev.facundo.ReadyForAirCapture.plist");
        assert!(old.contains("<string>--retired-service</string>"));
        // Nothing can reach it: no Mach service, never started at load.
        assert!(!old.contains("MachServices"));
        assert!(!old.contains("RunAtLoad"));
        assert!(NATIVE.contains("LegacyPlist = @\"dev.facundo.ReadyForAirCapture.plist\""));
        assert!(NATIVE.contains("int aca_legacy_service_unregister("));
    }
}
