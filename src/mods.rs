//! Knowledge about changing controllers: what exists, for which pads, how hard it is and what
//! to measure afterwards.

use crate::model::DeviceInfo;
use crate::ring::RingTest;
use crate::special::Date;
use crate::stick::StickTracker;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Sticks,
    Buttons,
    Triggers,
    Shell,
    Boards,
    Weight,
}

impl Group {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Sticks, "Sticks"),
        (Self::Buttons, "Buttons"),
        (Self::Triggers, "Triggers"),
        (Self::Shell, "Shell and grip"),
        (Self::Boards, "Boards and power"),
        (Self::Weight, "Weight and vibration"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    GameCube,
    Nintendo,
    Xbox,
    PlayStation,
    Retro,
    Arcade,
}

impl Kind {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::GameCube, "GameCube"),
        (Self::Nintendo, "Switch"),
        (Self::Xbox, "Xbox"),
        (Self::PlayStation, "PlayStation"),
        (Self::Retro, "NES, SNES, N64"),
        (Self::Arcade, "Arcade and box"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|f| f.0 == self).map_or("", |f| f.1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Skill {
    None,
    Screwdriver,
    Steady,
    Solder,
}

impl Skill {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "No tools",
            Self::Screwdriver => "Screwdriver",
            Self::Steady => "Steady hands",
            Self::Solder => "Soldering",
        }
    }
}

/// The part of PadVoid that shows whether a mod worked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Sticks,
    ShieldDrop,
    Live,
    Latency,
    Device,
}

impl Check {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sticks => "Test the sticks",
            Self::ShieldDrop => "Test shield drops",
            Self::Live => "Test it live",
            Self::Latency => "Test the delay",
            Self::Device => "Look at the device",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Picture {
    Magnet,
    Field,
    Center,
    Notches,
    Plate,
    Swing,
    Box,
    Cap,
    Ring,
    Drop,
    Octagon,
    Gears,
    Switch,
    Shoulder,
    Swap,
    Low,
    Flex,
    Back,
    Tape,
    Cross,
    Dome,
    Keys,
    Plug,
    Spring,
    Hair,
    Stop,
    Extender,
    Shell,
    Brush,
    Grip,
    Light,
    Jack,
    Board,
    Radio,
    Port,
    Cable,
    Battery,
    Lever,
    Motor,
    Weight,
    Spray,
    Sliders,
    Module,
    Ball,
    Coil,
    Card,
    Pulse,
    Chip,
    Caps,
    Quiet,
    Wrap,
    Bumper,
    Holes,
    Bald,
    Mold,
    Keyswitch,
    Skin,
    Art,
    Latch,
    Update,
    Speed,
    Screen,
    Aviator,
    Socket,
    Phone,
    Hum,
}

pub struct Mod {
    pub name: &'static str,
    pub group: Group,
    pub pads: &'static [Kind],
    pub skill: Skill,
    /// How hard it feels to somebody who does it for the first time, from 1 to 10.
    pub level: u8,
    /// Usual time without the wait for glue, paint or parcels.
    pub minutes: u16,
    pub picture: Picture,
    pub what: &'static str,
    /// What to look out for.
    pub care: &'static str,
    pub check: Option<Check>,
}

/// The names for the levels 1 and 2, 3 and 4 and so on.
pub const LEVELS: [&str; 5] = ["Very easy", "Easy", "Medium", "Hard", "For experts"];

impl Mod {
    pub fn difficulty(&self) -> &'static str {
        LEVELS[usize::from(self.level.clamp(1, 10) - 1) / 2]
    }

