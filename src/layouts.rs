//! Which picture belongs to which controller, and which drawn button lights up.
//!
//! Box controllers have a button for every direction but send stick positions, so the pressed
//! buttons are worked out from the stick. The values come from the open-source firmware HayBox,
//! which follows the B0XX.

use crate::gate::{Gate, StickSetup};
use crate::model::{DeviceInfo, Family, PadState, Stick, btn};
use crate::smash::{Scale, ScaleChoice};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Auto,
    /// Xbox One and Xbox Series X|S. Also used for every controller that nothing is known about.
    Xbox,
    Xbox360,
    // Earlier versions had only one PlayStation picture.
    #[serde(alias = "PlayStation")]
    DualSense,
    DualShock4,
    SteamDeck,
    SwitchPro,
    XboxElite2,
    DualSenseEdge,
    DualShock3,
    LogitechF310,
    Ultimate2C,
    SteamController,
    SteamController2,
    JoyCons,
    Vader5Pro,
    Sn30Pro,
    Wheel,
    GameCube,
    GcUltimate,
    Fightstick,
    Leverless,
    FlightStick,
    Snes,
    N64,
    Nes,
    MegaDrive,
    Frame1,
    Plateau,
    Cubstraption,
    /// Small designs of thick lines. The first one also stands for those of earlier versions.
    #[serde(
        alias = "Tiles", alias = "Line", alias = "Rings", alias = "Piano", alias = "Honeycomb", alias = "Hands", alias = "Tower",
        alias = "Diamonds", alias = "Radar", alias = "Wings", alias = "Pressed"
    )]
    OutlinePad,
    SolidPad,
    Letters,
    CubeRow,
    CubeBlock,
    Wide64,
    Block64,
    Row64,
    NesIcon,
    SnesIcon,
    Icon64,
    CubeIcon,
    ClassicIcon,
    /// No picture, only the axes.
    Axes,
}

impl Shape {
    /// Everything that can be drawn. Xbox comes first, then the others by the number of people who
    /// use them on a PC. The order follows Valve's figures for Steam as far as they go, which are
    /// Xbox 59%, PlayStation 26% and Steam Deck 10%. The rest is an estimate.
    pub const ALL: [Shape; 42] = [
        Shape::Xbox,
        Shape::Xbox360,
        Shape::DualSense,
        Shape::DualShock4,
        Shape::SteamDeck,
        Shape::SwitchPro,
        Shape::XboxElite2,
        Shape::DualSenseEdge,
        Shape::DualShock3,
        Shape::LogitechF310,
        Shape::Ultimate2C,
        Shape::SteamController,
        Shape::SteamController2,
        Shape::JoyCons,
        Shape::Vader5Pro,
        Shape::Sn30Pro,
        Shape::Wheel,
        Shape::GameCube,
        Shape::GcUltimate,
        Shape::Fightstick,
        Shape::Leverless,
        Shape::FlightStick,
        Shape::Snes,
        Shape::N64,
        Shape::Nes,
        Shape::MegaDrive,
        Shape::Frame1,
        Shape::Plateau,
        Shape::Cubstraption,
        Shape::OutlinePad,
        Shape::SolidPad,
        Shape::Letters,
        Shape::CubeRow,
        Shape::CubeBlock,
        Shape::Wide64,
        Shape::Block64,
        Shape::Row64,
        Shape::NesIcon,
        Shape::SnesIcon,
        Shape::Icon64,
        Shape::CubeIcon,
        Shape::ClassicIcon,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Shape::Auto => "Automatic",
            Shape::Xbox => "Xbox Series / One",
            Shape::Xbox360 => "Xbox 360",
            Shape::DualSense => "PS5 DualSense",
            Shape::DualShock4 => "PS4 DualShock 4",
            Shape::SteamDeck => "Steam Deck",
            Shape::SwitchPro => "Switch Pro Controller",
            Shape::XboxElite2 => "Xbox Elite Series 2",
            Shape::DualSenseEdge => "PS5 DualSense Edge",
            Shape::DualShock3 => "PS2 / PS3 DualShock",
            Shape::LogitechF310 => "Logitech F310 / F710",
            Shape::Ultimate2C => "8BitDo Ultimate 2C",
            Shape::SteamController => "Steam Controller (2015)",
            Shape::SteamController2 => "Steam Controller (2026)",
            Shape::JoyCons => "Joy-Con pair",
            Shape::Vader5Pro => "Flydigi Vader 5 Pro",
            Shape::Sn30Pro => "8BitDo SN30 Pro",
            Shape::Wheel => "Racing wheel",
            Shape::GameCube => "Nintendo GameCube",
            Shape::GcUltimate => "GC Ultimate",
            Shape::Fightstick => "Fightstick",
            Shape::Leverless => "Leverless (Snack Box Micro)",
            Shape::FlightStick => "Flight stick",
            Shape::Snes => "SNES",
            Shape::N64 => "Nintendo 64",
            Shape::Nes => "NES",
            Shape::MegaDrive => "Mega Drive / Genesis",
            Shape::Frame1 => "B0XX / Frame1",
            Shape::Plateau => "Granola Plateau",
            Shape::Cubstraption => "Cubstraption",
            Shape::OutlinePad => "Compact: outline pad",
            Shape::SolidPad => "Compact: solid pad",
            Shape::Letters => "Compact: arrows and letters",
            Shape::CubeRow => "Compact: GameCube, one row",
            Shape::CubeBlock => "Compact: GameCube, block",
            Shape::Wide64 => "Compact: N64, wide",
            Shape::Block64 => "Compact: N64, block",
            Shape::Row64 => "Compact: N64, one row",
            Shape::NesIcon => "Compact: NES in lines",
            Shape::SnesIcon => "Compact: SNES in lines",
            Shape::Icon64 => "Compact: N64 in lines",
            Shape::CubeIcon => "Compact: GameCube in lines",
            Shape::ClassicIcon => "Compact: Classic Controller in lines",
            Shape::Axes => "No picture, list of axes",
        }
    }

    /// Box controllers for Smash, where the meaning of the buttons depends on the game mode.
    pub fn is_box(self) -> bool {
        matches!(self, Shape::Frame1 | Shape::Plateau | Shape::Cubstraption)
    }

    /// Buttons that carry the names of a GameCube controller.
    pub fn has_gamecube_names(self) -> bool {
        self.is_box() || matches!(self.model(), Shape::GameCube | Shape::GcUltimate)
    }

    /// A small design for a corner of the screen.
    pub fn is_compact(self) -> bool {
        use Shape::*;
        self.model() != self || matches!(self, OutlinePad | SolidPad | Letters | ClassicIcon)
    }

    /// The large picture whose buttons a compact design shows.
    pub fn model(self) -> Self {
        match self {
            Shape::CubeRow | Shape::CubeBlock | Shape::CubeIcon => Shape::GameCube,
            Shape::Wide64 | Shape::Block64 | Shape::Row64 | Shape::Icon64 => Shape::N64,
            Shape::NesIcon => Shape::Nes,
            Shape::SnesIcon => Shape::Snes,
            s => s,
        }
    }

    fn is_playstation(self) -> bool {
        matches!(self, Shape::DualSense | Shape::DualSenseEdge | Shape::DualShock4 | Shape::DualShock3)
    }

    /// Four buttons with the letters where Nintendo has them.
    fn has_nintendo_letters(self) -> bool {
        matches!(self, Shape::SwitchPro | Shape::JoyCons | Shape::Sn30Pro | Shape::Snes | Shape::Nes)
    }
}

