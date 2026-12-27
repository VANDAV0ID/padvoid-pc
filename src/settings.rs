//! Everything the user can change. Saved as readable JSON.

use crate::drill::Best;
use crate::hotkeys::Binding;
use crate::actions::Action;
use crate::layouts::PadChoice;
pub use crate::layouts::Shape;
use crate::model::btn;
use crate::paths;
use crate::smash::{Game, ScaleChoice};
use crate::special::Theme;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

pub type Rgb = [u8; 3];

pub const DEFAULT_MAIN: Rgb = [4, 6, 11];
pub const DEFAULT_ACCENT: Rgb = [47, 125, 255];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// English, whatever the system speaks, until someone chooses another one.
    pub language: crate::lang::Lang,
    pub looks: Looks,
    pub parts: Parts,
    pub function: Function,
    pub hotkeys: Hotkeys,
    pub online: Online,
    pub viewer: Viewer,
    pub key_viewer: KeyViewer,
    pub reaction: crate::reaction::Records,
    pub smash: Smash,
    pub speedrun: crate::speedrun::Settings,
    pub speedtech: crate::speedtech::Settings,
    pub keyboard: crate::keys::Settings,
    pub mouse: crate::mouse::Settings,
    pub mods: crate::mods::Settings,
    pub special: Special,
    /// The chosen layout and buttons, by controller model.
    pub pads: BTreeMap<String, PadChoice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    pub main: Rgb,
    pub accent: Rgb,
    /// Color of the drawn controller. `None` follows the main color.
    pub body: Option<Rgb>,
    /// Colored letters and symbols on the face buttons, as on the real controllers.
    pub real_button_colors: bool,
    pub radius: u8,
    pub scale: f32,
    /// Share of the stick card that the circle may fill.
    pub stick_size: f32,
    pub outline_width: f32,
    /// How many past positions trail behind the stick. 0 is off.
    pub trail: u16,
    pub glow: bool,
    /// Lets the accent color wander through the rainbow.
    pub cycle: bool,
    /// Seconds for one round.
    pub cycle_s: f32,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            main: DEFAULT_MAIN,
            accent: DEFAULT_ACCENT,
            body: None,
            real_button_colors: false,
            radius: 18,
            scale: 1.0,
            stick_size: 1.0,
            outline_width: 2.5,
            trail: 40,
            glow: true,
            cycle: false,
            cycle_s: 20.0,
        }
    }
}

/// Which parts of the window are shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub sticks_tab: bool,
    pub smash_tab: bool,
    pub controller: bool,
    pub layout_menu: bool,
    pub vibration: bool,
    pub polling: bool,
    pub triggers: bool,
    pub sticks: bool,
    pub gates: bool,
    pub stick_details: bool,
    pub directions: bool,
    pub checks: bool,
    pub functions: bool,
    pub gyro: bool,
    pub gyro_tab: bool,
    pub buttons: bool,
    pub voltage: bool,
    pub bit_depth: bool,
    pub data_rate: bool,
    pub lab: bool,
    pub latency_tab: bool,
    pub device_tab: bool,
    pub raw_report: bool,
    pub offline: bool,
    pub usb_port: bool,
    /// The chip that counts results out of the ordinary.
    pub notes: bool,
    pub snapback: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            sticks_tab: true,
            smash_tab: true,
            controller: true,
            layout_menu: true,
            vibration: true,
            polling: true,
            triggers: true,
            sticks: true,
            gates: true,
            stick_details: true,
            directions: true,
            checks: true,
            functions: true,
            gyro: true,
            gyro_tab: true,
            buttons: true,
            voltage: true,
            bit_depth: true,
            data_rate: true,
            lab: true,
            latency_tab: true,
            device_tab: true,
            raw_report: true,
            offline: true,
            usb_port: true,
            notes: true,
            snapback: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Function {
    /// Seconds of movement in the polling rate average.
    pub rate_window_s: f32,
    /// Seconds between updates of the shown polling rate.
    pub rate_refresh_s: f32,
    /// Supply voltage assumed for the calculated signal voltages.
    pub voltage: f32,
    pub correct_gyro_drift: bool,
    /// Width of the aiming test, in degrees.
    pub aim_width: f32,
    pub on_top: bool,
    /// Strength of the strong left and the weak right motor from 0 to 1.
    pub vibration: [f32; 2],
}

