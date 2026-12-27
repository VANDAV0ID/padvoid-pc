//! Platform-independent description of a controller and of one input report.

/// Bit positions used in [`PadState::buttons`].
pub mod btn {
    pub const SOUTH: u8 = 0;
    pub const EAST: u8 = 1;
    pub const WEST: u8 = 2;
    pub const NORTH: u8 = 3;
    pub const L1: u8 = 4;
    pub const R1: u8 = 5;
    pub const L2: u8 = 6;
    pub const R2: u8 = 7;
    pub const SELECT: u8 = 8;
    pub const START: u8 = 9;
    pub const L3: u8 = 10;
    pub const R3: u8 = 11;
    pub const GUIDE: u8 = 12;
    pub const UP: u8 = 13;
    pub const DOWN: u8 = 14;
    pub const LEFT: u8 = 15;
    pub const RIGHT: u8 = 16;
    pub const TOUCHPAD: u8 = 17;
    pub const MIC: u8 = 18;
    pub const FN_LEFT: u8 = 19;
    pub const FN_RIGHT: u8 = 20;
    pub const PADDLE_LEFT: u8 = 21;
    pub const PADDLE_RIGHT: u8 = 22;
    pub const CAPTURE: u8 = 23;
    /// First of the numbered buttons on generic devices ("Button 1").
    pub const NUMBERED: u8 = 24;
    pub const COUNT: u8 = 128;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Xbox360,
    XboxOne,
    XboxSeries,
    XboxElite,
    XboxAdaptive,
    DualShock3,
    DualShock4,
    DualSense,
    DualSenseEdge,
    SwitchPro,
    JoyCon,
    SteamController,
    SteamDeck,
    Stadia,
    AnalogKeyboard,
    GameCube,
    /// A GameCube controller with its own electronics by Hand Held Legend.
    GcUltimate,
    /// A box controller for Smash that runs open firmware.
    BoxController,
    XInputCompatible,
    Generic,
}

impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Family::Xbox360 => "Xbox 360 controller",
            Family::XboxOne => "Xbox One controller",
            Family::XboxSeries => "Xbox Series X|S controller",
            Family::XboxElite => "Xbox Elite controller",
            Family::XboxAdaptive => "Xbox Adaptive Controller",
            Family::DualShock3 => "DualShock 3",
            Family::DualShock4 => "DualShock 4",
            Family::DualSense => "DualSense",
            Family::DualSenseEdge => "DualSense Edge",
            Family::SwitchPro => "Switch Pro Controller",
            Family::JoyCon => "Joy-Con",
            Family::SteamController => "Steam Controller",
            Family::SteamDeck => "Steam Deck controls",
            Family::Stadia => "Stadia controller",
            Family::AnalogKeyboard => "Analog keyboard with gamepad output",
            Family::GameCube => "Nintendo GameCube controller",
            Family::GcUltimate => "GC Ultimate",
            Family::BoxController => "Box controller for Smash",
            Family::XInputCompatible => "Xbox-compatible controller",
            Family::Generic => "Generic game controller",
        }
    }

    pub fn is_playstation(self) -> bool {
        matches!(
            self,
            Family::DualShock3 | Family::DualShock4 | Family::DualSense | Family::DualSenseEdge
        )
    }

    pub fn is_nintendo(self) -> bool {
        matches!(self, Family::SwitchPro | Family::JoyCon)
    }

    /// Named after the buttons of a GameCube controller.
    pub fn has_gamecube_names(self) -> bool {
        matches!(self, Family::GameCube | Family::GcUltimate | Family::BoxController)
    }

    /// The name printed on the physical control for this kind of controller.
    pub fn button_label(self, b: u8) -> String {
        if b >= btn::NUMBERED {
            return format!("Button {}", b - btn::NUMBERED + 1);
        }
        let ps = self.is_playstation();
        let nin = self.is_nintendo();
        let cube = self.has_gamecube_names();
        let ultimate = self == Family::GcUltimate;
        let s = match b {
            btn::L1 if ultimate => "ZL",
            btn::START if ultimate => "Plus",
            btn::SELECT if ultimate => "Minus",
            btn::MIC if ultimate => "Power",
            btn::R1 if cube => "Z",
            btn::L2 if cube => "L",
            btn::R2 if cube => "R",
            btn::START if cube => "Start",
            btn::SELECT if cube => "Select",
            btn::GUIDE if cube => "Home",
            btn::SOUTH if ps => "Cross",
            btn::EAST if ps => "Circle",
            btn::WEST if ps => "Square",
            btn::NORTH if ps => "Triangle",
            btn::SOUTH if nin => "B",
            btn::EAST if nin => "A",
            btn::WEST if nin => "Y",
            btn::NORTH if nin => "X",
            btn::SOUTH => "A",
            btn::EAST => "B",
            btn::WEST => "X",
            btn::NORTH => "Y",
            btn::L1 if ps => "L1",
            btn::R1 if ps => "R1",
            btn::L2 if ps => "L2",
            btn::R2 if ps => "R2",
            btn::L3 if ps => "L3",
            btn::R3 if ps => "R3",
            btn::L1 if nin => "L",
            btn::R1 if nin => "R",
            btn::L2 if nin => "ZL",
            btn::R2 if nin => "ZR",
            btn::L1 => "LB",
            btn::R1 => "RB",
            btn::L2 => "LT",
            btn::R2 => "RT",
            btn::L3 => "LS",
            btn::R3 => "RS",
            btn::SELECT if self == Family::DualShock4 => "Share",
            btn::SELECT if self == Family::DualShock3 => "Select",
            btn::START if self == Family::DualShock3 => "Start",
            btn::SELECT if self == Family::Xbox360 => "Back",
            btn::START if self == Family::Xbox360 => "Start",
            btn::SELECT if ps => "Create",
            btn::SELECT if nin => "Minus",
            btn::SELECT => "View",
            btn::START if ps => "Options",
            btn::START if nin => "Plus",
            btn::START => "Menu",
            btn::GUIDE if ps => "PS",
            btn::GUIDE if nin => "Home",
            btn::GUIDE => "Guide",
            btn::UP => "Up",
            btn::DOWN => "Down",
            btn::LEFT => "Left",
            btn::RIGHT => "Right",
            btn::TOUCHPAD => "Touchpad",
            btn::MIC => "Mic",
            btn::CAPTURE => "Capture",
            btn::FN_LEFT => "Fn left",
            btn::FN_RIGHT => "Fn right",
            btn::PADDLE_LEFT => "Back left",
            btn::PADDLE_RIGHT => "Back right",
            _ => "Unknown",
        };
        s.to_owned()
    }
}

