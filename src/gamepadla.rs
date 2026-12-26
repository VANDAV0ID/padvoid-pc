//! Published lab results from gamepadla.com for what software alone cannot measure.
//!
//! The site is asked for the page of one controller model, at most once a week. Its robots.txt
//! allows these pages. The controller's own IDs are not sent.

use crate::catalog;
use crate::model::{DeviceInfo, Family, Link};
use crate::net::{self, Piece};
use std::time::Duration;

const SITE: &str = "https://gamepadla.com/";
const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timing {
    pub min: f32,
    pub avg: f32,
    pub max: f32,
    pub jitter: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LabLatency {
    /// "Cable", "Dongle" or "Bluetooth".
    pub link: String,
    /// "XInput", "Sony" and so on.
    pub mode: String,
    pub button: Option<Timing>,
    pub stick: Option<Timing>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabStick {
    pub circle_error: Option<String>,
    pub asymmetry: Option<String>,
    pub outer_deadzone: Option<String>,
    pub center_error: Option<String>,
    pub resolution: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LabReport {
    pub name: String,
    pub url: String,
    pub latency: Vec<LabLatency>,
    pub sticks: Option<[LabStick; 2]>,
    /// Label and value, such as ("Sticks type", "Hall").
    pub specs: Vec<(String, String)>,
}

impl LabReport {
    pub fn spec(&self, name: &str) -> Option<&str> {
        self.specs.iter().find(|s| s.0 == name).map(|s| s.1.as_str())
    }

    /// The result for the way this controller is connected right now.
    pub fn for_link(&self, link: Link) -> Option<&LabLatency> {
        let want = match link {
            Link::Usb => "Cable",
            Link::Receiver => "Dongle",
            Link::Bluetooth | Link::BluetoothLe => "Bluetooth",
            Link::Virtual | Link::Unknown => return None,
        };
        self.latency.iter().find(|l| l.link == want)
    }
}

/// Every controller page on the site, as the last part of its address.
pub fn models() -> Result<Vec<String>, String> {
    let list = net::cached_as("gamepadla-models.txt", &format!("{SITE}sitemap.xml"), WEEK, |xml| {
        let found = parse_sitemap(xml);
        if found.is_empty() { Err("the page list looks different than expected".into()) } else { Ok(found.join("\n")) }
    })?;
    Ok(list.lines().map(str::to_owned).collect())
}

pub fn report(slug: &str) -> Result<LabReport, String> {
    if slug.is_empty() || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("unknown model".into());
    }
    let url = format!("{SITE}{slug}.html");
    let html = net::cached(&format!("gamepadla-{slug}.html"), &url, WEEK)?;
    let mut r = parse(&html);
    if r.specs.is_empty() && r.latency.is_empty() {
        return Err("the page looks different than expected".into());
    }
    r.name = pretty(slug);
    r.url = url;
    Ok(r)
}

/// "flydigi-vader-5-pro" becomes "Flydigi Vader 5 Pro".
pub fn pretty(slug: &str) -> String {
    let word = |w: &str| match w {
        "8bitdo" => "8BitDo".to_owned(),
        "gamesir" => "GameSir".to_owned(),
        "dualsense" => "DualSense".to_owned(),
        "dualshock" => "DualShock".to_owned(),
        _ => w.get(..1).map_or(String::new(), |f| f.to_uppercase() + &w[1..]),
    };
    slug.split('-').map(word).collect::<Vec<_>>().join(" ")
}

fn parse_sitemap(xml: &str) -> Vec<String> {
    let mut v: Vec<String> = xml
        .split("<loc>")
        .skip(1)
        .filter_map(|s| s.split('<').next()?.trim().strip_prefix(SITE)?.strip_suffix(".html"))
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        .map(str::to_owned)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Finds the page that belongs to a connected controller.
pub fn guess_model(info: &DeviceInfo, models: &[String]) -> Option<String> {
    if let Some(m) = match_name(&info.name, models) {
        return Some(m);
    }
    // Many third-party controllers borrow the ID of an official one. Only trust the ID when the
    // controller does not introduce itself with a different name.
    let known = catalog::find(info.vid?, info.pid?)?;
    let own_name = words(&info.name);
    let official = words(known.name);
    if !own_name.is_empty() && !own_name.iter().all(|w| official.contains(w)) && !generic_name(&info.name) {
        return None;
    }
    let slug = match known.family {
        Family::Xbox360 if known.name.contains("Mad Catz") => return None,
        Family::Xbox360 => "xbox-360-controller",
        Family::XboxOne => "xbox-one-controller",
        Family::XboxSeries => "xbox-core-controller",
        Family::XboxElite if known.name.contains('2') => "xbox-elite-series-2-controller",
        Family::DualShock3 => "sony-dualshock-3",
        Family::DualShock4 => "sony-dualshock-4",
        Family::DualSense => "sony-dualsense",
        Family::DualSenseEdge => "sony-dualsense-edge",
        Family::SwitchPro => "nintendo-switch-pro-controller",
        Family::JoyCon => "nintendo-switch-joy-con",
        Family::Stadia => "google-stadia-controller",
        _ => return None,
    };
    models.iter().find(|m| *m == slug).cloned()
}

fn generic_name(name: &str) -> bool {
    ["xbox", "wireless controller", "dualsense", "dualshock", "pro controller", "joy-con", "stadia"]
        .iter()
        .any(|k| name.to_ascii_lowercase().contains(k))
}

/// The words that identify a model.
fn words(name: &str) -> Vec<String> {
    const FILLER: [&str; 10] =
        ["controller", "gamepad", "wireless", "wired", "for", "the", "windows", "xinput", "bluetooth", "dongle"];
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        .map(str::to_owned)
        .collect()
}

/// Both names must consist of the same words. "Vader 5" must not match "Vader 5 Pro".
fn match_name(name: &str, models: &[String]) -> Option<String> {
    let mut have = words(name);
    have.sort();
    have.dedup();
    if have.len() < 2 {
        return None;
    }
    models
        .iter()
        .find(|m| {
            let mut w = words(m);
            w.sort();
            w.dedup();
            w == have
        })
        .cloned()
}

fn parse(html: &str) -> LabReport {
    let p = net::pieces(html);
    LabReport { latency: parse_latency(&p), sticks: parse_sticks(&p), specs: parse_specs(html), ..Default::default() }
}

fn number(s: &str) -> Option<f32> {
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    s[..end].parse().ok()
}

/// Each test is a block: a title, the method, then labels that are followed by their value.
fn parse_latency(p: &[Piece]) -> Vec<LabLatency> {
    struct Test {
        button: bool,
        selected: bool,
        timing: Timing,
        link: String,
        mode: String,
    }
    let title = |t: &str| matches!(t, "Button Latency" | "Stick Latency" | "Polling Rate");
    let mut tests: Vec<Test> = Vec::new();
    for (i, start) in p.iter().enumerate() {
        // Tests that press the controller physically. Older electrical ones skip part of the way.
        if !title(&start.text) || p.get(i + 1).is_none_or(|m| m.text != "P82") {
            continue;
        }
        let block = &p[i + 2..p.len().min(i + 60)];
        let block = &block[..block.iter().position(|x| title(&x.text)).unwrap_or(block.len())];
        let value = |label: &str| block.iter().position(|x| x.text == label).and_then(|k| block.get(k + 1)).map(|x| &x.text);
        let ms = |label: &str| value(label).and_then(|v| number(v));
        let Some((link, mode)) = value("Connection:").and_then(|v| v.split_once('\u{2022}')) else { continue };
        let Some(avg) = ms("Avg:") else { continue };
        tests.push(Test {
            button: start.text == "Button Latency",
            selected: block.iter().take(4).any(|x| x.text.ends_with("Selected")),
            timing: Timing {
                min: ms("Min:").unwrap_or(avg),
                avg,
                max: ms("Max:").unwrap_or(avg),
                jitter: ms("Jitter:").unwrap_or(0.0),
            },
            link: link.trim().to_owned(),
            mode: mode.trim().to_owned(),
        });
    }
    // The site marks one reference test per connection. Those come first.
    tests.sort_by_key(|t| !t.selected);
    let mut out: Vec<LabLatency> = Vec::new();
    for t in tests {
        let row = match out.iter_mut().find(|l| l.link == t.link) {
            Some(l) if l.mode == t.mode => l,
            Some(_) => continue,
            None => {
                out.push(LabLatency { link: t.link, mode: t.mode, ..Default::default() });
                out.last_mut().expect("just added")
            }
        };
        let slot = if t.button { &mut row.button } else { &mut row.stick };
        slot.get_or_insert(t.timing);
    }
    out
}

/// The newest stick test comes first on the page.
fn parse_sticks(p: &[Piece]) -> Option<[LabStick; 2]> {
    let find = |from: usize, t: &str| p[from..].iter().position(|x| x.text == t).map(|i| i + from);
    let left = find(0, "Left Stick")?;
    let right = find(left, "Right Stick")?;
    let read = |from: usize, to: usize| {
        let block = &p[from..to.min(p.len())];
        let value = |label: &str| {
            let k = block.iter().position(|x| x.text == label)?;
            block.get(k + 1).map(|x| x.text.clone())
        };
        LabStick {
            circle_error: value("Circle Error:"),
            asymmetry: value("Asymmetry:"),
            outer_deadzone: value("Outer DZ:"),
            center_error: value("Center Error:"),
            resolution: value("Resolution:"),
        }
    };
    Some([read(left, right), read(right, right + 16)])
}

fn parse_specs(html: &str) -> Vec<(String, String)> {
    let attribute = |s: &str| s.split('\'').next().map(net::unescape);
    html.split("data-spec-name='")
        .skip(1)
        .filter_map(|s| {
            let name = attribute(s)?;
            let tag = &s[..s.find('>').unwrap_or(s.len()).min(s.len())];
            let value = |key: &str| tag.split_once(key).and_then(|(_, v)| attribute(v));
            let value = value("data-display-value='").or_else(|| value("data-spec-value='"))?;
            (!value.is_empty() && value != "No data").then_some((name.replace("Playstaton", "PlayStation"), value))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::demo::demo_devices;

    fn test_block(kind: &str, selected: bool, avg: &str, connection: &str) -> String {
        format!(
            "<div><strong>{kind}</strong><span>P82</span>{}</div><div><b>Min:</b> 1.5 ms</div><div><b>Avg:</b> {avg} ms</div>\
             <div><b>Max:</b> 9 ms</div><div><b>Jitter:</b> 0.4 ms</div><p>Test: <i>#1</i></p>\
             <div><b>Connection:</b> <span>{connection}</span></div>",
            if selected { "<span>&#10003; Selected</span>" } else { "" }
        )
    }

    fn page() -> String {
        [
            // Names of testers use the same words, without a test method.
            "<p>Button Latency</p><p>5 / 5</p>".to_owned(),
            test_block("Button Latency", false, "3.02", "Cable • XInput"),
            test_block("Stick Latency", false, "2.07", "Cable • XInput"),
            test_block("Button Latency", true, "3.04", "Cable • XInput"),
            test_block("Stick Latency", true, "2.38", "Cable • XInput"),
            test_block("Button Latency", false, "10.9", "Cable • Switch"),
            test_block("Stick Latency", true, "21.1", "Bluetooth • XInput"),
            "<h3>Left Stick</h3><p>Circle Error:</p><p>0.2%</p><p>Outer DZ:</p><p>0.4 mm</p><p>Resolution:</p><p>10.0 bit</p>\
             <h3>Right Stick</h3><p>Circle Error:</p><p>0.3%</p>"
                .to_owned(),
            "<div data-spec-name='Sticks type' data-spec-value='Hall' data-display-value='Hall' data-text='x'></div>\
             <div data-spec-name='Weight' data-spec-value='289.6' data-display-value='289.6 g'></div>\
             <div data-spec-name='Vibration motors' data-spec-value='No data' data-display-value='No data'></div>"
                .to_owned(),
        ]
        .concat()
    }

    #[test]
    fn reads_reference_tests_sticks_and_specs() {
        let r = parse(&page());
        let cable = r.for_link(Link::Usb).unwrap();
        assert_eq!((cable.mode.as_str(), cable.button.unwrap().avg, cable.stick.unwrap().avg), ("XInput", 3.04, 2.38));
        assert_eq!(cable.button.unwrap(), Timing { min: 1.5, avg: 3.04, max: 9.0, jitter: 0.4 });
        let bt = r.for_link(Link::Bluetooth).unwrap();
        assert_eq!((bt.button, bt.stick.unwrap().avg), (None, 21.1));
        assert_eq!(r.for_link(Link::Receiver), None);
        let [left, right] = r.sticks.clone().unwrap();
        assert_eq!((left.outer_deadzone.as_deref(), left.asymmetry), (Some("0.4 mm"), None));
        assert_eq!(right.circle_error.as_deref(), Some("0.3%"));
        assert_eq!(r.specs.len(), 2);
        assert_eq!(r.spec("Weight"), Some("289.6 g"));
    }

    #[test]
    fn unrelated_pages_give_nothing() {
        assert_eq!(parse("<html><p>Stick Latency</p></html>"), LabReport::default());
        assert_eq!(parse(""), LabReport::default());
        assert!(report("../etc/passwd").is_err());
    }

    #[test]
    fn sitemap_keeps_only_english_controller_pages() {
        let xml = "<loc>https://gamepadla.com/sony-dualsense.html</loc><loc>https://gamepadla.com/es/sony-dualsense.html</loc>\
                   <loc>https://gamepadla.com/versus/a_vs_b.html</loc><loc>https://gamepadla.com/tier/</loc>";
        assert_eq!(parse_sitemap(xml), ["sony-dualsense"]);
    }

    #[test]
    fn models_are_matched_by_their_full_name() {
        let models: Vec<String> =
            ["flydigi-vader-5-pro", "flydigi-vader-5", "sony-dualsense", "sony-dualsense-edge", "xbox-360-controller", "xbox-core-controller"]
                .map(str::to_owned)
                .to_vec();
        assert_eq!(match_name("Controller (Flydigi Vader 5 Pro)", &models).as_deref(), Some("flydigi-vader-5-pro"));
        assert_eq!(match_name("Flydigi Vader 5", &models).as_deref(), Some("flydigi-vader-5"));
        assert_eq!(match_name("Pico", &models), None);
        let demo = demo_devices();
        assert_eq!(guess_model(&demo[0], &models).as_deref(), Some("sony-dualsense-edge"));
        assert_eq!(guess_model(&demo[1], &models).as_deref(), Some("xbox-core-controller"));
        // A homemade controller with a borrowed ID is not the official model.
        let mut pico = demo[1].clone();
        (pico.name, pico.vid, pico.pid) = ("Pico".into(), Some(0x045E), Some(0x028E));
        assert_eq!(guess_model(&pico, &models), None);
    }

    #[test]
    fn slugs_read_well() {
        assert_eq!(pretty("8bitdo-pro-2"), "8BitDo Pro 2");
        assert_eq!(pretty("sony-dualsense"), "Sony DualSense");
    }
}