    pub fn time(&self) -> String {
        match self.minutes {
            m if m < 60 => format!("{m} min"),
            m if m < 600 => format!("{} h", f32::from(m) / 60.0),
            _ => "A day".to_owned(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Easiest,
    Hardest,
    Quickest,
    Topic,
    Name,
}

impl Sort {
    pub const ALL: [(Self, &'static str); 5] =
        [(Self::Easiest, "Easiest first"), (Self::Hardest, "Hardest first"), (Self::Quickest, "Quickest first"), (Self::Topic, "By topic"), (Self::Name, "A to Z")];

    /// The heading above a mod, for the orders that have headings.
    pub fn heading(self, m: &Mod) -> Option<&'static str> {
        match self {
            Self::Easiest | Self::Hardest => Some(m.difficulty()),
            Self::Topic => Group::ALL.iter().find(|g| g.0 == m.group).map(|g| g.1),
            Self::Quickest | Self::Name => None,
        }
    }

    /// Mods that are equal here stay in the order of the topics.
    pub fn apply(self, list: &mut [&'static Mod]) {
        let topic = |m: &Mod| Group::ALL.iter().position(|g| g.0 == m.group);
        match self {
            Self::Easiest => list.sort_by_key(|m| (m.level, topic(m), m.minutes)),
            Self::Hardest => list.sort_by_key(|m| (std::cmp::Reverse(m.level), topic(m), std::cmp::Reverse(m.minutes))),
            Self::Quickest => list.sort_by_key(|m| (m.minutes, m.level)),
            Self::Topic => list.sort_by_key(|m| (topic(m), m.level)),
            Self::Name => list.sort_by_key(|m| crate::lang::tr(m.name).to_lowercase()),
        }
    }
}

/// The group of controllers that this one belongs to.
pub fn kind(i: &DeviceInfo) -> Option<Kind> {
    use crate::layouts::Shape as S;
    use crate::model::Family as F;
    Some(match crate::layouts::guess(i) {
        S::GameCube | S::GcUltimate => GameCube,
        S::SwitchPro | S::JoyCons => Nintendo,
        S::DualSense | S::DualShock4 | S::DualSenseEdge | S::DualShock3 => PlayStation,
        S::Snes | S::Nes | S::N64 | S::MegaDrive => Retro,
        S::Fightstick | S::Leverless | S::Frame1 | S::Plateau | S::Cubstraption => Arcade,
        _ => match i.family {
            F::Xbox360 | F::XboxOne | F::XboxSeries | F::XboxElite | F::XboxAdaptive => Xbox,
            _ => return None,
        },
    })
}

use Kind::*;
const MODERN: &[Kind] = &[Nintendo, Xbox, PlayStation];
const WITH_STICKS: &[Kind] = &[GameCube, Nintendo, Xbox, PlayStation];
const EVERY: &[Kind] = &[GameCube, Nintendo, Xbox, PlayStation, Retro, Arcade];

#[allow(clippy::too_many_arguments)]
const fn new(name: &'static str, group: Group, pads: &'static [Kind], skill: Skill, level: u8, minutes: u16, picture: Picture, what: &'static str, care: &'static str, check: Option<Check>) -> Mod {
    Mod { name, group, pads, skill, level, minutes, picture, what, care, check }
}

pub static MODS: [Mod; 86] = [
    new("Hall effect sticks", Group::Sticks, WITH_STICKS, Skill::Solder, 8, 120, Picture::Magnet,
        "A magnet moves over a sensor, and nothing rubs. Worn tracks are the usual cause of drift, and here there are none.",
        "Joy-Cons only need a screwdriver. Modules for Xbox and PlayStation have to be soldered with 14 pins each.", Some(Check::Sticks)),
    new("TMR sticks", Group::Sticks, WITH_STICKS, Skill::Solder, 8, 120, Picture::Field,
        "Magnetic as well, with a finer sensor that needs less power than Hall. That suits wireless controllers.",
        "Hall and TMR modules look alike. Read the label, and calibrate after the swap.", Some(Check::Sticks)),
    new("Stick calibration", Group::Sticks, &[PlayStation], Skill::None, 2, 10, Picture::Center,
        "New modules need a new center and a new range. A free page for Chrome and Edge does it for DualShock 4 and DualSense.",
        "Seat the module straight first. Software cannot repair a crooked stick.", Some(Check::Sticks)),
    new("Notches", Group::Sticks, &[GameCube], Skill::Steady, 7, 60, Picture::Notches,
        "Small cuts in the ring hold the stick at one exact angle, for shield drops, wavedashes or a steep Fire Fox.",
        "What is filed away does not come back. Practice on an old shell, or let a modder do it.", Some(Check::ShieldDrop)),
    new("Sparkplate", Group::Sticks, &[GameCube], Skill::Screwdriver, 3, 30, Picture::Plate,
        "A finished front shell that already has notches. You move your parts over and do not need a file.",
        "The angles are the same for everybody, and your stick may read a little differently. Measure it.", Some(Check::ShieldDrop)),
    new("Snapback module", Group::Sticks, &[GameCube], Skill::Solder, 5, 30, Picture::Swing,
        "A small capacitor smooths the swing after you let go of the stick, so that your character does not turn around.",
        "Too much of it makes the stick slow. PhobGCC boards filter in software instead.", Some(Check::Sticks)),
    new("New stick box", Group::Sticks, WITH_STICKS, Skill::Solder, 6, 45, Picture::Box,
        "The box below the cap holds the spring and the sensors. A fresh one brings back a firm center.",
        "Clean the old one before you replace it. Dust often looks like drift.", Some(Check::Sticks)),
    new("Other stick caps", Group::Sticks, WITH_STICKS, Skill::None, 2, 10, Picture::Cap,
        "Taller, lower, hollow or domed. A tall cap moves further for the same angle, which makes aiming finer.",
        "Clip-on caps can touch the ring and shorten the way. Check the full range.", Some(Check::Sticks)),
    new("Tension rings", Group::Sticks, MODERN, Skill::None, 1, 2, Picture::Ring,
        "Soft rings around the stick give resistance near the edge. Firmer springs do the same for the whole way.",
        "A thick ring can keep the stick from reaching its full value.", Some(Check::Sticks)),
    new("Smooth gate", Group::Sticks, WITH_STICKS, Skill::Screwdriver, 3, 20, Picture::Drop,
        "A thin film of plastic-safe grease where the stick touches the ring makes circles even and quiet.",
        "Use very little and keep it away from the sensors.", Some(Check::Sticks)),
    new("Eight-sided gate", Group::Sticks, &[Nintendo, Xbox, PlayStation, Arcade], Skill::Screwdriver, 3, 30, Picture::Octagon,
        "A ring with eight corners, as on the GameCube. Each direction gets its own place that you can feel.",
        "Printed rings differ from maker to maker. An arcade gate must fit the exact lever.", Some(Check::Sticks)),
    new("New N64 stick", Group::Sticks, &[Retro], Skill::Screwdriver, 3, 20, Picture::Gears,
        "The old stick slowly grinds itself to dust. New gears help, and there are contactless sticks that drop in.",
        "Many replacements reach much further than the original, and old games then feel too fast.", Some(Check::Sticks)),
    new("Mouse click buttons", Group::Buttons, &[GameCube], Skill::Solder, 7, 120, Picture::Switch,
        "Small mouse switches below A, B, X and Y. The way is short and every press has a clear click.",
        "Needs a board made for it, such as PhobGCC 1.2 or later. Your neighbors will hear it.", Some(Check::Live)),
    new("Tactile Z button", Group::Buttons, &[GameCube], Skill::Solder, 6, 45, Picture::Shoulder,
        "Z gets a switch with a firm click in place of the soft press. Some brackets hold a mouse switch.",
        "Test that light and hard presses both arrive before you close the shell.", Some(Check::Live)),
    new("Z-jump", Group::Buttons, &[GameCube], Skill::Solder, 6, 45, Picture::Swap,
        "Z and a jump button trade places, in the wires or in the settings of a new board.",
        "Melee players argue about it a lot. Ask the organizer before a tournament.", Some(Check::Live)),
    new("Recessed buttons", Group::Buttons, &[GameCube], Skill::Steady, 5, 60, Picture::Low,
        "Some buttons sit lower, so that the thumb rolls over them on its way to another one.",
        "Sand a little, try it, and sand again. A button that is too low does not reach its pad.", Some(Check::Live)),
    new("Clicky button kits", Group::Buttons, &[Xbox, PlayStation], Skill::Steady, 5, 60, Picture::Flex,
        "A thin board with micro switches goes below the face buttons and the D-pad.",
        "Each kit fits one revision of the controller. Open it and read the number on the board first.", Some(Check::Live)),
    new("Back buttons", Group::Buttons, MODERN, Skill::Solder, 7, 90, Picture::Back,
        "Two or four more buttons under the fingers, so that the thumbs can stay on the sticks.",
        "Some kits work without soldering, but only copy a few buttons then.", Some(Check::Live)),
    new("D-pad tape", Group::Buttons, &[Nintendo], Skill::Screwdriver, 4, 20, Picture::Tape,
        "Thin tape over the outer half of the contacts stops the Switch Pro Controller from pressing up by accident.",
        "Very light presses may no longer arrive, and tape can come loose after a while.", Some(Check::Live)),
    new("Another D-pad", Group::Buttons, MODERN, Skill::Screwdriver, 4, 40, Picture::Cross,
        "A dish, a taller cross or separate buttons. Fighting games and old games feel the difference.",
        "Try all eight directions. Some shapes make diagonals easy and straight lines hard.", Some(Check::Live)),
    new("Fresh rubber pads", Group::Buttons, &[GameCube, Nintendo, Xbox, PlayStation, Retro], Skill::Screwdriver, 3, 30, Picture::Dome,
        "The rubber domes get soft with the years. New ones make every press even, and there are firmer sorts.",
        "Clean the contacts with alcohol while it is open. Often that alone is enough.", Some(Check::Live)),
    new("Other key switches", Group::Buttons, &[Arcade], Skill::None, 1, 10, Picture::Keys,
        "Many box and leverless controllers have sockets. Lighter, shorter or silent switches change everything.",
        "Low and tall switches do not fit the same sockets.", Some(Check::Live)),
    new("Trigger plugs", Group::Triggers, &[GameCube], Skill::Screwdriver, 3, 20, Picture::Plug,
        "A plug fills the way of L or R, so that the trigger stops early or lands right on its click.",
        "Look at the values. The trigger should rest at zero and still reach its click.", Some(Check::Live)),
    new("Trigger springs", Group::Triggers, &[GameCube, Xbox, PlayStation], Skill::Screwdriver, 3, 20, Picture::Spring,
        "Softer, shorter or no springs make the triggers light. Firm ones help against pressing by accident.",
        "Keep the original springs. A trigger without one may not come back on its own.", Some(Check::Live)),
    new("Clicky triggers", Group::Triggers, &[Xbox, PlayStation], Skill::Steady, 5, 60, Picture::Hair,
        "Micro switches turn LT and RT into mouse buttons with a way of about 1.5 mm.",
        "The game only sees nothing or everything. For racing games that is the wrong idea.", Some(Check::Live)),
    new("Trigger stops", Group::Triggers, &[Xbox, PlayStation], Skill::Screwdriver, 4, 45, Picture::Stop,
        "A stop ends the way of the trigger early and leaves it analog until then.",
        "Many games fire at half way. Set the stop a little behind that point.", Some(Check::Live)),
    new("Trigger extenders", Group::Triggers, MODERN, Skill::None, 1, 2, Picture::Extender,
        "Clips that make the triggers wider or longer. Good for large hands and for long races.",
        "A loose clip rattles and can press the trigger in the bag.", None),
    new("New shell", Group::Shell, EVERY, Skill::Screwdriver, 5, 90, Picture::Shell,
        "Clear, colored, printed or metal. The parts move over, and the pad looks like new.",
        "Cheap shells are not exact. If a button sticks, look at its hole before you blame the board.", None),
    new("Paint and dye", Group::Shell, EVERY, Skill::Steady, 6, 180, Picture::Brush,
        "Spray paint with a clear coat, or dye that soaks into the plastic and cannot chip.",
        "Mask the button holes and the ring of the stick. Paint there makes everything tight.", None),
    new("Grips", Group::Shell, EVERY, Skill::None, 1, 5, Picture::Grip,
        "Tape, rubber skins or shells with a rough back. Cheap, quick, and easy to take off again.",
        "Do not cover the holes of a microphone or a speaker.", None),
    new("Lights", Group::Shell, EVERY, Skill::Solder, 7, 120, Picture::Light,
        "LEDs below the buttons or inside a clear shell.",
        "They cost battery time. On old pads, check that the console can deliver the power.", None),
    new("Accessibility parts", Group::Shell, MODERN, Skill::None, 2, 30, Picture::Jack,
        "Printed levers for one hand, larger caps, and controllers with sockets for outside buttons.",
        "Groups for accessible gaming often help with the choice, and some lend parts out.", Some(Check::Live)),
    new("PhobGCC board", Group::Boards, &[GameCube], Skill::Solder, 9, 300, Picture::Board,
        "An open-source board for the GameCube controller with magnetic sensors, a snapback filter and notches that are calibrated in software.",
        "It takes a long evening to build. Many modders sell finished ones.", Some(Check::Sticks)),
    new("GC Ultimate", Group::Boards, &[GameCube], Skill::Screwdriver, 5, 90, Picture::Radio,
        "A new board by Hand Held Legend in the shape of the GameCube controller, for USB, Bluetooth and old consoles.",
        "It has several modes. Hold Y while you plug it in for the Slippi mode.", Some(Check::Device)),
    new("Wireless kits", Group::Boards, &[GameCube, Retro], Skill::Screwdriver, 4, 40, Picture::Radio,
        "8BitDo makes boards that turn old Nintendo controllers into Bluetooth pads. The GameCube kit brings Hall sticks with it.",
        "They no longer work on the old console, unless you put the old board back.", Some(Check::Latency)),
    new("Open arcade board", Group::Boards, &[Arcade], Skill::Steady, 5, 90, Picture::Lever,
        "GP2040-CE is free firmware for cheap boards. It is fast, and its settings are a page in the browser.",
        "Consoles often want a licensed board next to it.", Some(Check::Latency)),
    new("USB-C port", Group::Boards, &[Xbox, PlayStation], Skill::Solder, 8, 60, Picture::Port,
        "Replaces the Micro-USB port of older pads, which breaks easily.",
        "Some kits only charge. Look for one that also carries data.", Some(Check::Device)),
    new("Another cable", Group::Boards, &[GameCube, Retro, Arcade], Skill::Solder, 5, 45, Picture::Cable,
        "Softer, longer or with a plug in the middle, so that nobody pulls the console off the table.",
        "Write down which color goes where. Colors differ between makers.", Some(Check::Device)),
    new("Larger battery", Group::Boards, MODERN, Skill::Screwdriver, 4, 30, Picture::Battery,
        "More hours between charges. Old cells lose a good part of their size in a few years anyway.",
        "Never bend or pierce a cell. Check plug and polarity, because both can differ.", Some(Check::Device)),
    new("Vibration motors out", Group::Weight, &[GameCube, Nintendo, Xbox, PlayStation], Skill::Steady, 4, 30, Picture::Motor,
        "Without motors the pad is lighter and quiet, and a wireless one runs longer.",
        "Try it first with vibration switched off in the game. Keep the motors, and tape loose wires.", Some(Check::Live)),
    new("Cleaning the sticks", Group::Sticks, WITH_STICKS, Skill::None, 1, 10, Picture::Spray,
        "A little contact cleaner below the cap and some slow circles. Dust is a common reason for drift.",
        "Take out the cable or the battery first, and let everything dry before you play.", Some(Check::Sticks)),
    new("Settings in software", Group::Sticks, EVERY, Skill::None, 1, 10, Picture::Sliders,
        "Steam Input and the apps of the makers change deadzones, curves and buttons without a single tool.",
        "It only works where that software runs. Before a tournament, ask whether it is allowed.", Some(Check::Sticks)),
    new("Edge stick modules", Group::Sticks, &[PlayStation], Skill::None, 1, 5, Picture::Module,
        "The sticks of the DualSense Edge slide out as a unit. A worn one is changed in a minute, also for one with magnetic sensors.",
        "They fit the Edge and no other DualSense. Quality differs between makers, so measure them.", Some(Check::Sticks)),
    new("Another ball top", Group::Sticks, &[Arcade], Skill::None, 1, 5, Picture::Ball,
        "The ball on an arcade lever unscrews. There are bats, clear ones and heavy ones made of metal.",
        "Hold the shaft from below with a flat screwdriver while you turn.", Some(Check::Live)),
    new("Stick box grease", Group::Sticks, &[GameCube], Skill::Screwdriver, 3, 20, Picture::Drop,
        "A trace of the right grease inside the stick box makes the movement even and slows the wear.",
        "Use a grease that is safe for plastic, and keep it away from the sensors.", Some(Check::Sticks)),
    new("Lever springs and actuators", Group::Sticks, &[Arcade], Skill::Screwdriver, 3, 20, Picture::Coil,
        "A spring with another weight makes the lever firm or light. A larger actuator closes the switches earlier.",
        "Change one part at a time. A large actuator also makes the diagonals wider.", Some(Check::Live)),
    new("Softer stick spring", Group::Sticks, &[GameCube], Skill::Screwdriver, 4, 30, Picture::Coil,
        "Many find the original spring stiff, and it does not feel the same in every direction. An even one cures both.",
        "Quick on stick boxes of the type T3, but not worth it on the others. Measure the snapback again afterwards.", Some(Check::Sticks)),
    new("Card behind the Joy-Con stick", Group::Sticks, &[Nintendo], Skill::Screwdriver, 4, 20, Picture::Card,
        "A thin piece of card presses the worn contacts of the stick together again. That often calms the drift.",
        "It is a patch and not a cure. If it is too thick, the frame bends and presses on the battery.", Some(Check::Sticks)),
    new("Another Joy-Con stick", Group::Sticks, &[Nintendo], Skill::Screwdriver, 4, 30, Picture::Module,
        "The stick of a Joy-Con sits on a flat cable and comes out without solder. Magnetic ones fit as well.",
        "The latches of the flat cables are tiny. Lift them, and never pull on the cable.", Some(Check::Sticks)),
    new("Stronger N64 stick parts", Group::Sticks, &[Retro], Skill::Screwdriver, 4, 40, Picture::Gears,
        "Bowl and gears of steel or hard plastic last much longer than the originals.",
        "They need grease that is safe for plastic, and the fit differs between makers.", Some(Check::Sticks)),
    new("Heartbeat module", Group::Sticks, &[GameCube], Skill::Solder, 6, 45, Picture::Pulse,
        "Adjustable capacitors and resistors in one part. It calms the snapback and also the uneven signal of worn sensors.",
        "You have to tune it with a viewer for the signal. Boards with magnetic sensors do not need it.", Some(Check::Sticks)),
    new("Fresh stick sensors", Group::Sticks, &[GameCube], Skill::Solder, 6, 45, Picture::Chip,
        "Two small sensors with carbon tracks sit on every stick box. When they wear out, the value lags or jumps.",
        "New sensors usually have more snapback than old ones. Test that before you close the shell.", Some(Check::Sticks)),
    new("New key caps", Group::Buttons, &[Arcade], Skill::None, 1, 5, Picture::Caps,
        "Low, round or printed caps for box and leverless controllers. A puller lifts the old ones off.",
        "Look at the stem first. Caps for tall and for low switches rarely fit both.", Some(Check::Live)),
    new("Other arcade buttons", Group::Buttons, &[Arcade], Skill::Screwdriver, 2, 20, Picture::Keys,
        "Arcade buttons snap into the panel, and their cables are only plugged on. Common sizes are 24 and 30 mm.",
        "Measure the holes first. Pull on the plug and not on the cable.", Some(Check::Live)),
    new("Silent lever and buttons", Group::Buttons, &[Arcade], Skill::Screwdriver, 3, 30, Picture::Quiet,
        "Foam and rubber inside the buttons and soft switches in the lever take away most of the noise.",
        "The clear click goes away together with the noise. Try one button before you buy eight.", Some(Check::Live)),
    new("Steadier buttons", Group::Buttons, &[GameCube], Skill::Screwdriver, 3, 30, Picture::Wrap,
        "A strip of thin PTFE tape around a button takes away the play between button and shell.",
        "One layer too many, and the button sticks.", Some(Check::Live)),
    new("New bumper", Group::Buttons, &[Xbox], Skill::Screwdriver, 4, 40, Picture::Bumper,
        "LB and RB are one thin piece of plastic that can break after a fall. A new one clips in.",
        "The screws are Torx with a hole in the middle. Lift the side grips slowly with a flat pick.", Some(Check::Live)),
    new("Softer rubber pads", Group::Buttons, &[GameCube], Skill::Steady, 5, 40, Picture::Holes,
        "Small holes in the rubber lower the force of a press. The same works for the pads of the triggers.",
        "What is cut does not grow back. Keep a second set ready.", Some(Check::Live)),
    new("Bald buttons", Group::Buttons, &[GameCube], Skill::Steady, 5, 120, Picture::Bald,
        "The letters and sharp edges are sanded away, and then the button is polished. The thumb glides over it.",
        "Go from rough to very fine paper, and begin with a button that you can lose.", Some(Check::Live)),
    new("Joy-Con D-pad shell", Group::Buttons, &[Nintendo], Skill::Screwdriver, 5, 90, Picture::Cross,
        "A left shell with a real D-pad in place of the four single buttons.",
        "Everything moves over, with many tiny screws and flat cables. Take photos on the way.", Some(Check::Live)),
    new("Clicky bumpers", Group::Buttons, &[Xbox, PlayStation], Skill::Solder, 6, 60, Picture::Switch,
        "New switches below the shoulder buttons. Worn ones miss presses, and other sorts are lighter or louder.",
        "The switches are tiny and melt quickly. Heat them only for a short time.", Some(Check::Live)),
    new("Magnetic key switches", Group::Buttons, &[Arcade], Skill::Steady, 6, 90, Picture::Magnet,
        "Each key knows how far it is pressed, so you choose the point where it counts.",
        "Only a board with magnetic sensors can read them. Some events do not allow every feature.", Some(Check::Live)),
    new("Cast buttons and sticks", Group::Buttons, &[GameCube], Skill::Steady, 9, 600, Picture::Mold,
        "Colored resin in silicone molds, for buttons that nobody else has.",
        "Liquid resin is harmful. It takes gloves, a mask and fresh air. Finished sets are for sale as well.", Some(Check::Live)),
    new("Greased triggers", Group::Triggers, &[GameCube], Skill::Screwdriver, 3, 20, Picture::Drop,
        "A very thin layer of grease inside the trigger tube makes the way smooth and quiet.",
        "If you can see the grease, it is too much.", Some(Check::Live)),
    new("Rounded triggers", Group::Triggers, &[GameCube], Skill::Screwdriver, 3, 20, Picture::Extender,
        "Cast triggers with softer edges, which lie better below the finger.",
        "They are made by hand. One can sit tighter than the next.", Some(Check::Live)),
    new("New adaptive triggers", Group::Triggers, &[PlayStation], Skill::Screwdriver, 5, 45, Picture::Gears,
        "The gears behind L2 and R2 of the DualSense can break. The whole unit can be replaced.",
        "There are several versions. Compare the model on the label before you order.", Some(Check::Live)),
    new("Digital triggers", Group::Triggers, &[GameCube], Skill::Solder, 5, 45, Picture::Hair,
        "The click at the end also sends a fixed analog value. Smash Ultimate only looks at that value, so trigger plugs need it there.",
        "PhobGCC boards do the same with a setting.", Some(Check::Live)),
    new("Keyboard switch triggers", Group::Triggers, &[GameCube], Skill::Solder, 7, 120, Picture::Keyswitch,
        "A keyboard switch replaces the whole trigger. The way is short, and the press is clear.",
        "It needs printed parts, and the trigger is only on or off then. Light shields are gone.", Some(Check::Live)),
    new("Stickers and skins", Group::Shell, EVERY, Skill::None, 2, 20, Picture::Skin,
        "Cut film with a pattern. It sticks without tools and comes off again.",
        "Clean the plastic with alcohol first. A little warm air helps at the curves.", None),
    new("DualSense front plate", Group::Shell, &[PlayStation], Skill::None, 2, 10, Picture::Shell,
        "The dark part around the sticks is only clipped on, and there are new ones in every color.",
        "The clips are thin. Go around slowly with a plastic pick.", None),
    new("Picture and clear plate", Group::Shell, &[Arcade], Skill::Screwdriver, 3, 45, Picture::Art,
        "Your own picture below a clear plate, on the top of an arcade stick.",
        "Print it in the exact size, and cut the holes with a fresh blade.", None),
    new("Metal Joy-Con locks", Group::Shell, &[Nintendo], Skill::Screwdriver, 4, 30, Picture::Latch,
        "The small plastic lock wears down, and the Joy-Con slides off the console. A metal one holds again.",
        "A tiny spring wants to escape. Open it over a towel.", None),
    new("Tinted shell", Group::Shell, &[GameCube], Skill::Steady, 4, 60, Picture::Brush,
        "Clear paint on the inside of a clear shell. The outside stays smooth and cannot chip.",
        "Cover the posts and the screw holes, and let it dry for a day.", None),
    new("Whiter plastic", Group::Shell, &[GameCube, Retro], Skill::Steady, 4, 600, Picture::Light,
        "Hydrogen peroxide takes the yellow out of old white and clear shells.",
        "It burns skin and eyes, so wear gloves and glasses. The plastic can get more brittle.", None),
    new("Firmware update", Group::Boards, &[Nintendo, Xbox, PlayStation, Arcade], Skill::None, 1, 5, Picture::Update,
        "Makers repair delay, drift and dropped connections in software. The app or the console installs it.",
        "Leave the cable in until it is done, and measure before and after.", Some(Check::Device)),
    new("Rechargeable cells", Group::Boards, &[Xbox], Skill::None, 1, 1, Picture::Battery,
        "Xbox pads take two AA cells. Rechargeable ones or a pack pay for themselves quickly.",
        "Packs without a known name often hold less than they promise.", Some(Check::Device)),
    new("USB socket in the case", Group::Boards, &[Arcade], Skill::Screwdriver, 2, 15, Picture::Port,
        "A metal socket in the wall of the arcade stick. The cable plugs in from outside and is quick to change.",
        "Measure the hole. Not every case has room for it.", Some(Check::Device)),
    new("Faster USB polling", Group::Boards, &[GameCube], Skill::None, 3, 15, Picture::Speed,
        "With a special driver, the PC can ask a GameCube adapter 1000 instead of 125 times per second.",
        "Some setups ask you to switch off memory integrity in Windows, and that lowers your protection. Do not do that just for this.", Some(Check::Latency)),
    new("Small screen", Group::Boards, &[Arcade], Skill::Steady, 4, 30, Picture::Screen,
        "A tiny display for GP2040-CE boards that shows the mode and every press.",
        "Look first whether your board has a connector for it.", Some(Check::Live)),
    new("Cord cable", Group::Boards, &[GameCube], Skill::Solder, 5, 120, Picture::Cable,
        "Woven cord takes the place of the rubber around the wires. It is light, soft and comes in every color.",
        "Cord with metal threads often does not fit over the wires.", Some(Check::Device)),
    new("Cable with a plug", Group::Boards, &[GameCube, Arcade], Skill::Solder, 6, 60, Picture::Aviator,
        "A round plug right at the controller, so that the cable can be changed without opening anything.",
        "Check every pin for a short before it goes into a console.", Some(Check::Device)),
    new("USB inside an old pad", Group::Boards, &[Retro], Skill::Solder, 6, 90, Picture::Board,
        "A small board turns NES, SNES or Mega Drive pads into USB pads.",
        "The pad then no longer fits its console. An adapter outside leaves it as it is.", Some(Check::Device)),
    new("New headphone socket", Group::Boards, &[Xbox, PlayStation], Skill::Solder, 6, 60, Picture::Socket,
        "A worn socket crackles or plays on one side only. A new one costs very little.",
        "Try other headphones and clean the socket first.", None),
    new("Phone holder", Group::Weight, MODERN, Skill::None, 1, 1, Picture::Phone,
        "Holds a phone above the controller, for games on the move.",
        "The pad gets heavy at the top. Take breaks, because the wrists notice.", None),
    new("More weight", Group::Weight, WITH_STICKS, Skill::Steady, 3, 30, Picture::Weight,
        "Flat pieces of steel in the handles give a light pad a calm balance.",
        "Keep metal away from the board and the battery, and glue it down so that nothing rattles.", None),
    new("New vibration motors", Group::Weight, &[GameCube, Xbox, PlayStation], Skill::Solder, 5, 30, Picture::Hum,
        "A motor that rattles or stands still is swapped for a new one of the same size.",
        "Note the color of the wires and on which side the heavy one sits.", Some(Check::Live)),
];

/// Pages that sell, build or explain. Name, address and what is there.
pub const PLACES: [(&str, &str, &str); 12] = [
    ("Etsy", "https://www.etsy.com/search?q=custom+controller", "Many single makers. Good for shells, caps, notched GameCube controllers and finished Phobs."),
    ("CustomG.cc vendors", "https://customg.cc/vendors", "The list of builders and sellers that the GameCube modding community keeps."),
    ("DOL-003 modders", "https://dol-003.info/modders", "Another directory of modders, together with a large collection of guides."),
    ("Sparkplate", "https://www.sparkplatemelee.com", "Front shells for the GameCube controller with notches from the mold."),
    ("PhobGCC", "https://phobgcc.com", "How to build, calibrate and use a Phob, written by the people who design it."),
    ("Hand Held Legend", "https://handheldlegend.com", "Home of the GC Ultimate and of parts for old handhelds and controllers."),
    ("8BitDo", "https://shop.8bitdo.com", "Kits that make NES, SNES, N64 and GameCube controllers wireless."),
    ("GuliKit", "https://www.gulikit.com", "Hall and TMR modules for Joy-Con, Xbox, PlayStation and handheld PCs."),
    ("eXtremeRate", "https://extremerate.com", "Shells, back buttons and clicky kits for modern controllers, with a video for each one."),
    ("iFixit", "https://www.ifixit.com/Device/Game_Controller", "Step by step guides for opening and repairing nearly every controller."),
    ("Calibration page", "https://dualshock-tools.github.io", "Sets center and range of DualShock 4 and DualSense sticks in Chrome or Edge."),
    ("GP2040-CE", "https://gp2040-ce.info", "Firmware and instructions for your own arcade stick or leverless controller."),
];

/// What to ask a seller, with the reason.
pub const QUESTIONS: [(&str, &str); 7] = [
    ("Are the photos of your own work?", "Pictures from other shops are the most common warning sign."),
    ("Which board and which sticks are inside?", "\"Hall effect\" alone says little. Ask for the maker and the model."),
    ("Were the notches measured on this controller?", "A notch at the wrong angle is worse than none."),
    ("Is the shell original or a copy?", "Both can be good, but the price should show it."),
    ("What happens if something breaks?", "A mod nearly always ends the warranty of the maker, so the modder's word counts."),
    ("How long does it take?", "Good builders often have a waiting list of weeks."),
    ("Is it allowed where I play?", "Rules differ between games and events. The organizer decides, not the shop."),
];

pub const STEPS: [(&str, &str); 8] = [
    ("Measure first", "Save the values of your controller on the page Before and after. Then you know what the mod changed."),
    ("Is it only dirty?", "Compressed air and a little contact cleaner cure many sticks. That costs nothing."),
    ("Find the exact model", "Look for the number on the label and on the board. Parts often fit one revision only."),
    ("Get real tools", "A screwdriver that fits, a plastic pick and tweezers. Game pads use Phillips, tri-wing or Torx with a hole."),
    ("Unplug everything", "Take out the cable and the battery before you touch the board."),
    ("Take photos", "One after every step. They show later where that small spring was."),
    ("Test while it is open", "Connect the pad before the last screw goes in, and press every button once."),
    ("Keep the old parts", "In a small bag with a name on it. Someday you may want to go back."),
];

/// Measurements of one controller at one moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    pub day: String,
    pub rate: Option<f32>,
    pub sticks: [StickReading; 2],
    pub triggers: [f32; 2],
}

/// Shares of the full way, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickReading {
    /// Distance from the center after letting go.
    pub rest: Option<f32>,
    /// Mean way to the edge.
    pub reach: Option<f32>,
    /// Mean difference from an even circle.
    pub uneven: Option<f32>,
    /// The largest usual swing over the center.
    pub snapback: Option<f32>,
}

impl StickReading {
    pub fn of(s: &StickTracker) -> Self {
        let report = Some(&s.ring_test).filter(|r| r.coverage() > 0.9).and_then(RingTest::report);
        Self {
            rest: s.rest.map(|r| r.magnitude()),
            reach: report.as_ref().map(|r| r.average),
            uneven: report.as_ref().map(|r| r.uneven),
            snapback: s.snapback.worst().map(|w| w.1),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Better, worse or the same, seen from the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Same,
    Better,
    Worse,
}

/// `margin` is what two measurements of the same controller differ anyway.
pub fn change(before: f32, now: f32, margin: f32, more_is_better: bool) -> Change {
    match now - before {
        d if d.abs() <= margin => Change::Same,
        d if (d > 0.0) == more_is_better => Change::Better,
        _ => Change::Worse,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The saved values by controller model.
    pub before: BTreeMap<String, Reading>,
    pub sort: Sort,
    /// Hides everything that needs a soldering iron.
    pub no_solder: bool,
}

pub fn day(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

/// The mods for a kind of pad and a group that contain the searched words.
pub fn find(pad: Option<Kind>, group: Option<Group>, words: &str) -> Vec<&'static Mod> {
    let words = words.to_lowercase();
    MODS.iter()
        .filter(|m| pad.is_none_or(|p| m.pads.contains(&p)) && group.is_none_or(|g| m.group == g))
        .filter(|m| {
            let all = format!("{} {} {} {} {}", m.name, m.what, m.care, m.skill.name(), m.difficulty()).to_lowercase();
            words.split_whitespace().all(|w| all.contains(w))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Stick;

    #[test]
    fn everything_the_user_asked_for_can_be_found() {
        for word in ["phobgcc", "tactile z", "mouse click", "tmr", "hall effect", "trigger plugs", "notches", "sparkplate", "vibration motors"] {
            assert!(!find(None, None, word).is_empty(), "{word}");
        }
        assert!(PLACES.iter().any(|p| p.0 == "Etsy"));
        assert_eq!(find(None, None, "").len(), MODS.len());
        assert!(find(None, None, "no such mod at all").is_empty());
    }

    #[test]
    fn every_filter_has_mods_and_names_are_unique() {
        for (group, _) in Group::ALL {
            assert!(!find(None, Some(group), "").is_empty());
        }
        for (pad, _) in Kind::ALL {
            assert!(find(Some(pad), None, "").len() >= 5, "{pad:?}");
        }
        let names: std::collections::BTreeSet<_> = MODS.iter().map(|m| m.name).collect();
        assert_eq!(names.len(), MODS.len());
        assert!(PLACES.iter().all(|p| p.1.starts_with("https://")));
    }

    #[test]
    fn difficulty_fits_the_tools_and_sorts() {
        for m in &MODS {
            assert!((1..=10).contains(&m.level) && m.minutes > 0, "{}", m.name);
            match m.skill {
                Skill::None => assert!(m.level <= 3, "{}", m.name),
                Skill::Screwdriver => assert!((2..=5).contains(&m.level), "{}", m.name),
                Skill::Steady => assert!(m.level >= 3, "{}", m.name),
                Skill::Solder => assert!(m.level >= 5, "{}", m.name),
            }
        }
        for (sort, name) in Sort::ALL {
            let mut list = find(None, None, "");
            sort.apply(&mut list);
            assert_eq!(list.len(), MODS.len());
            // Each heading appears only once.
            let mut headings: Vec<_> = list.iter().filter_map(|m| sort.heading(m)).collect();
            headings.dedup();
            let all = headings.len();
            headings.sort_unstable();
            headings.dedup();
            assert_eq!(headings.len(), all, "{name}");
            match sort {
                Sort::Easiest => assert!(list.windows(2).all(|m| m[0].level <= m[1].level)),
                Sort::Hardest => assert!(list.windows(2).all(|m| m[0].level >= m[1].level)),
                Sort::Quickest => assert!(list.windows(2).all(|m| m[0].minutes <= m[1].minutes)),
                _ => {}
            }
        }
        assert_eq!((MODS[0].difficulty(), MODS[0].time()), ("Hard", "2 h".to_owned()));
    }

    #[test]
    fn a_change_needs_more_than_noise() {
        assert_eq!(change(0.10, 0.11, 0.02, false), Change::Same);
        assert_eq!(change(0.10, 0.02, 0.02, false), Change::Better);
        assert_eq!(change(125.0, 1000.0, 10.0, true), Change::Better);
        assert_eq!(change(1.0, 0.8, 0.02, true), Change::Worse);
    }

    #[test]
    fn a_reading_only_has_what_was_measured() {
        let mut s = StickTracker::default();
        assert!(StickReading::of(&s).is_empty());
        for i in 0..=720 {
            let g = (i as f32).to_radians();
            s.ring_test.update(Stick { x: g.cos() * 0.98, y: g.sin() * 0.98 });
        }
        let r = StickReading::of(&s);
        assert!((r.reach.unwrap() - 0.98).abs() < 0.01 && r.uneven.unwrap() < 0.01);
        assert_eq!((r.rest, r.snapback), (None, None));
        let all = Settings { before: [("045E:0B12".to_owned(), Reading { rate: Some(250.0), ..Default::default() })].into(), sort: Sort::Name, no_solder: true };
        assert_eq!(serde_json::from_str::<Settings>(&serde_json::to_string(&all).unwrap()).unwrap(), all);
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(), Settings::default());
    }
}
