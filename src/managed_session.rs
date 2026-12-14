//! App-managed registration. No administrator shell, staging copy, or session expiry.
use crate::service::{self, Setup, Status, Step};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEnd {
    Canceled,
    Expired,
    Ended,
    Failed(String),
}
impl SessionEnd {
    pub fn message(&self) -> String {
        match self {
            Self::Canceled => "ACA background approval is disabled. Enable it in Login Items & Extensions, then retry.".into(),
            Self::Expired | Self::Ended => "The reader connection ended and the remote was released. Retry when ready.".into(),
            Self::Failed(error) => format!("Reader setup: {error}"),
        }
    }
}
#[derive(Default)]
pub struct Launcher {
    pub attempted: bool,
    pub status: Status,
    pub last_error: Option<String>,
    checked: Option<Instant>,
    waiting: Option<Instant>,
    task: Option<std::thread::JoinHandle<Result<(), String>>>,
    connected: Option<Instant>,
}
impl Launcher {
    pub fn pending(&self) -> bool {
        self.task.is_some() || self.waiting.is_some()
    }
    pub fn enable(&mut self) -> Result<(), String> {
        if self.pending() {
            return Ok(());
        }
        verify_packaged_helper(&packaged_helper(
            &std::env::current_exe().map_err(|e| e.to_string())?,
        )?)?;
        self.attempted = true;
        self.last_error = None;
        self.task = Some(std::thread::spawn(|| {
            let mut setup = Setup::default();
            match setup.advance(service::status()) {
                Step::Connect => Ok(()),
                Step::OpenSettings => { service::open_settings(); Ok(()) },
                // macOS registers the service but refuses to run it until
                // it is approved; that is the approval step, not a failure.
                Step::Register => match service::register() {
                    Err(_) if service::status() == Status::RequiresApproval => {
                        service::open_settings();
                        Ok(())
                    }
                    result => result,
                },
                Step::Wait => Err("Service status is unavailable. Check Login Items & Extensions before retrying.".into()),
            }
        }));
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), String> {
        if self.task.is_some() {
            return Err("Wait for the current setup operation.".into());
        }
        self.cancel();
        self.last_error = None;
        self.task = Some(std::thread::spawn(|| {
            if service::status() == Status::NotRegistered {
                Ok(())
            } else {
                service::unregister()
            }
        }));
        Ok(())
    }
    pub fn start(&mut self, helper: &Path, _socket: &Path) -> Result<(), String> {
        if self.pending() || self.connected.is_some() {
            return Ok(());
        }
        self.attempted = true;
        verify_packaged_helper(helper)?;
        self.status = service::watch::cached().0;
        if self.status != Status::Enabled {
            return Err("Enable ACA's background service in Connection, then approve it in Login Items & Extensions.".into());
        }
        self.waiting = Some(Instant::now());
        Ok(())
    }
    pub fn authenticated(&mut self) {
        self.waiting = None;
        self.connected = Some(Instant::now());
    }
    pub fn poll(&mut self) -> Option<SessionEnd> {
        // Never ask smd from here: this runs on the UI thread every 50 ms.
        (self.status, self.checked) = service::watch::cached();
        if self.task.as_ref().is_some_and(|task| task.is_finished()) {
            let result = self
                .task
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Service setup stopped unexpectedly".into()));
            service::watch::refresh();
            if let Err(error) = result {
                self.last_error = Some(error.clone());
                return Some(SessionEnd::Failed(error));
            }
        }
        // Only an answer taken after the reader connected can end its session.
        if self
            .connected
            .is_some_and(|since| self.checked.is_some_and(|at| at > since))
            && self.status != Status::Enabled
        {
            self.cancel();
            return Some(SessionEnd::Canceled);
        }
        if self
            .waiting
            .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.waiting = None;
            return Some(SessionEnd::Failed(
                "No authenticated reader arrived. Check background approval and retry.".into(),
            ));
        }
        None
    }
    pub fn cancel(&mut self) {
        self.waiting = None;
        self.connected = None;
    }
}
// Registration cannot be cancelled while macOS owns an authorization operation.
// Its completion is reaped, and capture is separately gated by connection intent.

/// The background reader's launchd plist. Since preview.8 the reader is ACA's
/// own executable, so the plist is what must be intact inside the bundle.
pub const READER_PLIST: &str = "Contents/Library/LaunchDaemons/dev.facundo.ACA.Reader.plist";
pub fn packaged_helper(executable: &Path) -> Result<PathBuf, String> {
    let app = executable
        .ancestors()
        .nth(3)
        .ok_or("ACA app bundle not found")?;
    Ok(app.join(READER_PLIST))
}
pub fn verify_packaged_helper(helper: &Path) -> Result<(), String> {
    let app = helper
        .ancestors()
        .nth(4)
        .ok_or("ACA app bundle not found")?;
    for path in helper.ancestors().take(5) {
        let metadata = std::fs::symlink_metadata(path)
            .map_err(|_| "ACA's internal reader is missing. Reinstall the complete app.")?;
        if metadata.file_type().is_symlink() {
            return Err("ACA's reader must not be a symbolic link".into());
        }
    }
    if !helper.is_file() {
        return Err("ACA's background reader is missing. Reinstall the complete app.".into());
    }
    if !signature_valid(app)? {
        return Err("ACA's signature is invalid. Reinstall the complete signed app.".into());
    }
    Ok(())
}
/// `codesign --verify --deep` takes about 100 ms. It ran on the UI thread
/// each time the reader started, so it is checked once per app path, ahead
/// of time when possible (see `prepare_signature_check`).
fn signature_valid(app: &Path) -> Result<bool, String> {
    static CHECKED: std::sync::Mutex<Option<(PathBuf, bool)>> = std::sync::Mutex::new(None);
    if let Some((path, valid)) = CHECKED.lock().unwrap().as_ref() {
        if path == app {
            return Ok(*valid);
        }
    }
    let valid = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .output()
        .map_err(|e| e.to_string())?
        .status
        .success();
    // Only a pass is remembered; a failure is checked again next time.
    if valid {
        *CHECKED.lock().unwrap() = Some((app.to_path_buf(), valid));
    }
    Ok(valid)
}
/// Verify the running app's signature on a background thread at launch.
pub fn prepare_signature_check() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(app) = exe.ancestors().nth(3).map(Path::to_path_buf) else {
        return;
    };
    if app.extension().is_some_and(|e| e == "app") {
        std::thread::spawn(move || {
            let _ = signature_valid(&app);
        });
    }
}