impl Default for Function {
    fn default() -> Self {
        Self { rate_window_s: 5.0, rate_refresh_s: 1.0, voltage: 3.3, correct_gyro_drift: true, aim_width: 40.0, on_top: false, vibration: [0.75; 2] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub enabled: bool,
    /// Seconds a combination on the controller must be held.
    pub hold_s: f32,
    pub bindings: BTreeMap<Action, Binding>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        let key = |a, k: &str| (a, Binding { keys: k.parse().ok(), pad: Vec::new() });
        Self {
            enabled: true,
            hold_s: 0.8,
            // Ctrl+Alt is AltGr on many keyboards and would block typing, so it is not used here.
            bindings: [
                key(Action::ToggleViewer, "Ctrl+Shift+F6"),
                key(Action::NextController, "Ctrl+Shift+F7"),
                key(Action::ResetReadings, "Ctrl+Shift+F8"),
                key(Action::ShowWindow, "Ctrl+Shift+F9"),
                key(Action::Disconnect, "Ctrl+Shift+F10"),
                key(Action::ToggleKeyViewer, "Ctrl+Shift+F11"),
            ]
            .into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Online {
    pub gamepadla: bool,
    pub gamepadcontroller: bool,
    /// Ask GitHub for a newer PadVoid.
    pub updates: bool,
    /// Download it and use it from the next start on.
    pub install: bool,
    /// Gamepadla page chosen by hand, by controller. An empty value means "none of them".
    pub models: BTreeMap<String, String>,
}

impl Default for Online {
    fn default() -> Self {
        Self { gamepadla: true, gamepadcontroller: true, updates: true, install: true, models: BTreeMap::new() }
    }
}

/// The tab for the Super Smash Bros. games.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Smash {
    pub game: Game,
    pub character: String,
    /// The character in Project+.
    pub plus: String,
    /// The characters in Smash 64, Brawl, Smash 4 and Ultimate.
    pub smash64: String,
    pub brawl: String,
    pub smash4: String,
    pub ultimate: String,
    pub scale: ScaleChoice,
    pub jump: Vec<u8>,
    pub dodge: Vec<u8>,
    pub grab: Vec<u8>,
    pub attack: Vec<u8>,
    pub special: Vec<u8>,
    /// Melee with the Universal Controller Fix. Project+ always has its shield drop.
    pub ucf: bool,
    /// The drill that is open.
    pub drill: String,
    /// Shines in one round of multishine.
    pub shines: u8,
    pub best: BTreeMap<String, Best>,
}

impl Smash {
    pub fn character(&self) -> &str {
        match self.game {
            Game::Smash64 => &self.smash64,
            Game::Melee => &self.character,
            Game::Brawl => &self.brawl,
            Game::ProjectPlus => &self.plus,
            Game::Smash4 => &self.smash4,
            Game::Ultimate => &self.ultimate,
        }
    }

    pub fn choose(&mut self, character: &str) {
        *match self.game {
            Game::Smash64 => &mut self.smash64,
            Game::Melee => &mut self.character,
            Game::Brawl => &mut self.brawl,
            Game::ProjectPlus => &mut self.plus,
            Game::Smash4 => &mut self.smash4,
            Game::Ultimate => &mut self.ultimate,
        } = character.to_owned();
    }

    /// The buttons in the order of the actions in [`crate::practice`].
    pub fn map(&self) -> Vec<Vec<u8>> {
        [&self.jump, &self.grab, &self.attack, &self.special, &self.dodge].map(Clone::clone).into()
    }
}

impl Default for Smash {
    fn default() -> Self {
        Self {
            game: Game::Melee,
            character: "Fox".into(),
            plus: "Fox".into(),
            smash64: "Fox".into(),
            brawl: "Fox".into(),
            smash4: "Fox".into(),
            ultimate: "Fox".into(),
            scale: ScaleChoice::Auto,
            jump: vec![btn::WEST, btn::NORTH],
            dodge: vec![btn::L2, btn::R2],
            grab: vec![btn::R1],
            attack: vec![btn::SOUTH],
            special: vec![btn::EAST],
            ucf: true,
            drill: String::new(),
            shines: 3,
            best: BTreeMap::new(),
        }
    }
}

/// Themes for seasons and holidays. They cover the own colors without changing them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Special {
    pub theme: Option<Theme>,
    /// Picks the theme that fits today's date.
    pub calendar: bool,
    pub decorations: bool,
    pub moving: bool,
    /// How many decorations there are, from 0 to 1.
    pub amount: f32,
    /// Norwegian remarks in the Norwegian theme.
    pub jokes: bool,
    /// The same for the themes of games, movies, countries and memes.
    pub smash_jokes: bool,
}

impl Default for Special {
    fn default() -> Self {
        Self { theme: None, calendar: false, decorations: true, moving: true, amount: 0.5, jokes: true, smash_jokes: true }
    }
}

/// The separate window for OBS.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Viewer {
    pub background: Rgb,
    pub body: Rgb,
    pub line: Rgb,
    pub parts: Rgb,
    pub accent: Rgb,
    pub shape: Shape,
    pub filled: bool,
    /// Dark buttons in the compact layouts instead of empty ones.
    pub dark_compact: bool,
    pub outline_width: f32,
    pub real_button_colors: bool,
    pub stick_paths: bool,
    pub controller: bool,
    pub big_sticks: bool,
    /// A controller that turns like the real one, for those with a gyroscope.
    pub gyro: bool,
    /// Position of both sticks as numbers.
    pub stick_values: bool,
    /// Clicks per second of the button that is clicked the most.
    pub clicks: bool,
    pub inputs_per_minute: bool,
    pub border: bool,
    pub on_top: bool,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            background: [0, 255, 0],
            body: [34, 44, 66],
            line: [104, 128, 176],
            parts: [12, 17, 28],
            accent: DEFAULT_ACCENT,
            shape: Shape::Auto,
            filled: true,
            dark_compact: false,
            outline_width: 2.5,
            real_button_colors: false,
            stick_paths: false,
            controller: true,
            big_sticks: false,
            gyro: false,
            stick_values: true,
            clicks: true,
            inputs_per_minute: true,
            border: true,
            on_top: false,
        }
    }
}

