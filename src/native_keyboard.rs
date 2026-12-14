use std::{
    ffi::{CString, c_void},
    marker::PhantomData,
    rc::Rc,
};

/// The AX destination stays on the UI thread and never reads the field's text.
pub struct Target {
    raw: *mut c_void,
    _ui_thread: PhantomData<Rc<()>>,
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn aca_keyboard_target_capture() -> *mut c_void;
    fn aca_keyboard_target_free(target: *mut c_void);
    fn aca_keyboard_target_valid(target: *mut c_void) -> bool;
    fn aca_keyboard_target_send(
        target: *mut c_void,
        text: *const u16,
        length: usize,
        key: u16,
    ) -> bool;
    fn aca_keyboard_panel_prepare(title: *const std::ffi::c_char) -> bool;
}
impl Target {
    pub fn capture() -> Result<Self, String> {
        if !crate::native_input::trusted() {
            return Err("Accessibility permission is unavailable for this ACA executable".into());
        }
        #[cfg(target_os = "macos")]
        {
            let raw = unsafe { aca_keyboard_target_capture() };
            if !raw.is_null() {
                return Ok(Self {
                    raw,
                    _ui_thread: PhantomData,
                });
            }
        }
        Err("Bring the app you want to type in to the front, then open the keyboard. Password fields are not supported.".into())
    }
    pub fn valid(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            unsafe { aca_keyboard_target_valid(self.raw) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }
    pub fn text(&self, text: &str) -> Result<(), String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.is_empty() || units.len() > 8 {
            return Err("Unsupported keyboard character".into());
        }
        self.send(&units, 0)
    }
    pub fn control(&self, key: u16) -> Result<(), String> {
        if ![36, 48, 51].contains(&key) {
            return Err("Unsupported keyboard control".into());
        }
        self.send(&[], key)
    }
    fn send(&self, units: &[u16], key: u16) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        if unsafe { aca_keyboard_target_send(self.raw, units.as_ptr(), units.len(), key) } {
            return Ok(());
        }
        Err("Keyboard output canceled because the destination could not be verified".into())
    }
}
impl Drop for Target {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            aca_keyboard_target_free(self.raw)
        }
    }
}
pub fn prepare_panel(title: &str) -> bool {
    let Ok(title) = CString::new(title) else {
        return false;
    };
    #[cfg(target_os = "macos")]
    {
        unsafe { aca_keyboard_panel_prepare(title.as_ptr()) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn pointer_position() -> (f64, f64) {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn aca_keyboard_pointer(x: *mut f64, y: *mut f64);
        }
        let (mut x, mut y) = (0., 0.);
        unsafe {
            aca_keyboard_pointer(&mut x, &mut y);
        }
        (x, y)
    }
    #[cfg(not(target_os = "macos"))]
    {
        (0., 0.)
    }
}

/// The frontmost app's front window as (x, y, width, height) in global
/// display coordinates, when it has one on screen.
pub fn front_window() -> Option<(f64, f64, f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn aca_keyboard_front_window(
                x: *mut f64,
                y: *mut f64,
                w: *mut f64,
                h: *mut f64,
            ) -> bool;
        }
        let (mut x, mut y, mut w, mut h) = (0., 0., 0., 0.);
        unsafe { aca_keyboard_front_window(&mut x, &mut y, &mut w, &mut h) }.then_some((x, y, w, h))
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Every screen as (display ID, full area, usable area) in global display
/// coordinates. gpui's display rectangles are local to each screen, so the
/// keyboard's placement asks macOS directly.
pub fn screens() -> Vec<(u64, crate::keyboard_model::Screen)> {
    #[cfg(target_os = "macos")]
    {
        use crate::keyboard_model::{Area, Screen};
        unsafe extern "C" {
            fn aca_keyboard_screens(ids: *mut u32, frames: *mut f64, cap: i32) -> i32;
        }
        let mut ids = [0u32; 16];
        let mut frames = [0f64; 16 * 8];
        let n = unsafe { aca_keyboard_screens(ids.as_mut_ptr(), frames.as_mut_ptr(), 16) };
        let area = |f: &[f64]| Area {
            x: f[0] as f32,
            y: f[1] as f32,
            w: f[2] as f32,
            h: f[3] as f32,
        };
        (0..n.clamp(0, 16) as usize)
            .map(|i| {
                let f = &frames[i * 8..i * 8 + 8];
                (
                    u64::from(ids[i]),
                    Screen {
                        full: area(&f[..4]),
                        usable: area(&f[4..]),
                    },
                )
            })
            .collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![]
    }
}

/// A panel's frame as (x, y, width, height) in global display coordinates.
pub fn panel_frame(title: &str) -> Option<(f64, f64, f64, f64)> {
    let title = CString::new(title).ok()?;
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn aca_keyboard_panel_frame(
                title: *const std::ffi::c_char,
                x: *mut f64,
                y: *mut f64,
                w: *mut f64,
                h: *mut f64,
            ) -> bool;
        }
        let (mut x, mut y, mut w, mut h) = (0., 0., 0., 0.);
        unsafe { aca_keyboard_panel_frame(title.as_ptr(), &mut x, &mut y, &mut w, &mut h) }
            .then_some((x, y, w, h))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = title;
        None
    }
}