/// Drawn buttons that no controller reports under a common name. They follow the last number that
/// a real button can have.
pub mod spot {
    pub const C: u8 = 200;
    pub const Z: u8 = 201;
    pub const M1: u8 = 202;
    pub const M2: u8 = 203;
    pub const M3: u8 = 204;
    pub const M4: u8 = 205;
    pub const LM: u8 = 206;
    pub const RM: u8 = 207;
    pub const C_UP: u8 = 210;
    pub const C_DOWN: u8 = 211;
    pub const C_LEFT: u8 = 212;
    pub const C_RIGHT: u8 = 213;
    /// The first button of a box controller. The others follow in the order of [`super::Key`].
    pub const KEY: u8 = 220;
}

/// What the user chose for one controller model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadChoice {
    pub shape: Shape,
    /// The box controller is in its fighting-game mode, where the d-pad moves.
    pub fighting: bool,
    /// Buttons set by hand: drawn button to reported button.
    pub buttons: BTreeMap<u8, u8>,
    /// Gate and deadzone, left and right.
    pub sticks: [StickSetup; 2],
}

impl PadChoice {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Firmware for box controllers uses the USB ID of an old Mad Catz controller.
pub fn is_box_firmware(vid: Option<u16>, pid: Option<u16>, name: &str) -> bool {
    (vid, pid) == (Some(0x0738), Some(0x4726)) && !name.to_lowercase().contains("mad catz")
}

const WHEELS: [(u16, u16); 16] = [
    // Logitech Driving Force GT, G25, G27, G29, G920 and G923.
    (0x046D, 0xC29A), (0x046D, 0xC299), (0x046D, 0xC29B), (0x046D, 0xC24F), (0x046D, 0xC260), (0x046D, 0xC261), (0x046D, 0xC262),
    (0x046D, 0xC266), (0x046D, 0xC267), (0x046D, 0xC26D), (0x046D, 0xC26E),
    // Thrustmaster T300, T150 and TMX.
    (0x044F, 0xB66E), (0x044F, 0xB66F), (0x044F, 0xB66D), (0x044F, 0xB677), (0x044F, 0xB67F),
];

const FLIGHT_STICKS: [(u16, u16); 5] = [
    // Logitech Extreme 3D Pro and Attack 3.
    (0x046D, 0xC215), (0x046D, 0xC214),
    // Thrustmaster T.16000M, T.Flight Hotas X and Warthog.
    (0x044F, 0xB10A), (0x044F, 0xB108), (0x044F, 0x0402),
];

/// The layout that fits a controller without help. An Xbox controller is the default.
pub fn guess(i: &DeviceInfo) -> Shape {
    let name = i.name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let word = |words: &[&str]| name.split(|c: char| !c.is_alphanumeric()).any(|w| words.contains(&w));
    let id = (i.vid.unwrap_or(0), i.pid.unwrap_or(0));
    if has(&["cubstraption"]) {
        Shape::Cubstraption
    } else if has(&["plateau", "granola"]) {
        Shape::Plateau
    } else if i.family == Family::BoxController || has(&["frame1", "b0xx", "haybox", "smash box"]) {
        Shape::Frame1
    } else if has(&["snack box", "snackbox", "hit box", "hitbox", "leverless"]) {
        Shape::Leverless
    } else if has(&["vader 5"]) {
        Shape::Vader5Pro
    } else if has(&["sn30 pro"]) {
        Shape::Sn30Pro
    } else if has(&["ultimate 2"]) || has(&["8bitdo"]) && has(&["ultimate"]) {
        Shape::Ultimate2C
    } else if has(&["gc ultimate"]) || word(&["gcu"]) || i.family == Family::GcUltimate {
        Shape::GcUltimate
    } else if has(&["gamecube"]) || i.family == Family::GameCube {
        Shape::GameCube
    } else if has(&["n64", "nintendo 64"]) {
        Shape::N64
    } else if has(&["snes", "sn30", "super nintendo", "super famicom"]) {
        Shape::Snes
    } else if word(&["nes", "famicom", "n30"]) {
        Shape::Nes
    } else if has(&["mega drive", "megadrive", "sega genesis", "retro-bit gen", "m30"]) {
        Shape::MegaDrive
    } else if i.form == Some("Arcade stick") || has(&["arcade stick", "fight stick", "fightstick"]) {
        Shape::Fightstick
    } else if i.form == Some("Racing wheel") || WHEELS.contains(&id) || has(&["racing wheel", "driving force", "force feedback wheel"]) {
        Shape::Wheel
    } else if i.form == Some("Flight stick") || FLIGHT_STICKS.contains(&id) || has(&["flight stick", "hotas", "extreme 3d"]) {
        Shape::FlightStick
    } else if id.0 == 0x046D && matches!(id.1, 0xC216 | 0xC218 | 0xC219 | 0xC21D | 0xC21E | 0xC21F) || has(&["f310", "f510", "f710"]) {
        Shape::LogitechF310
    } else {
        match i.family {
            Family::Xbox360 => Shape::Xbox360,
            Family::XboxElite => Shape::XboxElite2,
            Family::DualShock3 => Shape::DualShock3,
            Family::DualShock4 => Shape::DualShock4,
            Family::DualSense => Shape::DualSense,
            Family::DualSenseEdge => Shape::DualSenseEdge,
            Family::SwitchPro => Shape::SwitchPro,
            Family::JoyCon => Shape::JoyCons,
            Family::SteamDeck => Shape::SteamDeck,
            Family::SteamController => Shape::SteamController,
            _ => Shape::Xbox,
        }
    }
}

/// Order of the numbered buttons on most USB controllers. There is no rule, so the user can
/// correct it.
const NUMBERED_MANY: [u8; 13] = [
    btn::WEST, btn::SOUTH, btn::EAST, btn::NORTH, btn::L1, btn::R1, btn::L2, btn::R2, btn::SELECT, btn::START, btn::L3,
    btn::R3, btn::GUIDE,
];
const NUMBERED_FEW: [u8; 10] =
    [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::SELECT, btn::START, btn::L3, btn::R3];

/// The order on the Logitech G29 in its PlayStation mode.
const NUMBERED_WHEEL: [u8; 12] = [
    btn::SOUTH, btn::WEST, btn::EAST, btn::NORTH, btn::R1, btn::L1, btn::R2, btn::L2, btn::SELECT, btn::START, btn::R3, btn::L3,
];

/// Drawn button to reported button, for controllers that only number their buttons.
pub fn default_buttons(i: &DeviceInfo, shape: Shape) -> BTreeMap<u8, u8> {
    if i.buttons.contains(&btn::SOUTH) || shape == Shape::FlightStick {
        return BTreeMap::new();
    }
    let numbered = i.buttons.iter().filter(|b| **b >= btn::NUMBERED).count();
    let order: &[u8] = match numbered {
        _ if shape == Shape::Wheel => &NUMBERED_WHEEL,
        11.. => &NUMBERED_MANY,
        _ => &NUMBERED_FEW,
    };
    order.iter().enumerate().map(|(n, b)| (*b, btn::NUMBERED + n as u8)).collect()
}

/// A layout together with everything that decides which of its buttons light up.
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub shape: Shape,
    pub family: Family,
    pub fighting: bool,
    /// The controller has two separate analog triggers.
    pub has_triggers: bool,
    /// The gates of both sticks, as far as they are known without rolling them.
    pub gates: [Gate; 2],
    buttons: BTreeMap<u8, u8>,
    scale: Scale,
    /// Lit up while the user is asked to press this button.
    pub wanted: Option<u8>,
}

