use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardAction {
    Toggle,
    Up,
    Down,
    Left,
    Right,
    Select,
    Delete,
}
impl KeyboardAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Toggle => "Toggle keyboard",
            Self::Up => "Keyboard up",
            Self::Down => "Keyboard down",
            Self::Left => "Keyboard left",
            Self::Right => "Keyboard right",
            Self::Select => "Select keyboard key",
            Self::Delete => "Delete character",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLayout {
    #[default]
    Qwerty,
    Alphabetical,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLanguage {
    #[default]
    English,
    Spanish,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardPosition {
    pub x: f32,
    pub y: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardPreferences {
    pub layout: KeyboardLayout,
    pub language: KeyboardLanguage,
    pub scale: f32,
    pub opacity: f32,
    pub position: Option<KeyboardPosition>,
}
impl Default for KeyboardPreferences {
    fn default() -> Self {
        Self {
            layout: KeyboardLayout::Qwerty,
            language: KeyboardLanguage::English,
            scale: 1.0,
            opacity: 0.95,
            position: None,
        }
    }
}
impl KeyboardPreferences {
    pub fn validate(&self) -> Result<(), String> {
        if !self.scale.is_finite() || !(0.7..=1.5).contains(&self.scale) {
            return Err("Keyboard scale must be between 0.7 and 1.5".into());
        }
        if !self.opacity.is_finite() || !(0.4..=1.0).contains(&self.opacity) {
            return Err("Keyboard opacity must be between 0.4 and 1.0".into());
        }
        if self.position.is_some_and(|p| {
            !p.x.is_finite() || !p.y.is_finite() || p.x.abs() > 100_000.0 || p.y.abs() > 100_000.0
        }) {
            return Err("Keyboard position must have finite coordinates within ±100000".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Space,
    Backspace,
    Return,
    Tab,
    Shift,
}
pub fn keys(preferences: &KeyboardPreferences) -> Vec<Vec<Key>> {
    let spanish = preferences.language == KeyboardLanguage::Spanish;
    let letters: &[&str] = match (preferences.layout, spanish) {
        (KeyboardLayout::Qwerty, false) => &["qwertyuiop", "asdfghjkl", "zxcvbnm"],
        (KeyboardLayout::Qwerty, true) => &["qwertyuiop", "asdfghjklñ", "zxcvbnm", "áéíóúü"],
        (KeyboardLayout::Alphabetical, false) => &["abcdefghi", "jklmnopqr", "stuvwxyz"],
        (KeyboardLayout::Alphabetical, true) => &["abcdefghi", "jklmnñopq", "rstuvwxyz", "áéíóúü"],
    };
    let mut rows: Vec<_> = letters
        .iter()
        .map(|row| row.chars().map(Key::Letter).collect())
        .collect();
    rows.push(vec![
        Key::Shift,
        Key::Tab,
        Key::Space,
        Key::Backspace,
        Key::Return,
    ]);
    rows
}

/// A rectangle in global display coordinates (top-left origin, y down), the
/// space macOS uses for displays, windows and the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn overlap(&self, other: &Area) -> f32 {
        let w = (self.x + self.w).min(other.x + other.w) - self.x.max(other.x);
        let h = (self.y + self.h).min(other.y + other.h) - self.y.max(other.y);
        w.max(0.) * h.max(0.)
    }
}

/// A screen: its full area, used to decide where things are, and its usable
/// area without the menu bar and Dock, where the keyboard may go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub full: Area,
    pub usable: Area,
}

/// The screen for the keyboard: the one holding most of the focused window;
/// without one, the screen under the pointer; otherwise the first screen.
pub fn keyboard_screen(
    screens: &[Screen],
    window: Option<Area>,
    pointer: Option<(f32, f32)>,
) -> Option<usize> {
    let by_window = window.and_then(|window| {
        screens
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.full.overlap(&window)))
            .filter(|&(_, area)| area > 0.)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    });
    by_window
        .or_else(|| pointer.and_then(|p| screens.iter().position(|s| s.full.contains(p))))
        // The primary screen holds the origin of global coordinates.
        .or_else(|| screens.iter().position(|s| s.full.contains((0., 0.))))
        .or((!screens.is_empty()).then_some(0))
}

/// Where the keyboard's top-left corner goes on `screen`. A position the
/// person dragged to keeps its place relative to the screen it was on, so
/// "bottom right" stays bottom right on another screen. Without one, or if
/// that screen is gone, it is centered. It always fits inside the usable area.
pub fn keyboard_origin(
    screens: &[Screen],
    screen: Screen,
    saved: Option<KeyboardPosition>,
    (w, h): (f32, f32),
) -> (f32, f32) {
    let to = screen.usable;
    // How far along the free space, 0 = left/top edge, 1 = right/bottom edge.
    let fraction = |at: f32, start: f32, len: f32, size: f32| {
        if len > size {
            ((at - start) / (len - size)).clamp(0., 1.)
        } else {
            0.5
        }
    };
    let (fx, fy) = saved
        .and_then(|p| {
            screens
                .iter()
                .find(|s| s.full.contains((p.x, p.y)))
                .map(|from| {
                    let from = from.usable;
                    (
                        fraction(p.x, from.x, from.w, w),
                        fraction(p.y, from.y, from.h, h),
                    )
                })
        })
        .unwrap_or((0.5, 0.5));
    let place = |start: f32, len: f32, size: f32, f: f32| {
        if len > size {
            start + f * (len - size)
        } else {
            start
        }
    };
    (place(to.x, to.w, w, fx), place(to.y, to.h, h, fy))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_contain_each_language_character_once_and_all_controls() {
        for layout in [KeyboardLayout::Qwerty, KeyboardLayout::Alphabetical] {
            for language in [KeyboardLanguage::English, KeyboardLanguage::Spanish] {
                let preferences = KeyboardPreferences {
                    layout,
                    language,
                    ..Default::default()
                };
                let keys: Vec<_> = keys(&preferences).into_iter().flatten().collect();
                let letters: std::collections::BTreeSet<_> = keys
                    .iter()
                    .filter_map(|key| match key {
                        Key::Letter(c) => Some(*c),
                        _ => None,
                    })
                    .collect();
                let expected: std::collections::BTreeSet<_> =
                    if language == KeyboardLanguage::Spanish {
                        "abcdefghijklmnopqrstuvwxyzñáéíóúü"
                    } else {
                        "abcdefghijklmnopqrstuvwxyz"
                    }
                    .chars()
                    .collect();
                assert_eq!(letters, expected);
                assert_eq!(keys.len(), letters.len() + 5);
                for control in [
                    Key::Space,
                    Key::Backspace,
                    Key::Return,
                    Key::Tab,
                    Key::Shift,
                ] {
                    assert!(keys.contains(&control));
                }
            }
        }
    }
    #[test]
    fn preferences_reject_nonfinite_and_out_of_bounds_values() {
        for scale in [f32::NAN, f32::INFINITY, 0.69, 1.51] {
            assert!(
                KeyboardPreferences {
                    scale,
                    ..Default::default()
                }
                .validate()
                .is_err()
            );
        }
        for opacity in [f32::NAN, f32::NEG_INFINITY, 0.39, 1.01] {
            assert!(
                KeyboardPreferences {
                    opacity,
                    ..Default::default()
                }
                .validate()
                .is_err()
            );
        }
        for x in [f32::NAN, f32::INFINITY, 100_001.0, -100_001.0] {
            assert!(
                KeyboardPreferences {
                    position: Some(KeyboardPosition { x, y: 0.0 }),
                    ..Default::default()
                }
                .validate()
                .is_err()
            );
        }
        assert!(KeyboardPreferences::default().validate().is_ok());
    }

    fn screen(x: f32, y: f32, w: f32, h: f32) -> Screen {
        // A 25 pt menu bar at the top, like macOS.
        Screen {
            full: Area { x, y, w, h },
            usable: Area {
                x,
                y: y + 25.,
                w,
                h: h - 25.,
            },
        }
    }
    fn two_screens() -> Vec<Screen> {
        // A 1440x900 laptop and a 2560x1440 display to its right.
        vec![
            screen(0., 0., 1440., 900.),
            screen(1440., -200., 2560., 1440.),
        ]
    }

    #[test]
    fn the_keyboard_follows_the_focused_window() {
        let screens = two_screens();
        let on_display = Area {
            x: 2000.,
            y: 100.,
            w: 800.,
            h: 600.,
        };
        assert_eq!(
            keyboard_screen(&screens, Some(on_display), Some((10., 10.))),
            Some(1)
        );
        // A window across both screens belongs to the one with more of it.
        let across = Area {
            x: 1000.,
            y: 100.,
            w: 1000.,
            h: 500.,
        };
        assert_eq!(keyboard_screen(&screens, Some(across), None), Some(1));
        let mostly_laptop = Area {
            x: 600.,
            y: 100.,
            w: 1000.,
            h: 500.,
        };
        assert_eq!(
            keyboard_screen(&screens, Some(mostly_laptop), None),
            Some(0)
        );
    }

    #[test]
    fn without_a_focused_window_the_pointer_decides() {
        let screens = two_screens();
        assert_eq!(
            keyboard_screen(&screens, None, Some((3000., 500.))),
            Some(1)
        );
        assert_eq!(keyboard_screen(&screens, None, Some((20., 20.))), Some(0));
        // A window off every screen does not count; the pointer still does.
        let off = Area {
            x: -5000.,
            y: 0.,
            w: 100.,
            h: 100.,
        };
        assert_eq!(
            keyboard_screen(&screens, Some(off), Some((3000., 0.))),
            Some(1)
        );
        assert_eq!(keyboard_screen(&screens, None, None), Some(0));
        // Without window or pointer, the primary screen (holding the global
        // origin) wins even when macOS lists another screen first.
        let reversed = vec![screens[1], screens[0]];
        assert_eq!(keyboard_screen(&reversed, None, None), Some(1));
        assert_eq!(keyboard_screen(&[], None, Some((0., 0.))), None);
    }

    #[test]
    fn an_unmoved_keyboard_is_centered_on_the_chosen_screen() {
        let screens = two_screens();
        let (x, y) = keyboard_origin(&screens, screens[1], None, (640., 300.));
        assert_eq!(
            (x, y),
            (1440. + (2560. - 640.) / 2., -175. + (1415. - 300.) / 2.)
        );
    }

    #[test]
    fn a_dragged_keyboard_keeps_its_relative_place_on_another_screen() {
        let screens = two_screens();
        let size = (640., 300.);
        // Dragged to the bottom-right corner of the laptop...
        let corner = KeyboardPosition {
            x: 1440. - 640.,
            y: 900. - 300.,
        };
        let (x, y) = keyboard_origin(&screens, screens[1], Some(corner), size);
        // ...it opens in the bottom-right corner of the display.
        assert_eq!((x, y), (4000. - 640., 1240. - 300.));
        // And comes back to the same place on the laptop.
        assert_eq!(
            keyboard_origin(&screens, screens[0], Some(corner), size),
            (800., 600.)
        );
    }

    #[test]
    fn the_keyboard_never_ends_up_off_screen() {
        let screens = two_screens();
        let size = (640., 300.);
        // Saved on a display that is no longer connected: centered instead.
        let gone = KeyboardPosition { x: -3000., y: 50. };
        let (x, y) = keyboard_origin(&screens, screens[0], Some(gone), size);
        assert_eq!((x, y), ((1440. - 640.) / 2., 25. + (875. - 300.) / 2.));
        // Saved partly past an edge: clamped inside.
        let past = KeyboardPosition { x: 1430., y: 899. };
        let (x, y) = keyboard_origin(&screens, screens[1], Some(past), size);
        let usable = screens[1].usable;
        assert!(x >= usable.x && x + 640. <= usable.x + usable.w);
        assert!(y >= usable.y && y + 300. <= usable.y + usable.h);
        // A screen smaller than the keyboard pins it to the top-left.
        let tiny = screen(0., 0., 500., 200.);
        assert_eq!(keyboard_origin(&[tiny], tiny, None, size), (0., 25.));
    }
}
