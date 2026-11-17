//! Gamepads → GBA-style buttons (PLAN.md M10).
//!
//! Every backend first reports the pad in the W3C "standard gamepad" layout
//! (an Xbox-style pad: bit N = standard button N, plus four bits for the left
//! stick), and `to_buttons` turns that into game buttons. So the mapping is
//! written once:
//!
//! | Pad | Game |
//! |---|---|
//! | D-pad or left stick | D-pad |
//! | A (bottom face button) | A |
//! | B (right face button) or X (left) | B |
//! | Start / Menu | Start |
//! | Back / View | Select |
//! | LB / RB | L / R |
//!
//! Backends (see docs/DECISIONS.md D-032):
//! - Linux: reads the kernel's joystick devices (`/dev/input/js*`) directly.
//! - Windows and macOS: the `gilrs` crate.
//! - Browser: the Gamepad API, through `web/gamepad.js`.

use game_core::Buttons;

/// Standard-layout bits.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // the browser does this part in JS
pub mod std_pad {
    pub const SOUTH: u32 = 1 << 0;
    pub const EAST: u32 = 1 << 1;
    pub const WEST: u32 = 1 << 2;
    pub const NORTH: u32 = 1 << 3;
    pub const LB: u32 = 1 << 4;
    pub const RB: u32 = 1 << 5;
    pub const BACK: u32 = 1 << 8;
    pub const START: u32 = 1 << 9;
    pub const UP: u32 = 1 << 12;
    pub const DOWN: u32 = 1 << 13;
    pub const LEFT: u32 = 1 << 14;
    pub const RIGHT: u32 = 1 << 15;
    pub const STICK_UP: u32 = 1 << 20;
    pub const STICK_DOWN: u32 = 1 << 21;
    pub const STICK_LEFT: u32 = 1 << 22;
    pub const STICK_RIGHT: u32 = 1 << 23;
}

/// How far a stick must be pushed (out of ±32767) to count as a direction.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // the browser does this part in JS
pub const STICK_THRESHOLD: i32 = 16384;

/// Standard-layout bits → game buttons.
pub fn to_buttons(pad: u32) -> Buttons {
    use std_pad::*;
    const MAP: [(u32, Buttons); 11] = [
        (SOUTH, Buttons::A),
        (EAST, Buttons::B),
        (WEST, Buttons::B),
        (START, Buttons::START),
        (BACK, Buttons::SELECT),
        (LB, Buttons::L),
        (RB, Buttons::R),
        (UP | STICK_UP, Buttons::UP),
        (DOWN | STICK_DOWN, Buttons::DOWN),
        (LEFT | STICK_LEFT, Buttons::LEFT),
        (RIGHT | STICK_RIGHT, Buttons::RIGHT),
    ];
    MAP.iter().filter(|(bits, _)| pad & bits != 0).fold(Buttons::NONE, |acc, (_, b)| acc | *b)
}

/// Stick position → direction bits.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // the browser does this part in JS
pub fn stick_bits(x: i32, y_down: i32) -> u32 {
    use std_pad::*;
    let mut bits = 0;
    if x <= -STICK_THRESHOLD {
        bits |= STICK_LEFT;
    }
    if x >= STICK_THRESHOLD {
        bits |= STICK_RIGHT;
    }
    if y_down <= -STICK_THRESHOLD {
        bits |= STICK_UP;
    }
    if y_down >= STICK_THRESHOLD {
        bits |= STICK_DOWN;
    }
    bits
}

/// All connected pads, polled once per displayed frame.
pub struct Gamepads {
    imp: imp::Pads,
}

impl Gamepads {
    pub fn new() -> Gamepads {
        Gamepads { imp: imp::Pads::new() }
    }

    /// Buttons held on any pad.
    pub fn read(&mut self) -> Buttons {
        to_buttons(self.imp.poll())
    }

    /// Whether at least one pad is connected (shown in the options screen).
    pub fn connected(&self) -> bool {
        self.imp.connected()
    }
}

// ---------------------------------------------------------------- Linux ---

/// Linux joystick API (`linux/joystick.h`): each read gives 8-byte events
/// `{ time: u32, value: i16, type: u8, number: u8 }`. Right after opening,
/// the driver sends one "init" event per button and axis with its current
/// state, which also tells us how many axes the device has: mice and other
/// non-pads show up as joysticks too, but have no axes, so they are ignored.
#[cfg(target_os = "linux")]
pub mod joydev {
    use super::{std_pad, stick_bits};

    const JS_EVENT_BUTTON: u8 = 0x01;
    const JS_EVENT_AXIS: u8 = 0x02;
    const JS_EVENT_INIT: u8 = 0x80;