impl Pad {
    /// The same buttons with the names of another controller.
    pub fn with_family(&self, family: Family) -> Self {
        Self { family, ..self.clone() }
    }

    pub fn of(i: &DeviceInfo, choice: Option<&PadChoice>) -> Self {
        let choice = choice.cloned().unwrap_or_default();
        let shape = if choice.shape == Shape::Auto { guess(i) } else { choice.shape };
        let mut buttons = default_buttons(i, shape);
        buttons.extend(choice.buttons);
        Self {
            shape,
            family: i.family,
            fighting: choice.fighting,
            has_triggers: i.layout.triggers,
            gates: [0, 1].map(|n| match choice.sticks[n].gate {
                Gate::Auto => Gate::detect(shape, i.family, n == 1, &Default::default()),
                g => g,
            }),
            buttons,
            scale: Scale::of(i, ScaleChoice::Auto),
            wanted: None,
        }
    }

    /// The same buttons under their usual names, for drawings that need nothing else.
    pub fn named(&self, s: &PadState) -> PadState {
        let mut n = s.clone();
        n.buttons = (0..btn::COUNT).fold(0, |m, b| m | u128::from(self.pressed(s, b)) << b);
        n
    }

    /// Translates usual buttons into the ones this controller reports.
    pub fn mask(&self, buttons: &[u8]) -> u128 {
        buttons.iter().map(|b| self.buttons.get(b).copied().unwrap_or(*b)).filter(|b| *b < btn::COUNT).fold(0, |m, b| m | 1 << b)
    }

    /// A picture that belongs to no connected controller.
    pub fn sample(shape: Shape, family: Family) -> Self {
        Self { shape, family, fighting: false, has_triggers: true, gates: [Gate::Circle; 2], buttons: BTreeMap::new(), scale: Scale::Full, wanted: None }
    }

    pub fn pressed(&self, s: &PadState, spot: u8) -> bool {
        self.wanted == Some(spot)
            || match self.buttons.get(&spot) {
                Some(b) => s.pressed(*b),
                None => spot < btn::COUNT && s.pressed(spot),
            }
    }

    /// What a reported button is called on the drawn controller.
    pub fn button_name(&self, button: u8) -> String {
        let spot = self.buttons.iter().find(|b| *b.1 == button).map_or(button, |b| *b.0);
        if spot >= btn::COUNT {
            // Only the picture has a name for these.
            return match self.spots().iter().find(|s| s.0 == spot) {
                Some(s) => s.1.into(),
                None => self.family.button_label(button),
            };
        }
        let usual = |f: Family| if self.family.is_playstation() || self.family.is_nintendo() { f } else { self.family };
        let names = match self.shape.model() {
            Shape::Auto | Shape::Axes | Shape::FlightStick => self.family,
            s if s.is_compact() => self.family,
            Shape::GcUltimate => Family::GcUltimate,
            Shape::DualShock3 => Family::DualShock3,
            Shape::DualShock4 | Shape::Wheel => Family::DualShock4,
            Shape::DualSense | Shape::DualSenseEdge => Family::DualSense,
            Shape::Xbox360 | Shape::LogitechF310 => Family::Xbox360,
            Shape::SteamDeck | Shape::SteamController2 => match spot {
                btn::L1 => return "L1".into(),
                btn::R1 => return "R1".into(),
                btn::L2 => return "L2".into(),
                btn::R2 => return "R2".into(),
                btn::GUIDE => return "Steam".into(),
                btn::TOUCHPAD => return "Left pad".into(),
                _ => Family::XboxSeries,
            },
            Shape::SteamController => match spot {
                btn::GUIDE => return "Steam".into(),
                btn::SELECT => return "Back".into(),
                btn::START => return "Start".into(),
                btn::TOUCHPAD => return "Left pad".into(),
                btn::R3 => return "Right pad".into(),
                btn::PADDLE_LEFT => return "Left grip".into(),
                btn::PADDLE_RIGHT => return "Right grip".into(),
                _ => Family::XboxSeries,
            },
            Shape::Snes | Shape::Nes => match spot {
                btn::SELECT => return "Select".into(),
                btn::START => return "Start".into(),
                _ => Family::SwitchPro,
            },
            Shape::MegaDrive => {
                let own = [
                    (btn::WEST, "A"), (btn::SOUTH, "B"), (btn::EAST, "C"), (btn::L1, "X"), (btn::NORTH, "Y"), (btn::R1, "Z"),
                    (btn::START, "Start"), (btn::SELECT, "Mode"),
                ];
                match own.iter().find(|o| o.0 == spot) {
                    Some(o) => return o.1.into(),
                    None => Family::XboxSeries,
                }
            }
            Shape::N64 => match spot {
                btn::L2 => return "Z".into(),
                btn::L1 => return "L".into(),
                btn::R1 => return "R".into(),
                _ => Family::GameCube,
            },
            s if s.has_gamecube_names() => Family::GameCube,
            s if s.has_nintendo_letters() => Family::SwitchPro,
            _ => usual(Family::XboxSeries),
        };
        // These have the letters of a GameCube controller, wherever the buttons sit.
        if matches!(names, Family::GameCube | Family::GcUltimate)
            && let Some(n) = ['A', 'B', 'X', 'Y'].into_iter().find(|n| gamecube_button(*n, self.family) == spot)
        {
            return n.into();
        }
        names.button_label(spot)
    }

