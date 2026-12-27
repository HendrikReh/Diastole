//! Which key and which controller button does what, and what they are called.

use bevy::prelude::*;

pub const ACTIONS: [&str; 8] = ["UP", "DOWN", "LEFT", "RIGHT", "FIRE", "BOMB", "HOLD BREATH", "SHIELD"];
/// Places in `ACTIONS` and in `Keys`.
pub const UP: usize = 0;
pub const DOWN: usize = 1;
pub const LEFT: usize = 2;
pub const RIGHT: usize = 3;
pub const FIRE: usize = 4;
pub const BOMB: usize = 5;
pub const BREATH: usize = 6;
pub const SHIELD: usize = 7;
/// The controller flies with the stick, so only the last four actions have a button.
pub const PAD_ACTIONS: usize = 4;

/// Ready-made layouts for the controller: a name, the buttons for fire, bomb, breath and shield, and what it is like.
/// The first one is the usual one.
pub const LAYOUTS: [(&str, Pad, &str); 4] = {
    use GamepadButton::*;
    [
        ("CLASSIC", [South, RightTrigger, LeftTrigger, LeftTrigger2], "The thumb fires, the fingers do the rest."),
        ("TRIGGERS", [RightTrigger2, RightTrigger, LeftTrigger2, LeftTrigger], "Fire on the right trigger, breath on the left."),
        ("ONE THUMB", [South, North, West, East], "Everything under your right thumb."),
        ("LEFT-HANDED", [LeftTrigger2, LeftTrigger, RightTrigger2, RightTrigger], "The left hand fires while you fly with the right stick."),
    ]
};

/// A key by its place on the keyboard, and the letter printed on it if that is known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bind {
    pub code: KeyCode,
    pub mark: Option<char>,
}

pub type Keys = [Bind; ACTIONS.len()];
pub type Pad = [GamepadButton; PAD_ACTIONS];

/// Keys that may be assigned. Arrows, Enter, Escape, Tab, Backspace, M and F2 always keep
/// their meaning, so nobody can lock themselves out.
#[rustfmt::skip]
pub const KEYS: [KeyCode; 65] = {
    use KeyCode::*;
    [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU,
        KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Space,
        ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight, Comma, Period, Slash, Semicolon, Quote, BracketLeft,
        BracketRight, Minus, Equal, Backquote, Backslash, IntlBackslash, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5,
        Numpad6, Numpad7, Numpad8, Numpad9, NumpadAdd,
    ]
};

/// Assignable buttons with their name in the settings file, on a PlayStation controller
/// and on others. Options and the D-pad keep their meaning.
const BUTTONS: [(GamepadButton, &str, &str, &str); 11] = [
    (GamepadButton::South, "south", "CROSS", "A"),
    (GamepadButton::East, "east", "CIRCLE", "B"),
    (GamepadButton::West, "west", "SQUARE", "X"),
    (GamepadButton::North, "north", "TRIANGLE", "Y"),
    (GamepadButton::LeftTrigger, "l1", "L1", "LB"),
    (GamepadButton::RightTrigger, "r1", "R1", "RB"),
    (GamepadButton::LeftTrigger2, "l2", "L2", "LT"),
    (GamepadButton::RightTrigger2, "r2", "R2", "RT"),
    (GamepadButton::LeftThumb, "l3", "L3", "LEFT STICK"),
    (GamepadButton::RightThumb, "r3", "R3", "RIGHT STICK"),
    (GamepadButton::Select, "select", "CREATE", "VIEW"),
];

const SONY: u16 = 0x054c;

impl Bind {
    pub const fn new(code: KeyCode) -> Self {
        Self { code, mark: None }
    }

    pub fn name(&self) -> String {
        if let Some(c) = self.mark {
            return c.to_uppercase().collect();
        }
        let id = format!("{:?}", self.code);
        for side in ["Left", "Right"] {
            if let Some(key) = id.strip_suffix(side).filter(|k| *k != "Bracket") {
                return format!("{side} {key}").to_uppercase();
            }
        }
        let id = id.trim_start_matches("Key").trim_start_matches("Digit");
        // NumpadAdd becomes NUMPAD ADD.
        let mut out = String::new();
        for (i, c) in id.chars().enumerate() {
            if i > 0 && (c.is_uppercase() || c.is_ascii_digit()) {
                out.push(' ');
            }
            out.extend(c.to_uppercase());
        }
        out
    }

    pub fn write(&self) -> String {
        self.mark.map_or(format!("{:?}", self.code), |c| format!("{:?} {c}", self.code))
    }

