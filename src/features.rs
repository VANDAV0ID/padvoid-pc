//! What each kind of controller can do, so that the test adapts to the controller.
//!
//! The descriptions come from the controller list on gamepadcontroller.com. A copy is built in,
//! and the app reads the current list from the site when that source is switched on.

use crate::metrics::Live;
use crate::model::{DeviceInfo, Family, InputApi, ReportMode, btn};
use crate::net::{self, Piece};
use std::time::Duration;

pub const SITE: &str = "https://gamepadcontroller.com/";
const MONTH: Duration = Duration::from_secs(30 * 24 * 3600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    /// The site's rating of how much a browser can test.
    pub rating: String,
    pub functions: Vec<String>,
}

const BUILT_IN: &[(&str, &str, &[&str])] = &[
    ("Xbox Series X|S Controller", "Full", &["Standard mapping", "Impulse triggers (haptic)", "Share button", "USB-C + Bluetooth 5.0", "Up to 125Hz polling"]),
    ("Xbox One Controller", "Full", &["Standard mapping", "Rumble (dual motor)", "USB + Bluetooth (later revisions)", "XInput mode"]),
    ("Xbox 360 Controller", "Full", &["Standard mapping", "Rumble", "Wired only (USB)", "Legacy XInput"]),
    ("Xbox Elite Series 2", "Full", &["Extra paddles mapped as buttons", "Standard mapping base", "Bluetooth + USB-C"]),
    ("DualSense (PS5)", "Mostly Full", &["Standard mapping", "Adaptive triggers (read as analog)", "Haptic feedback (dual-rumble in browser)", "Gyro (not exposed by Gamepad API)", "USB-C + Bluetooth"]),
    ("DualShock 4 (PS4)", "Full", &["Standard mapping", "Dual rumble", "Touchpad (1 button in browser)", "USB + Bluetooth", "Share button"]),
    ("DualShock 3 (PS3)", "Partial", &["Limited \u{2014} may require DS4Windows or Bluetooth driver", "Pressure-sensitive buttons not exposed"]),
    ("Switch Pro Controller", "Full (USB)", &["Standard mapping (via USB)", "Bluetooth may need pairing mode", "Rumble (basic dual-motor)", "Gyro (not Gamepad API)"]),
    ("Joy-Con (L+R paired)", "Partial", &["Buttons and sticks", "Rumble (HD)", "Gyro not via Gamepad API", "Each Joy-Con as separate controller"]),
    ("8BitDo Controllers", "Full (XInput)", &["XInput mode recommended", "Most buttons mapped correctly", "Rumble supported in XInput mode"]),
    ("GameSir Controllers", "Full (XInput)", &["XInput mode recommended", "Broad compatibility"]),
    ("Generic USB Gamepads", "Varies", &["Variable button mapping", "May not follow Standard Gamepad layout", "All axes and buttons shown in raw view"]),
    ("Arcade Sticks", "Varies", &["Buttons and joystick axes work", "No rumble", "Mapping may differ by model"]),
];

pub fn built_in() -> Vec<Profile> {
    BUILT_IN
        .iter()
        .map(|(n, r, f)| Profile {
            name: (*n).into(),
            rating: (*r).into(),
            functions: f.iter().map(|x| (*x).into()).collect(),
        })
        .collect()
}

/// Which entry of the list describes this controller.
pub fn profile_for<'a>(info: &DeviceInfo, list: &'a [Profile]) -> Option<&'a Profile> {
    let name = info.name.to_ascii_lowercase();
    let key = if info.form.is_some_and(|f| f.to_ascii_lowercase().contains("arcade")) {
        "Arcade Stick"
    } else if name.contains("8bitdo") || info.vid == Some(0x2DC8) {
        "8BitDo"
    } else if name.contains("gamesir") || info.vid == Some(0x3537) {
        "GameSir"
    } else {
        match info.family {
            Family::XboxSeries => "Xbox Series",
            Family::XboxOne => "Xbox One",
            Family::Xbox360 => "Xbox 360",
            Family::XboxElite => "Xbox Elite",
            Family::DualSense | Family::DualSenseEdge => "DualSense",
            Family::DualShock4 => "DualShock 4",
            Family::DualShock3 => "DualShock 3",
            Family::SwitchPro => "Switch Pro",
            Family::JoyCon => "Joy-Con",
            Family::Generic | Family::XInputCompatible | Family::BoxController | Family::GameCube | Family::GcUltimate => "Generic",
            _ => return None,
        }
    };
    list.iter().find(|p| p.name.starts_with(key))
}