    /// State of one joystick device.
    #[derive(Default, Clone, Debug)]
    pub struct State {
        pub buttons: u32,
        pub axes: [i16; 8],
        /// Number of axes announced by the init events.
        pub axis_count: u8,
    }

    impl State {
        /// Apply one 8-byte event.
        pub fn apply(&mut self, ev: [u8; 8]) {
            let value = i16::from_le_bytes([ev[4], ev[5]]);
            let (kind, n) = (ev[6], ev[7]);
            if kind & JS_EVENT_BUTTON != 0 && n < 32 {
                if value != 0 {
                    self.buttons |= 1 << n;
                } else {
                    self.buttons &= !(1 << n);
                }
            }
            if kind & JS_EVENT_AXIS != 0 {
                if kind & JS_EVENT_INIT != 0 {
                    self.axis_count = self.axis_count.max(n + 1);
                }
                if let Some(a) = self.axes.get_mut(usize::from(n)) {
                    *a = value;
                }
            }
        }

        /// Is this a gamepad (not a mouse pretending to be a joystick)?
        pub fn is_pad(&self) -> bool {
            self.axis_count >= 2
        }

        /// Standard-layout bits, assuming the kernel's Xbox-pad (`xpad`)
        /// layout that most pads use: buttons A B X Y LB RB Back Start;
        /// axes 0/1 left stick, 6/7 d-pad.
        pub fn std_bits(&self) -> u32 {
            use std_pad::*;
            const BUTTONS: [u32; 8] = [SOUTH, EAST, WEST, NORTH, LB, RB, BACK, START];
            let mut bits = 0;
            for (i, b) in BUTTONS.iter().enumerate() {
                if self.buttons & (1 << i) != 0 {
                    bits |= b;
                }
            }
            let ax = |i: usize| i32::from(self.axes[i]);
            bits |= stick_bits(ax(0), ax(1));
            // The d-pad hat, as axes 6 and 7 (-32767 / 0 / 32767).
            let hat = stick_bits(ax(6), ax(7));
            if hat & STICK_UP != 0 {
                bits |= UP;
            }
            if hat & STICK_DOWN != 0 {
                bits |= DOWN;
            }
            if hat & STICK_LEFT != 0 {
                bits |= LEFT;
            }
            if hat & STICK_RIGHT != 0 {
                bits |= RIGHT;
            }
            bits
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::joydev::State;
    use std::fs::File;
    use std::io::{ErrorKind, Read};
    use std::os::unix::fs::OpenOptionsExt;

    /// `O_NONBLOCK` from `fcntl.h`: reads return "would block" instead of
    /// waiting when there are no new events.
    const O_NONBLOCK: i32 = 0o4000;
    /// Look for newly plugged-in pads about twice a second.
    const RESCAN_FRAMES: u32 = 30;

    struct Device {
        index: u8,
        file: File,
        state: State,
    }

    pub struct Pads {
        devices: Vec<Device>,
        frames: u32,
    }

    impl Pads {
        pub fn new() -> Pads {
            let mut pads = Pads { devices: Vec::new(), frames: 0 };
            pads.rescan();
            pads
        }

        fn rescan(&mut self) {
            for index in 0..8u8 {
                if self.devices.iter().any(|d| d.index == index) {
                    continue;
                }
                let path = format!("/dev/input/js{index}");
                if let Ok(file) =
                    std::fs::OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path)
                {
                    self.devices.push(Device { index, file, state: State::default() });
                }
            }
        }

        pub fn poll(&mut self) -> u32 {
            self.frames += 1;
            if self.frames.is_multiple_of(RESCAN_FRAMES) {
                self.rescan();
            }
            let mut bits = 0;
            self.devices.retain_mut(|d| {
                let mut ev = [0u8; 8];
                loop {
                    match d.file.read(&mut ev) {
                        Ok(8) => d.state.apply(ev),
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        // Unplugged (or a short read): forget the device.
                        _ => return false,
                    }
                }
                if d.state.is_pad() {
                    bits |= d.state.std_bits();
                }
                true
            });
            bits
        }

        pub fn connected(&self) -> bool {
            self.devices.iter().any(|d| d.state.is_pad())
        }
    }
}

// ------------------------------------------------------ Windows / macOS ---

#[cfg(any(windows, target_os = "macos"))]
mod imp {
    use super::{std_pad::*, stick_bits};
    use gilrs::{Axis, Button, Gilrs};

    pub struct Pads {
        /// `None` if the platform's gamepad service couldn't start.
        gilrs: Option<Gilrs>,
    }

    impl Pads {
        pub fn new() -> Pads {
            Pads { gilrs: Gilrs::new().ok() }
        }