    fn is_set(&self, spot: u8) -> bool {
        self.wanted == Some(spot) || self.buttons.contains_key(&spot)
    }

    /// A C button of the Nintendo 64, which most adapters send as the right stick.
    pub fn c_button(&self, s: &PadState, spot: u8) -> bool {
        if self.is_set(spot) {
            return self.pressed(s, spot);
        }
        match spot {
            spot::C_UP => s.right.y > 0.5,
            spot::C_DOWN => s.right.y < -0.5,
            spot::C_LEFT => s.right.x < -0.5,
            _ => s.right.x > 0.5,
        }
    }

    /// A direction of a controller that has no stick. Some send their d-pad as a stick.
    pub fn direction(&self, s: &PadState, b: u8) -> bool {
        let l = s.left;
        self.pressed(s, b)
            || match b {
                btn::UP => l.y > 0.5,
                btn::DOWN => l.y < -0.5,
                btn::LEFT => l.x < -0.5,
                _ => l.x > 0.5,
            }
    }

    /// How far a drawn GameCube stick moves. It has about 100 units to each side.
    pub fn tilt(&self, s: Stick) -> Stick {
        let u = match self.scale {
            Scale::Full => s,
            _ => {
                let u = self.scale.units(s);
                Stick { x: u.x / 100.0, y: u.y / 100.0 }
            }
        };
        let m = u.magnitude().max(1.0);
        Stick { x: u.x / m, y: u.y / m }
    }

    /// The pressed buttons of a box controller as one bit per [`Key`].
    pub fn keys(&self, s: &PadState) -> u32 {
        // The Cubstraption has a real stick and a real d-pad. They say nothing about its buttons.
        let real_stick = self.shape == Shape::Cubstraption;
        let direct = |b: u8| self.pressed(s, b) && !(real_stick && (btn::UP..=btn::RIGHT).contains(&b));
        let mut found = if self.fighting { fighting_keys(s, direct) } else { smash_keys(s, self.scale, direct) };
        if real_stick {
            // Nobody holds a stick exactly upright, so this can only come from the Up button.
            let u = self.scale.units(s.left);
            let up = u.x.abs() < 0.5 && u.y >= 79.0;
            found = found & !(1 << Key::Up as u32) | u32::from(up) << Key::Up as u32;
        }
        Key::ALL.iter().fold(0, |m, k| {
            let on = if self.is_set(k.spot()) { self.pressed(s, k.spot()) } else { found >> *k as u32 & 1 == 1 };
            m | u32::from(on) << *k as u32
        })
    }

    /// The buttons that can be set by hand, with the names the user is asked for.
    pub fn spots(&self) -> Vec<(u8, &'static str)> {
        spots(self.shape, self.family)
    }
}

/// The buttons of a box controller, named after what they do in Melee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    L,
    Left,
    Down,
    Right,
    Start,
    ModX,
    ModY,
    R,
    Y,
    LightShield,
    MidShield,
    B,
    X,
    Z,
    Up,
    CUp,
    CLeft,
    CRight,
    A,
    CDown,
    /// The 21st button of the Plateau.
    Extra,
}

impl Key {
    pub const ALL: [Key; 21] = [
        Key::L, Key::Left, Key::Down, Key::Right, Key::Start, Key::ModX, Key::ModY, Key::R, Key::Y, Key::LightShield,
        Key::MidShield, Key::B, Key::X, Key::Z, Key::Up, Key::CUp, Key::CLeft, Key::CRight, Key::A, Key::CDown, Key::Extra,
    ];

    pub fn spot(self) -> u8 {
        spot::KEY + self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Key::L => "L",
            Key::Left => "Left",
            Key::Down => "Down",
            Key::Right => "Right",
            Key::Start => "Start",
            Key::ModX => "Mod X",
            Key::ModY => "Mod Y",
            Key::R => "R",
            Key::Y => "Y",
            Key::LightShield => "Light shield",
            Key::MidShield => "Mid shield",
            Key::B => "B",
            Key::X => "X",
            Key::Z => "Z",
            Key::Up => "Up",
            Key::CUp => "C up",
            Key::CLeft => "C left",
            Key::CRight => "C right",
            Key::A => "A",
            Key::CDown => "C down",
            Key::Extra => "Extra button",
        }
    }
}

/// Stick lengths that a modifier gives along one axis, in GameCube units: Melee first, then
/// Project M. `Some(true)` is Mod X.
const SIDEWAYS: [(f32, Option<bool>); 6] =
    [(53.0, Some(true)), (27.0, Some(false)), (80.0, None), (70.0, Some(true)), (35.0, Some(false)), (100.0, None)];
const UPWARDS: [(f32, Option<bool>); 6] =
    [(43.0, Some(true)), (59.0, Some(false)), (80.0, None), (60.0, Some(true)), (70.0, Some(false)), (100.0, None)];

/// Finds out which modifier leads to this stick position.
fn modifier(units: Stick) -> Option<bool> {
    let (x, y) = (units.x.abs(), units.y.abs());
    let nearest = |v: f32, list: &[(f32, Option<bool>)]| {
        list.iter().min_by(|a, b| (a.0 - v).abs().total_cmp(&(b.0 - v).abs())).and_then(|n| n.1)
    };
    match (x >= STICK_MOVED, y >= STICK_MOVED) {
        (true, false) => nearest(x, &SIDEWAYS),
        (false, true) => nearest(y, &UPWARDS),
        // Without a modifier, diagonals are at or very near 45 degrees.
        (true, true) if x / y > 1.12 => Some(true),
        (true, true) if x / y < 0.875 => Some(false),
        _ => None,
    }
}

const STICK_MOVED: f32 = 12.0;

fn smash_keys(s: &PadState, scale: Scale, pressed: impl Fn(u8) -> bool) -> u32 {
    let mut m = 0;
    let mut set = |k: Key, on: bool| m |= u32::from(on) << k as u32;
    let (l, c) = (scale.units(s.left), scale.units(s.right));
    set(Key::Left, l.x < -STICK_MOVED);
    set(Key::Right, l.x > STICK_MOVED);
    set(Key::Up, l.y > STICK_MOVED);
    set(Key::Down, l.y < -STICK_MOVED);
    // Holding both modifiers turns the C buttons into the d-pad.
    let pad = [btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT].map(&pressed);
    let layer = pad.contains(&true);
    let found = modifier(l);
    set(Key::ModX, layer || found == Some(true));
    set(Key::ModY, layer || found == Some(false));
    set(Key::CUp, c.y > STICK_MOVED || pad[0]);
    set(Key::CDown, c.y < -STICK_MOVED || pad[1]);
    set(Key::CLeft, c.x < -STICK_MOVED || pad[2]);
    set(Key::CRight, c.x > STICK_MOVED || pad[3]);
    for (k, b) in [(Key::A, btn::SOUTH), (Key::B, btn::EAST), (Key::X, btn::WEST), (Key::Y, btn::NORTH), (Key::Z, btn::R1), (Key::Start, btn::START)] {
        set(k, pressed(b));
    }
    // L and R send a full pull. The two shield buttons send 49 and 94 of 255.
    set(Key::L, s.lt >= 0.5 || pressed(btn::L2));
    set(Key::R, s.rt >= 0.5);
    set(Key::MidShield, (0.28..0.5).contains(&s.rt));
    set(Key::LightShield, (0.10..0.28).contains(&s.rt));
    m
}