/// The other window for OBS, with the keyboard and the mouse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyViewer {
    pub background: Rgb,
    pub keys: Rgb,
    pub body: Rgb,
    pub line: Rgb,
    pub letters: Rgb,
    pub accent: Rgb,
    pub outline_width: f32,
    pub keyboard: bool,
    pub mouse: bool,
    pub set: crate::keys::KeySet,
    /// The mouse stands to the left of the keys.
    pub mouse_left: bool,
    /// How deep each key is, for keyboards that say so.
    pub depth: bool,
    /// A ring in the mouse that shows where it moves.
    pub movement: bool,
    pub movement_scale: f32,
    pub per_second: bool,
    pub per_minute: bool,
    pub clicks: bool,
    pub speed: bool,
    pub border: bool,
    pub on_top: bool,
}

impl Default for KeyViewer {
    fn default() -> Self {
        Self {
            background: [0, 255, 0],
            keys: [16, 23, 38],
            body: [34, 44, 66],
            line: [104, 128, 176],
            letters: [222, 232, 252],
            accent: DEFAULT_ACCENT,
            outline_width: 2.0,
            keyboard: true,
            mouse: true,
            set: Default::default(),
            mouse_left: false,
            depth: true,
            movement: true,
            movement_scale: 1.0,
            per_second: false,
            per_minute: false,
            clicks: false,
            speed: false,
            border: true,
            on_top: false,
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        paths::config().map(|d| d.join("settings.json"))
    }

    /// Reads the settings. A damaged file is set aside and replaced by the defaults.
    pub fn load() -> Self {
        let Some(path) = Self::path() else { return Self::default() };
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        match Self::parse(&text) {
            Ok(s) => s,
            Err(_) => {
                let _ = std::fs::rename(&path, path.with_extension("damaged.json"));
                Self::default()
            }
        }
    }

    /// A value that this version does not know, such as a theme that is gone, only resets itself.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut s: Self = match serde_json::from_str(text) {
            Ok(s) => s,
            Err(_) => {
                let mut all: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
                Self::drop_unknown(&mut all)?;
                serde_json::from_value(all).map_err(|e| e.to_string())?
            }
        };
        s.limit();
        Ok(s)
    }

    /// Tries each value on its own and removes those that cannot be read.
    fn drop_unknown(all: &mut serde_json::Value) -> Result<(), String> {
        use serde_json::Value;
        let good = |section: &str, value: Value| serde_json::from_value::<Self>(serde_json::json!({ section: value })).is_ok();
        let sections = all.as_object_mut().ok_or("The settings are not a list of names and values.")?;
        sections.retain(|section, value| {
            if let Value::Object(values) = value {
                values.retain(|name, v| good(section, serde_json::json!({ name: v.clone() })));
            }
            good(section, value.clone())
        });
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("There is no folder for settings.")?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        paths::write(&path, &text).map_err(|e| format!("Settings could not be saved: {e}"))
    }

    /// Values from a hand-edited file could otherwise make the window unusable.
    fn limit(&mut self) {
        let fix = |v: &mut f32, lo: f32, hi: f32, default: f32| {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { default };
        };
        let l = &mut self.looks;
        l.radius = l.radius.min(28);
        fix(&mut l.scale, 0.7, 1.6, 1.0);
        fix(&mut l.stick_size, 0.6, 1.0, 1.0);
        fix(&mut l.outline_width, 1.0, 6.0, 2.5);
        l.trail = l.trail.min(200);
        fix(&mut l.cycle_s, 4.0, 120.0, 20.0);
        let f = &mut self.function;
        fix(&mut f.rate_window_s, 1.0, 30.0, 5.0);
        fix(&mut f.rate_refresh_s, 0.2, 5.0, 1.0);
        fix(&mut f.voltage, 1.0, 5.5, 3.3);
        fix(&mut f.aim_width, 20.0, 90.0, 40.0);
        self.speedtech.repair();
        fix(&mut self.hotkeys.hold_s, 0.2, 3.0, 0.8);
        fix(&mut self.viewer.outline_width, 1.0, 8.0, 2.5);
        fix(&mut self.key_viewer.outline_width, 1.0, 6.0, 2.0);
        fix(&mut self.key_viewer.movement_scale, 0.2, 5.0, 1.0);
        for v in &mut f.vibration {
            fix(v, 0.0, 1.0, 0.75);
        }
        fix(&mut self.special.amount, 0.0, 1.0, 0.5);
        fix(&mut self.keyboard.travel, 2.0, 5.0, 4.0);
        fix(&mut self.mouse.sens, 0.001, 100.0, 1.0);
        fix(&mut self.mouse.ruler, 2.0, 40.0, 10.0);
        self.mouse.dpi = self.mouse.dpi.clamp(50, 50_000);
        self.mouse.game = self.mouse.game.min(crate::mouse::GAMES.len() - 1);
        self.smash.shines = self.smash.shines.clamp(2, 5);
        for b in self.smash.jump.iter_mut().chain(&mut self.smash.dodge) {
            *b = (*b).min(btn::COUNT - 1);
        }
        for b in self.pads.values_mut().flat_map(|p| p.buttons.values_mut()) {
            *b = (*b).min(btn::COUNT - 1);
        }
    }
}