pub fn move_panel(title: &str, x: f64, y: f64) {
    let Ok(title) = CString::new(title) else {
        return;
    };
    #[cfg(target_os = "macos")]
    unsafe {
        unsafe extern "C" {
            fn aca_keyboard_panel_move(title: *const std::ffi::c_char, x: f64, y: f64);
        }
        aca_keyboard_panel_move(title.as_ptr(), x, y);
    }
}

/// QA bundles require an embedded isolated root even when LaunchServices relaunches them.
pub fn qa_data_root() -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(target_os = "macos")]
    unsafe {
        unsafe extern "C" {
            fn aca_keyboard_qa_data_root() -> *const std::ffi::c_char;
        }
        let raw = aca_keyboard_qa_data_root();
        if !raw.is_null() {
            let root = std::ffi::CStr::from_ptr(raw)
                .to_str()
                .map_err(|_| "Invalid QA data root")?;
            if root.is_empty() || !root.starts_with("/private/tmp/aca-qa-") {
                return Err(
                    "QA bundle has no isolated data root. Refusing to open user configuration."
                        .into(),
                );
            }
            return Ok(Some(root.into()));
        }
    }
    Ok(None)
}

/// A physical key the open keyboard handles itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicalKey {
    Up,
    Down,
    Left,
    Right,
    Select,
    Close,
}
impl PhysicalKey {
    fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            126 => Self::Up,
            125 => Self::Down,
            123 => Self::Left,
            124 => Self::Right,
            36 | 76 => Self::Select,
            53 => Self::Close,
            _ => return None,
        })
    }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn aca_keyboard_track_apps();
    fn aca_keyboard_activate_previous() -> bool;
    fn aca_keyboard_capture_keys(on: bool) -> bool;
    fn aca_keyboard_next_key() -> i32;
    fn aca_keyboard_take_outside_click() -> bool;
    fn aca_keyboard_self_active() -> bool;
}

/// Start remembering the last app other than ACA. Call once at launch.
pub fn track_apps() {
    #[cfg(target_os = "macos")]
    unsafe {
        aca_keyboard_track_apps()
    }
}
/// Bring the app used before ACA back to the front.
pub fn activate_previous_app() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        aca_keyboard_activate_previous()
    }
    #[cfg(not(target_os = "macos"))]
    false
}
/// While on, the physical arrows, Return/Enter and Esc go to ACA's keyboard
/// and clicks in other apps are noted. False if macOS refused the event tap.
pub fn capture_keys(on: bool) -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        aca_keyboard_capture_keys(on)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        false
    }
}
pub fn next_key() -> Option<PhysicalKey> {
    #[cfg(target_os = "macos")]
    loop {
        let code = unsafe { aca_keyboard_next_key() };
        if code < 0 {
            return None;
        }
        if let Some(key) = PhysicalKey::from_code(code) {
            return Some(key);
        }
    }
    #[cfg(not(target_os = "macos"))]
    None
}
pub fn take_outside_click() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        aca_keyboard_take_outside_click()
    }
    #[cfg(not(target_os = "macos"))]
    false
}
/// ACA itself is the active app (its window is in front).
pub fn aca_in_front() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        aca_keyboard_self_active()
    }
    #[cfg(not(target_os = "macos"))]
    false
}