/// Reads the list from the site. Blocks, so call it from a worker thread.
///
/// The site's robots.txt allows ordinary programs and asks for a pause between requests.
pub fn fetch() -> Result<Vec<Profile>, String> {
    let text = net::cached_as("gamepadcontroller-list.json", &format!("{SITE}sitemap-index.xml"), MONTH, |index| {
        let pause = || std::thread::sleep(Duration::from_millis(1100));
        let mut pages = Vec::new();
        for map in locations(index).into_iter().take(3) {
            pause();
            pages.extend(locations(&net::download(&map)?));
        }
        let likely = ["compatib", "supported", "controllers"];
        pages.retain(|p| likely.iter().any(|k| p.to_ascii_lowercase().contains(k)));
        pages.sort_by_key(String::len);
        for page in pages.iter().take(4) {
            pause();
            let list = parse(&net::download(page)?);
            if list.len() >= 5 {
                let rows: Vec<_> = list.into_iter().map(|p| (p.name, p.rating, p.functions)).collect();
                return serde_json::to_string(&rows).map_err(|e| e.to_string());
            }
        }
        Err("the controller list was not found on the site".into())
    })?;
    let rows: Vec<(String, String, Vec<String>)> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(|(name, rating, functions)| Profile { name, rating, functions }).collect())
}

fn locations(xml: &str) -> Vec<String> {
    xml.split("<loc>")
        .skip(1)
        .filter_map(|s| s.split('<').next())
        .map(|s| s.trim().to_owned())
        .filter(|s| s.starts_with(SITE))
        .collect()
}

/// A controller is a heading with a known name, followed by a rating and a list.
fn parse(html: &str) -> Vec<Profile> {
    let pieces = net::pieces(html);
    let known = |t: &str| {
        let words = |s: &str| s.split_whitespace().take(2).map(str::to_ascii_lowercase).collect::<Vec<_>>();
        BUILT_IN.iter().any(|b| words(b.0) == words(t)) && t.len() < 60
    };
    let is_heading = |p: &Piece| matches!(p.tag.as_str(), "h1" | "h2" | "h3" | "h4");
    let mut out: Vec<Profile> = Vec::new();
    let mut open: Option<Profile> = None;
    for p in &pieces {
        if known(&p.text) && !out.iter().any(|o| o.name == p.text) {
            out.extend(open.take().filter(|o| !o.functions.is_empty()));
            open = Some(Profile { name: p.text.clone(), rating: String::new(), functions: Vec::new() });
        } else if is_heading(p) {
            out.extend(open.take().filter(|o| !o.functions.is_empty()));
        } else if let Some(o) = &mut open {
            let rating = ["Full", "Mostly", "Partial", "Varies", "Limited"].iter().any(|r| p.text.starts_with(r));
            if o.rating.is_empty() && o.functions.is_empty() && rating && p.text.len() < 24 {
                o.rating = p.text.clone();
            } else if p.text.chars().any(char::is_alphabetic) && p.text.len() < 120 && o.functions.len() < 12 {
                o.functions.push(p.text.clone());
            }
        }
    }
    out.extend(open.filter(|o| !o.functions.is_empty()));
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Buttons,
    Sticks,
    Triggers,
    Rumble,
    Share,
    Touchpad,
    Gyro,
    Paddles,
    /// Nothing to test, only good to know.
    Fact,
}