fn fighting_keys(s: &PadState, pressed: impl Fn(u8) -> bool) -> u32 {
    let mut m = 0;
    let mut set = |k: Key, on: bool| m |= u32::from(on) << k as u32;
    let l = s.left;
    set(Key::Left, pressed(btn::LEFT) || l.x < -0.3);
    set(Key::Right, pressed(btn::RIGHT) || l.x > 0.3);
    set(Key::Down, pressed(btn::DOWN) || l.y < -0.3);
    // Up is on the thumb.
    set(Key::ModX, pressed(btn::UP) || l.y > 0.3);
    for (k, b) in [
        (Key::Start, btn::START), (Key::CLeft, btn::SELECT), (Key::CDown, btn::GUIDE), (Key::ModY, btn::L3), (Key::A, btn::R3),
        (Key::B, btn::SOUTH), (Key::X, btn::EAST), (Key::Z, btn::R2), (Key::Up, btn::L2),
        (Key::R, btn::WEST), (Key::Y, btn::NORTH), (Key::LightShield, btn::R1), (Key::MidShield, btn::L1),
    ] {
        set(k, pressed(b));
    }
    m
}

/// One round button of a box controller. Lengths are in halves of the case's width.
pub struct Cap {
    pub key: Key,
    pub x: f32,
    pub y: f32,
}

const fn cap(key: Key, x: f32, y: f32) -> Cap {
    Cap { key, x, y }
}

pub struct BoxArt {
    pub caps: &'static [Cap],
    pub radius: f32,
    pub half_height: f32,
}

/// Measured from top-down product photos.
pub const FRAME1: BoxArt = BoxArt {
    radius: 0.061,
    half_height: 0.459,
    caps: &[
        cap(Key::L, -0.894, -0.094), cap(Key::Left, -0.752, -0.185), cap(Key::Down, -0.594, -0.200), cap(Key::Right, -0.444, -0.133),
        cap(Key::Start, 0.004, -0.133), cap(Key::ModX, -0.404, 0.244), cap(Key::ModY, -0.277, 0.331),
        cap(Key::R, 0.448, -0.292), cap(Key::Y, 0.598, -0.360), cap(Key::LightShield, 0.756, -0.344), cap(Key::MidShield, 0.906, -0.252),
        cap(Key::B, 0.448, -0.135), cap(Key::X, 0.598, -0.204), cap(Key::Z, 0.756, -0.187), cap(Key::Up, 0.906, -0.098),
        cap(Key::CUp, 0.408, 0.067), cap(Key::CLeft, 0.281, 0.156), cap(Key::CRight, 0.538, 0.158), cap(Key::A, 0.408, 0.244),
        cap(Key::CDown, 0.281, 0.331),
    ],
};

pub const PLATEAU: BoxArt = BoxArt {
    radius: 0.092,
    half_height: 0.626,
    caps: &[
        cap(Key::L, -0.882, -0.260), cap(Key::Left, -0.666, -0.324), cap(Key::Down, -0.450, -0.289), cap(Key::Right, -0.260, -0.154),
        cap(Key::Extra, -0.410, -0.505), cap(Key::Start, 0.007, -0.266), cap(Key::ModX, -0.260, 0.260), cap(Key::ModY, -0.119, 0.424),
        cap(Key::R, 0.249, -0.422), cap(Key::Y, 0.459, -0.505), cap(Key::LightShield, 0.675, -0.505), cap(Key::MidShield, 0.885, -0.442),
        cap(Key::B, 0.249, -0.209), cap(Key::X, 0.459, -0.289), cap(Key::Z, 0.675, -0.289), cap(Key::Up, 0.885, -0.232),
        cap(Key::CLeft, 0.030, 0.217), cap(Key::CUp, 0.171, 0.047), cap(Key::CRight, 0.381, 0.085), cap(Key::A, 0.243, 0.260),
        cap(Key::CDown, 0.099, 0.424),
    ],
};

/// The right half only. A GameCube controller sits on the left.
pub const CUBSTRAPTION: BoxArt = BoxArt {
    radius: 0.068,
    half_height: 0.500,
    caps: &[
        cap(Key::R, 0.311, -0.215), cap(Key::Y, 0.452, -0.324), cap(Key::LightShield, 0.629, -0.353), cap(Key::MidShield, 0.818, -0.305),
        cap(Key::B, 0.356, -0.061), cap(Key::X, 0.500, -0.174), cap(Key::Z, 0.679, -0.203), cap(Key::Up, 0.868, -0.155),
        cap(Key::CUp, 0.245, 0.092), cap(Key::CRight, 0.408, 0.116), cap(Key::CLeft, 0.126, 0.192), cap(Key::A, 0.292, 0.245),
        cap(Key::CDown, 0.147, 0.358),
    ],
};

pub fn box_art(shape: Shape) -> Option<&'static BoxArt> {
    match shape {
        Shape::Frame1 => Some(&FRAME1),
        Shape::Plateau => Some(&PLATEAU),
        Shape::Cubstraption => Some(&CUBSTRAPTION),
        _ => None,
    }
}

/// The names on a GameCube controller. Nintendo controllers have A on the right and B at the
/// bottom, all others the other way round.
pub fn gamecube_button(name: char, family: Family) -> u8 {
    let nintendo = family.is_nintendo();
    match (name, nintendo) {
        ('A', false) | ('B', true) => btn::SOUTH,
        ('A', true) | ('B', false) => btn::EAST,
        ('X', false) | ('Y', true) => btn::WEST,
        _ => btn::NORTH,
    }
}

const PAD: [(u8, &str); 4] = [(btn::UP, "Up"), (btn::DOWN, "Down"), (btn::LEFT, "Left"), (btn::RIGHT, "Right")];

fn spots(shape: Shape, family: Family) -> Vec<(u8, &'static str)> {
    let missing: &[u8] = match shape {
        Shape::OutlinePad | Shape::Letters => &[btn::GUIDE],
        Shape::Block64 => &[btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT],
        Shape::Row64 => &[btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT, btn::L1],
        _ => &[],
    };
    let mut v = all_spots(shape.model(), family);
    v.retain(|s| !missing.contains(&s.0));
    v
}