        pub fn poll(&mut self) -> u32 {
            let Some(g) = &mut self.gilrs else { return 0 };
            // Events must be drained for gilrs to update its state.
            while g.next_event().is_some() {}
            let mut bits = 0;
            for (_, pad) in g.gamepads() {
                for (button, bit) in [
                    (Button::South, SOUTH),
                    (Button::East, EAST),
                    (Button::West, WEST),
                    (Button::North, NORTH),
                    (Button::LeftTrigger, LB),
                    (Button::RightTrigger, RB),
                    (Button::Select, BACK),
                    (Button::Start, START),
                    (Button::DPadUp, UP),
                    (Button::DPadDown, DOWN),
                    (Button::DPadLeft, LEFT),
                    (Button::DPadRight, RIGHT),
                ] {
                    if pad.is_pressed(button) {
                        bits |= bit;
                    }
                }
                // gilrs: -1.0..1.0 with y pointing up.
                let x = (pad.value(Axis::LeftStickX) * 32767.0) as i32;
                let y = (pad.value(Axis::LeftStickY) * -32767.0) as i32;
                bits |= stick_bits(x, y);
            }
            bits
        }

        pub fn connected(&self) -> bool {
            self.gilrs.as_ref().is_some_and(|g| g.gamepads().next().is_some())
        }
    }
}

// -------------------------------------------------------------- Browser ---

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)] // calling the JavaScript function in web/gamepad.js
mod imp {
    unsafe extern "C" {
        /// Standard-layout bits of all pads (web/gamepad.js), or -1 if none.
        fn islet_gamepad_read() -> i32;
    }

    pub struct Pads {
        connected: bool,
    }

    impl Pads {
        pub fn new() -> Pads {
            Pads { connected: false }
        }

        pub fn poll(&mut self) -> u32 {
            // SAFETY: a plain function call with no pointers.
            let v = unsafe { islet_gamepad_read() };
            self.connected = v >= 0;
            v.max(0) as u32
        }

        pub fn connected(&self) -> bool {
            self.connected
        }
    }
}

// Anything else (e.g. BSDs): no gamepads.
#[cfg(not(any(target_os = "linux", windows, target_os = "macos", target_arch = "wasm32")))]
mod imp {
    pub struct Pads;
    impl Pads {
        pub fn new() -> Pads {
            Pads
        }
        pub fn poll(&mut self) -> u32 {
            0
        }
        pub fn connected(&self) -> bool {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_layout_maps_to_game_buttons() {
        use std_pad::*;
        assert_eq!(to_buttons(0), Buttons::NONE);
        assert_eq!(to_buttons(SOUTH | START), Buttons::A | Buttons::START);
        assert_eq!(to_buttons(WEST), Buttons::B);
        assert_eq!(to_buttons(UP | STICK_UP), Buttons::UP);
        assert_eq!(
            to_buttons(STICK_LEFT | BACK | RB),
            Buttons::LEFT | Buttons::SELECT | Buttons::R
        );
    }

    #[test]
    fn stick_needs_a_real_push() {
        assert_eq!(stick_bits(1000, -1000), 0, "dead zone");
        assert_eq!(stick_bits(32767, 0), std_pad::STICK_RIGHT);
        assert_eq!(stick_bits(0, -20000), std_pad::STICK_UP);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn joydev_events() {
        use joydev::State;
        fn ev(value: i16, kind: u8, n: u8) -> [u8; 8] {
            let v = value.to_le_bytes();
            [0, 0, 0, 0, v[0], v[1], kind, n]
        }
        // A mouse: 32 buttons, no axes → not a pad.
        let mut mouse = State::default();
        for n in 0..32 {
            mouse.apply(ev(0, 0x81, n));
        }
        assert!(!mouse.is_pad());

        // An Xbox-style pad: init events, then A and the d-pad.
        let mut pad = State::default();
        for n in 0..11 {
            pad.apply(ev(0, 0x81, n));
        }
        for n in 0..8 {
            pad.apply(ev(0, 0x82, n));
        }
        assert!(pad.is_pad());
        assert_eq!(to_buttons(pad.std_bits()), Buttons::NONE);
        pad.apply(ev(1, 0x01, 0)); // A down
        pad.apply(ev(-32767, 0x02, 7)); // hat up
        pad.apply(ev(30000, 0x02, 0)); // stick right
        assert_eq!(to_buttons(pad.std_bits()), Buttons::A | Buttons::UP | Buttons::RIGHT);
        pad.apply(ev(0, 0x01, 0)); // A up
        pad.apply(ev(1, 0x01, 7)); // Start
        assert_eq!(to_buttons(pad.std_bits()), Buttons::START | Buttons::UP | Buttons::RIGHT);
    }
}