/// How the app reads this controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputApi {
    XInput { slot: u8 },
    /// HID reports decoded with a known controller protocol.
    HidNative { protocol: Protocol },
    /// HID reports decoded from the device's own report descriptor.
    HidGeneric,
    /// A GameCube controller behind an adapter that PadVoid reads directly.
    GameCubeAdapter { port: u8 },
    /// Linux event device.
    Evdev,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    DualSense,
    DualShock4,
    /// The open format of the GC Ultimate and other controllers with HOJA firmware.
    SInput,
}

impl InputApi {
    pub fn label(&self) -> String {
        match self {
            InputApi::XInput { slot } => format!("XInput, player {}", slot + 1),
            InputApi::HidNative { protocol: Protocol::DualSense } => "HID, DualSense protocol".into(),
            InputApi::HidNative { protocol: Protocol::DualShock4 } => "HID, DualShock 4 protocol".into(),
            InputApi::HidNative { protocol: Protocol::SInput } => "HID, SInput protocol".into(),
            InputApi::HidGeneric => "HID (DirectInput device)".into(),
            InputApi::GameCubeAdapter { port } => format!("GameCube adapter, port {}", port + 1),
            InputApi::Evdev => "evdev".into(),
        }
    }

    /// Where the timestamps behind the polling-rate figure come from.
    pub fn timing_note(&self) -> &'static str {
        match self {
            InputApi::XInput { .. } => {
                "XInput counts only reports that change something, so move a stick in circles while \
                 you measure. The app samples about once per millisecond, which limits jitter precision."
            }
            InputApi::HidNative { .. } | InputApi::HidGeneric => {
                "Every HID report is timestamped when it reaches the app. Some controllers send \
                 reports only while something changes, so keep a stick moving."
            }
            InputApi::GameCubeAdapter { .. } => {
                "Every report of the adapter is timestamped when it reaches the app. The adapter sends all \
                 the time, so this is the adapter's own rate, not how often it asks the controller."
            }
            InputApi::Evdev => {
                "Uses kernel timestamps. The kernel drops reports that change nothing, so keep a \
                 stick moving while you measure."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Usb,
    Bluetooth,
    BluetoothLe,
    Receiver,
    Virtual,
    Unknown,
}

impl Link {
    pub fn label(self) -> &'static str {
        match self {
            Link::Usb => "USB",
            Link::Bluetooth => "Bluetooth",
            Link::BluetoothLe => "Bluetooth LE",
            Link::Receiver => "Wireless receiver",
            Link::Virtual => "Virtual",
            Link::Unknown => "Unknown link",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisconnectMethod {
    /// Drops the Bluetooth link. The pairing stays.
    BluetoothLink,
    /// Asks an XInput wireless controller to switch itself off.
    PowerOff,
    /// Disables the controller's device node. Needs administrator rights.
    Disable,
}

/// Which analog controls exist, so the UI does not draw missing ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub left_stick: bool,
    pub right_stick: bool,
    pub triggers: bool,
}

impl Layout {
    pub const FULL: Layout = Layout { left_stick: true, right_stick: true, triggers: true };
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    /// Unique while the device stays connected.
    pub key: String,
    pub name: String,
    pub family: Family,
    /// What the device says it is, such as gamepad, wheel or arcade stick.
    pub form: Option<&'static str>,
    pub api: InputApi,
    pub link: Link,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub version: Option<u16>,
    pub manufacturer: Option<String>,
    pub serial: Option<String>,
    /// Device node that belongs to the controller function only.
    pub instance_id: Option<String>,
    pub path: String,
    pub driver: Option<String>,
    pub bt_address: Option<u64>,
    pub layout: Layout,
    pub buttons: Vec<u8>,
    pub disconnect: Vec<DisconnectMethod>,
    pub can_rumble: bool,
}

impl DeviceInfo {
    /// The same for every controller of one model. Choices made by hand are stored under it.
    pub fn model_key(&self) -> String {
        format!("{:04X}:{:04X}:{}", self.vid.unwrap_or(0), self.pid.unwrap_or(0), self.name)
    }
}

/// A GameCube adapter that Windows does not treat as a game controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterDevice {
    pub id: String,
    pub name: String,
    /// PadVoid reads it right now, so no other program can.
    pub in_use: bool,
    /// PadVoid goes on reading it as soon as Slippi or Dolphin is closed.
    pub waiting: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineDevice {
    pub name: String,
    pub address: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisabledDevice {
    pub name: String,
    pub instance_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeState {
    Discharging,
    Charging,
    Full,
    Wired,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: Option<u8>,
    /// Coarse level for APIs that do not report a percentage.
    pub level: Option<&'static str>,
    pub state: ChargeState,
}

impl Battery {
    pub fn label(&self) -> String {
        let amount = match (self.percent, self.level) {
            (Some(p), _) => Some(format!("{p}%")),
            (None, Some(l)) => Some(l.to_owned()),
            (None, None) => None,
        };
        match (self.state, amount) {
            (ChargeState::Wired, _) => "Wired power".into(),
            (ChargeState::Full, _) => "Fully charged".into(),
            (ChargeState::Charging, Some(a)) => format!("{a}, charging"),
            (_, Some(a)) => a,
            (ChargeState::Charging, None) => "Charging".into(),
            (_, None) => "Not reported".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    /// -1 is left, 1 is right.
    pub x: f32,
    /// -1 is down, 1 is up.
    pub y: f32,
}

impl Stick {
    pub fn magnitude(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// Degrees counter-clockwise from the right: 0 right, 90 up, 180 left, 270 down.
    pub fn angle(self) -> f32 {
        let a = self.y.atan2(self.x).to_degrees();
        if a < 0.0 { a + 360.0 } else { a }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Degrees per second (pitch, yaw, roll).
    pub gyro: [f32; 3],
    /// Multiples of g (x, y, z).
    pub accel: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReportMode {
    #[default]
    Normal,
    /// Short Bluetooth reports without battery, motion, touch or extra buttons.
    Basic,
}

/// Everything decoded from one input report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadState {
    pub buttons: u128,
    pub left: Stick,
    pub right: Stick,
    pub lt: f32,
    pub rt: f32,
    pub battery: Option<Battery>,
    pub motion: Option<Motion>,
    /// Touch points in 0..1 of the touchpad size.
    pub touch: Option<[Option<(f32, f32)>; 2]>,
    /// Axes that are not a stick or a trigger, in -1..1.
    pub extra_axes: Vec<(&'static str, f32)>,
    pub mode: ReportMode,
}

impl PadState {
    pub fn pressed(&self, b: u8) -> bool {
        self.buttons >> b & 1 == 1
    }

    pub fn set(&mut self, b: u8, on: bool) {
        if on {
            self.buttons |= 1 << b;
        }
    }

    /// Sets the d-pad from a hat value: 0 is up, then clockwise. Others mean centred.
    pub fn set_hat(&mut self, hat: u8) {
        self.set(btn::UP, matches!(hat, 7 | 0 | 1));
        self.set(btn::RIGHT, matches!(hat, 1..=3));
        self.set(btn::DOWN, matches!(hat, 3..=5));
        self.set(btn::LEFT, matches!(hat, 5..=7));
    }
}

/// Maps an unsigned byte axis to -1..1 with both ends reachable.
pub fn axis_u8(v: u8) -> f32 {
    (f32::from(v) - 127.5) / 127.5
}

/// Maps a signed 16-bit axis to -1..1.
pub fn axis_i16(v: i16) -> f32 {
    if v < 0 { f32::from(v) / 32768.0 } else { f32::from(v) / 32767.0 }
}

pub fn format_bt_address(a: u64) -> String {
    let b = a.to_be_bytes();
    format!("{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}", b[2], b[3], b[4], b[5], b[6], b[7])
}