fn all_spots(shape: Shape, family: Family) -> Vec<(u8, &'static str)> {
    let mut v: Vec<(u8, &'static str)> = Vec::new();
    let named = |list: &[(u8, &'static str)]| list.to_vec();
    match shape {
        Shape::Frame1 | Shape::Plateau | Shape::Cubstraption => {
            if shape == Shape::Cubstraption {
                v.extend(named(&[(btn::START, "Start"), (btn::L2, "L")]));
                v.extend(PAD);
            }
            let caps = box_art(shape).map_or(&[][..], |a| a.caps);
            v.extend(caps.iter().map(|c| (c.key.spot(), c.key.label())));
        }
        Shape::GameCube => {
            v.extend(["A", "B", "X", "Y"].map(|n| (gamecube_button(n.chars().next().unwrap_or('A'), family), n)));
            v.extend(named(&[(btn::R1, "Z"), (btn::L2, "L"), (btn::R2, "R"), (btn::START, "Start")]));
            v.extend(PAD);
        }
        Shape::GcUltimate => {
            v.extend(["A", "B", "X", "Y"].map(|n| (gamecube_button(n.chars().next().unwrap_or('A'), family), n)));
            v.extend(named(&[
                (btn::R1, "Z"), (btn::L1, "ZL"), (btn::L2, "L"), (btn::R2, "R"), (btn::START, "Plus or Start"), (btn::SELECT, "Minus"),
                (btn::GUIDE, "Home"), (btn::CAPTURE, "Capture"), (btn::L3, "the left stick click"), (btn::R3, "the C-stick click"),
            ]));
            v.extend(PAD);
        }
        Shape::N64 => {
            v.extend(["A", "B"].map(|n| (gamecube_button(n.chars().next().unwrap_or('A'), family), n)));
            v.extend(named(&[
                (spot::C_UP, "C up"), (spot::C_DOWN, "C down"), (spot::C_LEFT, "C left"), (spot::C_RIGHT, "C right"),
                (btn::L2, "Z"), (btn::L1, "L"), (btn::R1, "R"), (btn::START, "Start"),
            ]));
            v.extend(PAD);
        }
        Shape::Nes => {
            v.extend(named(&[(btn::EAST, "A"), (btn::SOUTH, "B"), (btn::SELECT, "Select"), (btn::START, "Start")]));
            v.extend(PAD);
        }
        Shape::Snes => {
            v.extend(named(&[
                (btn::EAST, "A"), (btn::SOUTH, "B"), (btn::NORTH, "X"), (btn::WEST, "Y"), (btn::L1, "L"), (btn::R1, "R"),
                (btn::SELECT, "Select"), (btn::START, "Start"),
            ]));
            v.extend(PAD);
        }
        Shape::Fightstick | Shape::Leverless => {
            v.extend(named(&[
                (btn::WEST, "the 1st button of the upper row"), (btn::NORTH, "the 2nd button of the upper row"),
                (btn::R1, "the 3rd button of the upper row"), (btn::L1, "the 4th button of the upper row"),
                (btn::SOUTH, "the 1st button of the lower row"), (btn::EAST, "the 2nd button of the lower row"),
                (btn::R2, "the 3rd button of the lower row"), (btn::L2, "the 4th button of the lower row"),
                (btn::SELECT, "Select"), (btn::START, "Start"), (btn::GUIDE, "Home"),
            ]));
            v.extend(PAD);
        }
        Shape::MegaDrive => {
            v.extend(named(&[
                (btn::WEST, "A"), (btn::SOUTH, "B"), (btn::EAST, "C"), (btn::L1, "X"), (btn::NORTH, "Y"), (btn::R1, "Z"),
                (btn::START, "Start"), (btn::SELECT, "Mode"),
            ]));
            v.extend(PAD);
        }
        Shape::FlightStick => {
            const NAMES: [&str; 12] = [
                "1, the trigger", "2, the thumb button", "button 3", "button 4", "button 5", "button 6", "button 7", "button 8", "button 9",
                "button 10", "button 11", "button 12",
            ];
            v.extend(NAMES.iter().enumerate().map(|(i, n)| (btn::NUMBERED + i as u8, *n)));
            v.extend([(btn::UP, "Hat up"), (btn::DOWN, "Hat down"), (btn::LEFT, "Hat left"), (btn::RIGHT, "Hat right")]);
        }
        Shape::Wheel => {
            v.extend(named(&[
                (btn::SOUTH, "Cross"), (btn::EAST, "Circle"), (btn::WEST, "Square"), (btn::NORTH, "Triangle"), (btn::L1, "the left paddle"),
                (btn::R1, "the right paddle"), (btn::L2, "L2"), (btn::R2, "R2"), (btn::L3, "L3"), (btn::R3, "R3"), (btn::SELECT, "Share"),
                (btn::START, "Options"), (btn::GUIDE, "PS"),
            ]));
            v.extend(PAD);
        }
        _ => {
            let bottom = match shape {
                s if s.has_nintendo_letters() => ["B", "A", "Y", "X"],
                s if s.is_playstation() => ["Cross", "Circle", "Square", "Triangle"],
                _ => ["A", "B", "X", "Y"],
            };
            v.extend([btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH].into_iter().zip(bottom));
            v.extend(named(&[
                (btn::L1, "the left shoulder button"), (btn::R1, "the right shoulder button"), (btn::L2, "the left trigger"),
                (btn::R2, "the right trigger"), (btn::SELECT, "Select or View"), (btn::START, "Start or Menu"), (btn::GUIDE, "Home"),
                (btn::L3, "the left stick click"),
                (btn::R3, if shape == Shape::SteamController { "the right pad" } else { "the right stick click" }),
            ]));
            v.extend(PAD);
            v.extend(named(match shape {
                Shape::DualShock4 => &[(btn::TOUCHPAD, "the touchpad")],
                Shape::DualSense => &[(btn::TOUCHPAD, "the touchpad"), (btn::MIC, "the microphone button")],
                Shape::DualSenseEdge => &[
                    (btn::TOUCHPAD, "the touchpad"), (btn::MIC, "the microphone button"), (btn::FN_LEFT, "Fn left"), (btn::FN_RIGHT, "Fn right"),
                    (btn::PADDLE_LEFT, "the left back button"), (btn::PADDLE_RIGHT, "the right back button"),
                ],
                Shape::XboxElite2 => &[(spot::M1, "P1"), (spot::M2, "P2"), (spot::M3, "P3"), (spot::M4, "P4")],
                Shape::SteamController => {
                    &[(btn::TOUCHPAD, "the left pad"), (btn::PADDLE_LEFT, "the left grip"), (btn::PADDLE_RIGHT, "the right grip")]
                }
                Shape::SteamDeck | Shape::SteamController2 => &[
                    (btn::TOUCHPAD, "the left trackpad"), (spot::RM, "the right trackpad"), (spot::LM, "Quick access"), (spot::M1, "L4"),
                    (spot::M2, "R4"), (spot::M3, "L5"), (spot::M4, "R5"),
                ],
                Shape::Ultimate2C => &[(spot::LM, "L4"), (spot::RM, "R4")],
                Shape::Vader5Pro => &[
                    (spot::C, "C"), (spot::Z, "Z"), (spot::LM, "LM"), (spot::RM, "RM"), (spot::M1, "M1"), (spot::M2, "M2"),
                    (spot::M3, "M3"), (spot::M4, "M4"),
                ],
                _ => &[],
            }));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::demo::demo_devices;

    #[test]
    fn buttons_are_called_what_the_picture_says() {
        let named = |shape, family, b| Pad::sample(shape, family).button_name(b);
        assert_eq!(named(Shape::DualSense, Family::DualSense, btn::SOUTH), "Cross");
        assert_eq!(named(Shape::Xbox, Family::DualSense, btn::SOUTH), "A");
        assert_eq!(named(Shape::DualShock4, Family::XboxSeries, btn::EAST), "Circle");
        assert_eq!(named(Shape::DualShock4, Family::DualSense, btn::SELECT), "Share");
        assert_eq!(named(Shape::DualShock3, Family::DualShock3, btn::SELECT), "Select");
        assert_eq!(named(Shape::Xbox360, Family::XboxSeries, btn::SELECT), "Back");
        assert_eq!(named(Shape::Xbox, Family::SwitchPro, btn::SOUTH), "A");
        assert_eq!(named(Shape::MegaDrive, Family::XboxSeries, btn::EAST), "C");
        assert_eq!(named(Shape::JoyCons, Family::XboxSeries, btn::EAST), "A");
        assert_eq!(named(Shape::SwitchPro, Family::XboxSeries, btn::SOUTH), "B");
        assert_eq!(named(Shape::Nes, Family::Generic, btn::EAST), "A");
        assert_eq!(named(Shape::Snes, Family::XboxSeries, btn::SELECT), "Select");
        assert_eq!(named(Shape::GameCube, Family::SwitchPro, btn::SOUTH), "B");
        assert_eq!(named(Shape::GameCube, Family::XboxSeries, btn::R1), "Z");
        assert_eq!(named(Shape::N64, Family::XboxSeries, btn::L2), "Z");
        assert_eq!(named(Shape::Frame1, Family::BoxController, btn::EAST), "B");
        let mut pad = Pad::sample(Shape::Vader5Pro, Family::XboxSeries);
        pad.buttons = BTreeMap::from([(spot::M1, btn::NUMBERED + 12), (btn::SOUTH, btn::EAST)]);
        assert_eq!(pad.button_name(btn::NUMBERED + 12), "M1");
        assert_eq!(pad.button_name(btn::EAST), "A");
        assert_eq!(pad.button_name(btn::NUMBERED + 3), "Button 4");
    }

    fn info(name: &str, vid: u16, pid: u16, family: Family) -> DeviceInfo {
        DeviceInfo { name: name.into(), vid: Some(vid), pid: Some(pid), family, ..demo_devices().remove(1) }
    }

    /// What the firmware sends over XInput for a stick position in GameCube units.
    fn sent(x: i32, y: i32) -> PadState {
        let f = |v: i32| crate::model::axis_i16((257 * v + 128) as i16);
        PadState { left: Stick { x: f(x), y: f(y) }, ..Default::default() }
    }

    fn names(m: u32) -> Vec<Key> {
        Key::ALL.into_iter().filter(|k| m >> *k as u32 & 1 == 1).collect()
    }

    #[test]
    fn controllers_get_a_fitting_picture() {
        for (name, family, want) in [
            ("Pico", Family::BoxController, Shape::Frame1),
            ("Granola Plateau", Family::XInputCompatible, Shape::Plateau),
            ("Cubstraption", Family::XInputCompatible, Shape::Cubstraption),
            ("Flydigi Vader 5 Pro", Family::XInputCompatible, Shape::Vader5Pro),
            ("8BitDo SN30 Pro", Family::Generic, Shape::Sn30Pro),
            ("Snack Box MICRO", Family::XInputCompatible, Shape::Leverless),
            ("Nintendo Switch Online N64", Family::SwitchPro, Shape::N64),
            ("DualSense", Family::DualSense, Shape::DualSense),
            ("DualSense Edge", Family::DualSenseEdge, Shape::DualSenseEdge),
            ("DualShock 4", Family::DualShock4, Shape::DualShock4),
            ("Xbox 360 Controller", Family::Xbox360, Shape::Xbox360),
            ("Logitech F710", Family::XInputCompatible, Shape::LogitechF310),
            ("8BitDo Ultimate 2C Wireless", Family::XInputCompatible, Shape::Ultimate2C),
            ("8BitDo M30 gamepad", Family::Generic, Shape::MegaDrive),
            ("Steam Deck", Family::SteamDeck, Shape::SteamDeck),
            ("G29 Driving Force Racing Wheel", Family::Generic, Shape::Wheel),
            ("Extreme 3D Pro", Family::Generic, Shape::FlightStick),
            // Xbox is the default for everything unknown.
            ("USB Gamepad", Family::Generic, Shape::Xbox),
            ("Wooting 80HE", Family::AnalogKeyboard, Shape::Xbox),
            ("Switch Pro Controller", Family::SwitchPro, Shape::SwitchPro),
            ("Xbox Series", Family::XboxSeries, Shape::Xbox),
            // "NES" inside another word is not an NES controller.
            ("Wireless Kindness Pad", Family::XboxSeries, Shape::Xbox),
        ] {
            assert_eq!(guess(&info(name, 1, 2, family)), want, "{name}");
        }
        assert!(is_box_firmware(Some(0x0738), Some(0x4726), "Pico"));
        assert!(!is_box_firmware(Some(0x0738), Some(0x4726), "Mad Catz Xbox 360 Controller"));
        assert!(!is_box_firmware(Some(0x045E), Some(0x028E), "Pico"));
    }

    /// Files from version 0.3 have a picture called "PlayStation".
    #[test]
    fn earlier_choices_still_load() {
        let c: PadChoice = serde_json::from_str(r#"{"shape":"PlayStation"}"#).unwrap();
        assert_eq!(c.shape, Shape::DualSense);
        for s in ["Xbox", "SwitchPro", "GameCube", "N64", "Snes", "Nes", "Sn30Pro", "Vader5Pro", "Fightstick", "Leverless", "Frame1", "Plateau", "Cubstraption"] {
            assert!(serde_json::from_str::<Shape>(&format!("\"{s}\"")).is_ok(), "{s}");
        }
        assert_eq!(Shape::ALL[0], Shape::Xbox);
    }

    /// The name that a real one reports in SInput and in XInput mode.
    #[test]
    fn a_gc_ultimate_is_known_by_its_short_name() {
        assert_eq!(guess(&info("GCU 1", 0x2E8A, 0x10C6, Family::Generic)), Shape::GcUltimate);
        assert_eq!(guess(&info("GCU 1", 0x045E, 0x028E, Family::Xbox360)), Shape::GcUltimate);
    }

    #[test]
    fn a_choice_by_hand_wins() {
        let i = info("Pico", 0x0738, 0x4726, Family::BoxController);
        let choice = PadChoice { shape: Shape::GameCube, ..Default::default() };
        assert_eq!(Pad::of(&i, Some(&choice)).shape, Shape::GameCube);
        assert_eq!(Pad::of(&i, Some(&PadChoice::default())).shape, Shape::Frame1);
    }

    #[test]
    fn pressed_box_buttons_follow_from_the_stick() {
        let i = info("Pico", 0x0738, 0x4726, Family::BoxController);
        let pad = Pad::of(&i, None);
        let keys = |s: &PadState| names(pad.keys(s));
        for (x, y, want) in [
            // Melee, then Project M.
            (0, 0, vec![]),
            (80, 0, vec![Key::Right]),
            (-53, 0, vec![Key::Left, Key::ModX]),
            (27, 0, vec![Key::Right, Key::ModY]),
            (0, 43, vec![Key::ModX, Key::Up]),
            (0, -59, vec![Key::Down, Key::ModY]),
            (56, 56, vec![Key::Right, Key::Up]),
            (-56, -55, vec![Key::Left, Key::Down]),
            (59, -25, vec![Key::Down, Key::Right, Key::ModX]),
            (49, 42, vec![Key::Right, Key::ModX, Key::Up]),
            (51, 61, vec![Key::Right, Key::ModY, Key::Up]),
            (51, -30, vec![Key::Down, Key::Right, Key::ModX]),
            (100, 0, vec![Key::Right]),
            (70, 0, vec![Key::Right, Key::ModX]),
            (-35, 0, vec![Key::Left, Key::ModY]),
            (0, 60, vec![Key::ModX, Key::Up]),
            (0, 70, vec![Key::ModY, Key::Up]),
            (83, 93, vec![Key::Right, Key::Up]),
            (62, 72, vec![Key::Right, Key::ModY, Key::Up]),
        ] {
            assert_eq!(keys(&sent(x, y)), want, "{x} {y}");
        }
    }

    #[test]
    fn shields_and_the_dpad_layer_are_told_apart() {
        let pad = Pad::of(&info("Pico", 0x0738, 0x4726, Family::BoxController), None);
        let mut s = PadState { rt: 49.0 / 255.0, ..Default::default() };
        assert_eq!(names(pad.keys(&s)), [Key::LightShield]);
        s.rt = 94.0 / 255.0;
        assert_eq!(names(pad.keys(&s)), [Key::MidShield]);
        s.rt = 1.0;
        s.set(btn::R2, true);
        assert_eq!(names(pad.keys(&s)), [Key::R]);
        let mut s = PadState::default();
        s.set(btn::LEFT, true);
        assert_eq!(names(pad.keys(&s)), [Key::ModX, Key::ModY, Key::CLeft]);
    }

    #[test]
    fn the_fighting_mode_puts_up_on_the_thumb() {
        let i = info("Pico", 0x0738, 0x4726, Family::BoxController);
        let pad = Pad::of(&i, Some(&PadChoice { fighting: true, ..Default::default() }));
        let mut s = PadState::default();
        s.set(btn::UP, true);
        s.set(btn::SOUTH, true);
        assert_eq!(names(pad.keys(&s)), [Key::ModX, Key::B]);
    }

    #[test]
    fn buttons_set_by_hand_replace_the_guess() {
        let i = info("Pico", 0x0738, 0x4726, Family::BoxController);
        let mut c = PadChoice::default();
        c.buttons.insert(Key::ModX.spot(), btn::L3);
        c.buttons.insert(spot::C, btn::R3);
        let pad = Pad::of(&i, Some(&c));
        assert_eq!(names(pad.keys(&sent(53, 0))), [Key::Right], "Mod X is its own button now");
        let mut s = PadState::default();
        s.set(btn::L3, true);
        assert_eq!(names(pad.keys(&s)), [Key::ModX]);
        assert!(!pad.pressed(&s, spot::C));
    }

    #[test]
    fn numbered_buttons_get_a_usual_order() {
        let mut i = info("USB Gamepad", 1, 2, Family::Generic);
        i.buttons = (btn::NUMBERED..btn::NUMBERED + 12).collect();
        let pad = Pad::of(&i, Some(&PadChoice { shape: Shape::Snes, ..Default::default() }));
        let mut s = PadState::default();
        s.set(btn::NUMBERED + 1, true);
        assert!(pad.pressed(&s, btn::SOUTH) && !pad.pressed(&s, btn::WEST));
        assert_eq!(guess(&i), Shape::Xbox);
        // A d-pad that arrives as a stick.
        s.left = Stick { x: -1.0, y: 0.0 };
        assert!(pad.direction(&s, btn::LEFT) && !pad.direction(&s, btn::RIGHT));
    }

    #[test]
    fn drawn_buttons_do_not_overlap_and_can_all_be_set() {
        for shape in Shape::ALL {
            let spots = spots(shape, Family::XInputCompatible);
            let mut ids: Vec<u8> = spots.iter().map(|s| s.0).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), spots.len(), "{shape:?}");
            assert!(spots.len() >= 8, "{shape:?}");
            let Some(art) = box_art(shape) else { continue };
            for (n, a) in art.caps.iter().enumerate() {
                assert!(a.x.abs() + art.radius < 1.0 && a.y.abs() + art.radius < art.half_height, "{shape:?} {:?}", a.key);
                for b in &art.caps[n + 1..] {
                    assert!((a.x - b.x).hypot(a.y - b.y) > art.radius * 2.0, "{shape:?} {:?} {:?}", a.key, b.key);
                }
            }
        }
        assert_eq!((FRAME1.caps.len(), PLATEAU.caps.len(), CUBSTRAPTION.caps.len()), (20, 21, 13));
        assert!(spot::KEY as usize + Key::ALL.len() <= 256);
    }

    #[test]
    fn gamecube_names_follow_the_letters_on_the_controller() {
        for f in [Family::SwitchPro, Family::XboxSeries] {
            for n in ['A', 'B', 'X', 'Y'] {
                assert_eq!(f.button_label(gamecube_button(n, f)), n.to_string());
            }
        }
    }
}