/// Which test belongs to a function in the list.
pub fn check_for(text: &str) -> Check {
    let t = text.to_ascii_lowercase();
    let has = |k: &[&str]| k.iter().any(|k| t.contains(k));
    if t.starts_with("no ") || has(&["impulse", "pressure", "limited", "raw view", "not follow", "may differ", "variable"]) {
        Check::Fact
    } else if has(&["gyro"]) {
        Check::Gyro
    } else if has(&["touchpad"]) {
        Check::Touchpad
    } else if has(&["paddle"]) {
        Check::Paddles
    } else if has(&["share"]) {
        Check::Share
    } else if has(&["rumble", "haptic", "vibration"]) {
        Check::Rumble
    } else if has(&["trigger"]) {
        Check::Triggers
    } else if has(&["sticks", "axes"]) {
        Check::Sticks
    } else if has(&["mapping", "mapped", "buttons"]) {
        Check::Buttons
    } else {
        Check::Fact
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Done(String),
    Todo(String),
    /// This input method does not carry the function, so no test can see it.
    Unavailable(String),
    Fact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub check: Check,
    pub status: Status,
}

/// The test list for one controller: everything it has, plus what the site says about it.
pub fn checklist(info: &DeviceInfo, live: &Live, profile: Option<&Profile>, vibrated: bool) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut add = |text: &str, check: Check| {
        if check == Check::Fact || !items.iter().any(|i| i.check == check) {
            items.push(Item { text: text.to_owned(), check, status: status(check, info, live, vibrated) });
        }
    };
    if !info.buttons.is_empty() {
        add("All buttons", Check::Buttons);
    }
    if info.layout.left_stick {
        add("Analog sticks", Check::Sticks);
    }
    if info.layout.triggers {
        add("Analog triggers", Check::Triggers);
    }
    for f in profile.iter().flat_map(|p| &p.functions) {
        add(f, check_for(f));
    }
    if info.buttons.contains(&btn::TOUCHPAD) {
        add("Touchpad", Check::Touchpad);
    }
    if info.can_rumble {
        add("Vibration", Check::Rumble);
    }
    if info.buttons.contains(&btn::PADDLE_LEFT) {
        add("Back buttons", Check::Paddles);
    }
    if live.state.motion.is_some() {
        add("Gyroscope", Check::Gyro);
    }
    items.sort_by_key(|i| i.check == Check::Fact);
    items
}