/// The current settings, readable from every thread.
#[derive(Clone, Default)]
pub struct Shared(Arc<RwLock<Settings>>);

impl Shared {
    pub fn new(s: Settings) -> Self {
        Self(Arc::new(RwLock::new(s)))
    }

    pub fn get(&self) -> Settings {
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn set(&self, s: Settings) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = s;
    }

    pub fn read<T>(&self, f: impl FnOnce(&Settings) -> T) -> T {
        f(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving() {
        let mut s = Settings::default();
        s.looks.accent = [255, 0, 90];
        s.looks.body = Some([200, 200, 200]);
        s.parts.gyro = false;
        s.special.theme = Some(Theme::Norway);
        let pad = PadChoice { shape: Shape::Cubstraption, fighting: true, buttons: [(220, 4)].into(), ..Default::default() };
        s.pads.insert("0738:4726:Pico".into(), pad);
        s.hotkeys.bindings.insert(Action::Vibrate, Binding { keys: None, pad: vec![8, 9] });
        s.online.models.insert("0738:4726:Pico".into(), "flydigi-vader-5-pro".into());
        let text = serde_json::to_string_pretty(&s).unwrap();
        assert_eq!(Settings::parse(&text).unwrap(), s);
        assert!(text.contains("Ctrl+Shift+F6"), "hotkeys stay readable: {text}");
    }

    #[test]
    fn old_partial_and_extreme_files_still_load() {
        assert_eq!(Settings::parse("{}").unwrap(), Settings::default());
        let s = Settings::parse(r#"{"looks":{"scale":90.0,"accent":[1,2,3]},"unknown":1}"#).unwrap();
        assert_eq!((s.looks.scale, s.looks.accent, s.looks.main), (1.6, [1, 2, 3], DEFAULT_MAIN));
        assert!(Settings::parse("{").is_err());
        // A theme that is gone must not take the other settings with it.
        let s = Settings::parse(r#"{"special":{"theme":"Bomboclat","amount":0.25},"looks":{"scale":1.2}}"#).unwrap();
        assert_eq!((s.looks.scale, s.special.amount), (1.2, 0.25));
    }
}