    pub fn read(s: &str) -> Option<Self> {
        let (id, mark) = s.split_once(' ').map_or((s, None), |(id, m)| (id, m.trim().chars().next()));
        KEYS.iter().find(|k| format!("{k:?}") == id).map(|k| Self { code: *k, mark })
    }
}

pub fn assignable(code: KeyCode) -> bool {
    KEYS.contains(&code)
}

pub const fn default_keys() -> Keys {
    use KeyCode::*;
    [Bind::new(KeyW), Bind::new(KeyS), Bind::new(KeyA), Bind::new(KeyD), Bind::new(Space), Bind::new(KeyB), Bind::new(ShiftLeft), Bind::new(KeyE)]
}

pub const fn default_pad() -> Pad {
    LAYOUTS[0].1
}

/// Gives `new` to one action. An action that had it before gets the old one in return,
/// so that nothing is ever left without a key.
pub fn assign<T: Copy, const N: usize>(all: &mut [T; N], action: usize, new: T, same: impl Fn(&T, &T) -> bool) {
    let old = all[action];
    if let Some(other) = all.iter().position(|b| same(b, &new)) {
        all[other] = old;
    }
    all[action] = new;
}

pub fn button_name(b: GamepadButton, sony: bool) -> &'static str {
    BUTTONS.iter().find(|x| x.0 == b).map_or("?", |x| if sony { x.2 } else { x.3 })
}

pub fn write_button(b: GamepadButton) -> &'static str {
    BUTTONS.iter().find(|x| x.0 == b).map_or("", |x| x.1)
}

pub fn read_button(s: &str) -> Option<GamepadButton> {
    BUTTONS.iter().find(|x| x.1 == s).map(|x| x.0)
}

/// PlayStation names, unless the only controllers around are from someone else.
pub fn sony<'a>(mut pads: impl Iterator<Item = &'a Gamepad>) -> bool {
    pads.all(|p| p.vendor_id() == Some(SONY))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_readable_names() {
        let name = |c| Bind::new(c).name();
        assert_eq!(name(KeyCode::KeyW), "W");
        assert_eq!(name(KeyCode::ShiftLeft), "LEFT SHIFT");
        assert_eq!(name(KeyCode::BracketLeft), "BRACKET LEFT");
        assert_eq!(name(KeyCode::Numpad4), "NUMPAD 4");
        assert_eq!(name(KeyCode::Digit7), "7");
        // On a German keyboard this key says Z.
        assert_eq!(Bind { code: KeyCode::KeyY, mark: Some('z') }.name(), "Z");
    }

    #[test]
    fn everything_assignable_can_be_saved() {
        for code in KEYS {
            for mark in [None, Some('ö')] {
                let b = Bind { code, mark };
                assert_eq!(Bind::read(&b.write()), Some(b));
            }
        }
        for (b, ..) in BUTTONS {
            assert_eq!(read_button(write_button(b)), Some(b));
        }
    }

    #[test]
    fn every_layout_can_be_flown() {
        for (i, (name, pad, _)) in LAYOUTS.iter().enumerate() {
            for (n, b) in pad.iter().enumerate() {
                assert!(!pad[..n].contains(b), "{name} uses {b:?} twice");
                assert_ne!(button_name(*b, true), "?", "{name}: {b:?} has no name");
            }
            assert!(LAYOUTS[..i].iter().all(|l| l.1 != *pad), "{name} is there twice");
        }
    }

    #[test]
    fn menu_keys_stay_free() {
        use KeyCode::*;
        for k in [ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Enter, Escape, Tab, Backspace, KeyM, F2] {
            assert!(!assignable(k), "{k:?}");
        }
        assert!(default_keys().iter().all(|b| assignable(b.code)));
    }

    #[test]
    fn a_taken_key_changes_places() {
        let mut keys = default_keys();
        assign(&mut keys, BOMB, Bind::new(KeyCode::Space), |a, b| a.code == b.code);
        assert_eq!((keys[BOMB].code, keys[FIRE].code), (KeyCode::Space, KeyCode::KeyB));
        assign(&mut keys, BOMB, Bind::new(KeyCode::Space), |a, b| a.code == b.code);
        assert_eq!((keys[BOMB].code, keys[FIRE].code), (KeyCode::Space, KeyCode::KeyB), "again changes nothing");
        let mut pad = default_pad();
        assign(&mut pad, 0, GamepadButton::RightTrigger2, |a, b| a == b);
        assert_eq!(pad, [GamepadButton::RightTrigger2, GamepadButton::RightTrigger, GamepadButton::LeftTrigger, GamepadButton::LeftTrigger2]);
    }
}