fn status(check: Check, info: &DeviceInfo, live: &Live, vibrated: bool) -> Status {
    let pressed = |b: u8| live.clicks[b as usize].total > 0;
    let basic = live.state.mode == ReportMode::Basic;
    let full_reports = || Status::Todo("Turn on full reports first".into());
    match check {
        Check::Fact => Status::Fact,
        Check::Buttons => {
            let n = info.buttons.iter().filter(|b| pressed(**b)).count();
            let all = info.buttons.len();
            if n == all { Status::Done(format!("All {all} pressed")) } else { Status::Todo(format!("{n} of {all} pressed")) }
        }
        Check::Sticks => {
            let sticks = [(info.layout.left_stick, &live.left), (info.layout.right_stick, &live.right)];
            match sticks.iter().find(|(there, s)| *there && !s.edge.complete()) {
                Some((_, s)) => Status::Todo(format!("Roll around the edge, {:.0}% done", s.edge.coverage() * 100.0)),
                None => Status::Done("Both fully rolled".into()),
            }
        }
        Check::Triggers => {
            let n = live.trigger_max.iter().filter(|m| **m > 0.985).count();
            if n == 2 { Status::Done("Both reach 100%".into()) } else { Status::Todo("Pull both all the way".into()) }
        }
        Check::Rumble if !info.can_rumble => {
            Status::Unavailable(if info.family == Family::AnalogKeyboard { "No motors" } else { "Not testable in this mode" }.into())
        }
        Check::Rumble if vibrated => Status::Done("Sent".into()),
        Check::Rumble => Status::Todo("Press Vibrate and feel for it".into()),
        Check::Share if info.family == Family::DualShock4 => {
            if pressed(btn::SELECT) { Status::Done("Pressed".into()) } else { Status::Todo("Press it".into()) }
        }
        Check::Share => Status::Unavailable("XInput does not report it".into()),
        Check::Touchpad if live.touched => Status::Done("Touch detected".into()),
        Check::Touchpad if basic => full_reports(),
        Check::Touchpad if live.state.touch.is_none() => Status::Unavailable("Not sent in this mode".into()),
        Check::Touchpad => Status::Todo("Touch it".into()),
        Check::Gyro if live.gyro.peak > 30.0 => Status::Done("Movement detected".into()),
        Check::Gyro if live.state.motion.is_some() => Status::Todo("Turn the controller".into()),
        Check::Gyro if basic => full_reports(),
        Check::Gyro => Status::Unavailable("Not sent in this mode".into()),
        Check::Paddles if info.buttons.contains(&btn::PADDLE_LEFT) => {
            if pressed(btn::PADDLE_LEFT) && pressed(btn::PADDLE_RIGHT) {
                Status::Done("Both pressed".into())
            } else {
                Status::Todo("Press both".into())
            }
        }
        Check::Paddles if matches!(info.api, InputApi::XInput { .. }) => {
            Status::Unavailable("Counts as the button assigned to it".into())
        }
        Check::Paddles => Status::Unavailable("Not sent in this mode".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::demo::demo_devices;
    use crate::model::{Motion, PadState, Stick};
    use std::time::Instant;

    #[test]
    fn every_listed_function_leads_to_the_right_test() {
        for (text, check) in [
            ("Standard mapping", Check::Buttons),
            ("Impulse triggers (haptic)", Check::Fact),
            ("Adaptive triggers (read as analog)", Check::Triggers),
            ("Haptic feedback (dual-rumble in browser)", Check::Rumble),
            ("Gyro not via Gamepad API", Check::Gyro),
            ("Touchpad (1 button in browser)", Check::Touchpad),
            ("Extra paddles mapped as buttons", Check::Paddles),
            ("Share button", Check::Share),
            ("No rumble", Check::Fact),
            ("Buttons and sticks", Check::Sticks),
            ("USB-C + Bluetooth", Check::Fact),
        ] {
            assert_eq!(check_for(text), check, "{text}");
        }
    }

    #[test]
    fn the_checklist_depends_on_the_controller() {
        let d = demo_devices();
        let list = built_in();
        let has = |i: usize, c: Check| {
            checklist(&d[i], &Live::default(), profile_for(&d[i], &list), false).iter().any(|x| x.check == c)
        };
        assert_eq!(profile_for(&d[0], &list).unwrap().name, "DualSense (PS5)");
        assert_eq!(profile_for(&d[1], &list).unwrap().name, "Xbox Series X|S Controller");
        assert!(has(0, Check::Gyro) && has(0, Check::Paddles) && has(0, Check::Touchpad) && !has(0, Check::Share));
        assert!(has(1, Check::Share) && !has(1, Check::Gyro));
    }

    #[test]
    fn items_complete_as_they_are_tested() {
        let d = demo_devices().remove(0);
        let list = built_in();
        let mut live = Live::default();
        let find = |live: &Live, c: Check| {
            checklist(&d, live, profile_for(&d, &list), false).into_iter().find(|x| x.check == c).unwrap().status
        };
        assert!(matches!(find(&live, Check::Gyro), Status::Unavailable(_)));
        let motion = |r| Some(Motion { gyro: [r, 0.0, 0.0], accel: [0.0, 1.0, 0.0] });
        let t = Instant::now();
        live.apply(t, 1, PadState { motion: motion(0.0), ..Default::default() }, &[]);
        assert!(matches!(find(&live, Check::Gyro), Status::Todo(_)));
        let mut s = PadState { motion: motion(90.0), lt: 1.0, rt: 1.0, left: Stick { x: 1.0, y: 0.0 }, ..Default::default() };
        for b in &d.buttons {
            s.set(*b, true);
        }
        live.apply(t + Duration::from_millis(4), 1, s, &[]);
        for c in [Check::Gyro, Check::Triggers, Check::Buttons, Check::Paddles] {
            assert!(matches!(find(&live, c), Status::Done(_)), "{c:?}");
        }
        assert!(matches!(find(&live, Check::Sticks), Status::Todo(_)));
    }

    /// The markup is made up. Only the order of the texts is known from the page.
    #[test]
    fn a_page_with_the_same_content_is_read_back_unchanged() {
        for (open, item) in [("<div><h3>", "<li><svg><path d='M0'/></svg><span>"), ("<article><p class='t'>", "<li>")] {
            let mut html = String::from("<h1>Supported controllers</h1><p>Intro text</p><h2>Xbox</h2>");
            for p in built_in() {
                html += &format!("{open}{}</h3><span>{}</span><ul>", p.name, p.rating);
                p.functions.iter().for_each(|f| html += &format!("{item}{f}</li>"));
                html += "</ul></div>";
            }
            html += "<h2>Questions</h2><p>Unrelated</p>";
            assert_eq!(parse(&html), built_in());
        }
        assert!(parse("<h3>Something else</h3><p>x</p>").is_empty());
    }
}
