//! Identifies a controller with public databases from the internet.
//!
//! The databases are downloaded whole and searched on this computer, so the controller's IDs are
//! never sent anywhere. The Wikipedia request contains only the title of a general article.

use crate::model::Family;
use crate::net::{self, download};
use std::time::Duration;

const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

struct Source {
    name: &'static str,
    file: &'static str,
    url: &'static str,
}

const USB_IDS: Source = Source {
    name: "USB ID Repository",
    file: "usb.ids",
    url: "https://raw.githubusercontent.com/systemd/systemd/main/hwdb.d/usb.ids",
};
const SDL_LIST: Source = Source {
    name: "SDL controller list",
    file: "controller_list.h",
    url: "https://raw.githubusercontent.com/libsdl-org/SDL/main/src/joystick/controller_list.h",
};
const PAD_DB: Source = Source {
    name: "SDL_GameControllerDB",
    file: "gamecontrollerdb.txt",
    url: "https://raw.githubusercontent.com/mdqinc/SDL_GameControllerDB/master/gamecontrollerdb.txt",
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Article {
    pub title: String,
    pub description: Option<String>,
    pub extract: String,
    pub url: String,
}

#[derive(Clone, Debug, Default)]
pub struct OnlineInfo {
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub sdl_type: Option<String>,
    pub sdl_name: Option<String>,
    /// Names that players gave this ID in the community mapping database.
    pub community_names: Vec<String>,
    pub article: Option<Article>,
    pub sources: Vec<&'static str>,
    pub problems: Vec<String>,
}

impl OnlineInfo {
    pub fn found_nothing(&self) -> bool {
        self.vendor.is_none()
            && self.product.is_none()
            && self.sdl_type.is_none()
            && self.community_names.is_empty()
            && self.article.is_none()
    }
}

/// Blocks while it downloads, so call it from a worker thread.
pub fn look_up(vid: u16, pid: u16, family: Family) -> OnlineInfo {
    let mut info = OnlineInfo::default();
    let mut get = |s: &Source| match net::cached(s.file, s.url, MAX_AGE) {
        Ok(text) => {
            info.sources.push(s.name);
            text
        }
        Err(e) => {
            info.problems.push(format!("{}: {e}", s.name));
            String::new()
        }
    };
    let (ids, list, db) = (get(&USB_IDS), get(&SDL_LIST), get(&PAD_DB));
    (info.vendor, info.product) = find_usb_id(&ids, vid, pid);
    if let Some((kind, name)) = find_sdl_type(&list, vid, pid) {
        info.sdl_type = Some(kind);
        info.sdl_name = name;
    }
    info.community_names = find_community_names(&db, vid, pid);
    if let Some(title) = article_title(family) {
        match download(&format!("https://en.wikipedia.org/api/rest_v1/page/summary/{title}"))
            .and_then(|t| parse_article(&t).ok_or_else(|| "unexpected answer".into()))
        {
            Ok(a) => {
                info.article = Some(a);
                info.sources.push("Wikipedia (CC BY-SA)");
            }
            Err(e) => info.problems.push(format!("Wikipedia: {e}")),
        }
    }
    info
}

fn article_title(f: Family) -> Option<&'static str> {
    match f {
        Family::Xbox360 => Some("Xbox_360_controller"),
        Family::XboxOne | Family::XboxSeries | Family::XboxElite => Some("Xbox_Wireless_Controller"),
        Family::XboxAdaptive => Some("Xbox_Adaptive_Controller"),
        // Wikipedia covers the DualSense in this article too.
        Family::DualShock3 | Family::DualShock4 | Family::DualSense | Family::DualSenseEdge => Some("DualShock"),
        Family::SwitchPro => Some("Nintendo_Switch_Pro_Controller"),
        Family::JoyCon => Some("Joy-Con"),
        Family::SteamDeck => Some("Steam_Deck"),
        Family::SteamController | Family::Stadia => None,
        Family::GameCube | Family::GcUltimate => Some("GameCube_controller"),
        Family::BoxController | Family::AnalogKeyboard | Family::XInputCompatible | Family::Generic => None,
    }
}

/// Vendors start at column 0 and their products follow, each behind one tab.
fn find_usb_id(text: &str, vid: u16, pid: u16) -> (Option<String>, Option<String>) {
    let entry = |line: &str| {
        let (id, name) = line.split_once("  ")?;
        Some((u16::from_str_radix(id, 16).ok().filter(|_| id.len() == 4)?, name.trim().to_owned()))
    };
    let mut lines = text.lines().filter(|l| !l.starts_with('#') && !l.is_empty());
    let Some(vendor) = lines.by_ref().find_map(|l| entry(l).filter(|e| e.0 == vid)) else {
        return (None, None);
    };
    let product = lines
        .take_while(|l| l.starts_with('\t'))
        .filter(|l| !l.starts_with("\t\t"))
        .find_map(|l| entry(&l[1..]).filter(|e| e.0 == pid));
    (Some(vendor.1), product.map(|p| p.1))
}

/// Lines look like `{ MAKE_CONTROLLER_ID( 0x045e, 0x028e ), k_eControllerType_X, "Name" }, // note`.
fn find_sdl_type(text: &str, vid: u16, pid: u16) -> Option<(String, Option<String>)> {
    let id = format!("MAKE_CONTROLLER_ID( 0x{vid:04x}, 0x{pid:04x} )");
    let line = text.lines().find(|l| l.to_ascii_lowercase().contains(&id.to_ascii_lowercase()))?;
    let (_, rest) = line.split_once("k_eControllerType_")?;
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')?;
    let (code, note) = rest.split_once("//").unwrap_or((rest, ""));
    let quoted = code.split('"').nth(1).map(str::to_owned);
    let name = quoted.or_else(|| Some(note.trim().to_owned()).filter(|n| !n.is_empty()));
    Some((rest[..end].to_owned(), name))
}

/// Hex digits 8 to 11 and 16 to 19 of the GUID are the vendor and product ID, low byte first.
fn find_community_names(text: &str, vid: u16, pid: u16) -> Vec<String> {
    let v = format!("{:04x}", vid.swap_bytes());
    let p = format!("{:04x}", pid.swap_bytes());
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let mut fields = line.splitn(3, ',');
        let (Some(guid), Some(name)) = (fields.next(), fields.next()) else { continue };
        // GUIDs without a bus type hold a name instead of IDs.
        let is_id = guid.len() == 32 && guid.get(4..8).is_some() && guid.get(12..16) == Some("0000");
        if is_id
            && guid.get(8..12).is_some_and(|g| g.eq_ignore_ascii_case(&v))
            && guid.get(16..20).is_some_and(|g| g.eq_ignore_ascii_case(&p))
            && !names.iter().any(|n| n == name)
        {
            names.push(name.to_owned());
        }
    }
    names
}

fn parse_article(json: &str) -> Option<Article> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let text = |p: &str| v.pointer(p).and_then(|x| x.as_str()).map(str::to_owned);
    let url = text("/content_urls/desktop/page").filter(|u| u.starts_with("https://en.wikipedia.org/"))?;
    (text("/type")? == "standard").then_some(())?;
    Some(Article { title: text("/title")?, description: text("/description"), extract: text("/extract")?, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: &str = "# comment\n0738  Mad Catz, Inc.\n\t4726  Xbox 360 Controller\n\t\t00  Interface\n\
                       054c  Sony Corp.\n\t0ce6  DualSense wireless controller (PS5)\n057e  Nintendo Co., Ltd\n\
                       \t2009  Switch Pro Controller\n";

    #[test]
    fn usb_ids() {
        let f = |v, p| {
            let (a, b) = find_usb_id(IDS, v, p);
            (a.unwrap_or_default(), b.unwrap_or_default())
        };
        assert_eq!(f(0x054C, 0x0CE6), ("Sony Corp.".into(), "DualSense wireless controller (PS5)".into()));
        assert_eq!(f(0x054C, 0x2009), ("Sony Corp.".into(), String::new()), "stays inside the vendor");
        assert_eq!(f(0x31E3, 0x1400), Default::default());
    }

    #[test]
    fn sdl_list() {
        let t = "\t{ MAKE_CONTROLLER_ID( 0x045e, 0x028e ), k_eControllerType_XBox360Controller, \"Xbox 360 Controller\" }, // Wired\n\
                 \t{ MAKE_CONTROLLER_ID( 0x0738, 0x4726 ), k_eControllerType_XBox360Controller, NULL },\t// Mad Catz Xbox 360 Controller\n\
                 \t{ MAKE_CONTROLLER_ID( 0x1234, 0xABCD ), k_eControllerType_PS4Controller, NULL },\n";
        let f = |v, p| find_sdl_type(t, v, p);
        assert_eq!(f(0x045E, 0x028E), Some(("XBox360Controller".into(), Some("Xbox 360 Controller".into()))));
        assert_eq!(f(0x0738, 0x4726).unwrap().1.unwrap(), "Mad Catz Xbox 360 Controller");
        assert_eq!(f(0x1234, 0xABCD), Some(("PS4Controller".into(), None)));
        assert_eq!(f(1, 2), None);
    }

    #[test]
    fn community_database() {
        let t = "# Windows\n030000004c050000e60c000000000000,PS5 Controller,a:b1,platform:Windows,\n\
                 050000004c050000e60c000000010000,PS5 Controller,a:b1,platform:Linux,\n\
                 030000004c050000e60c000011010000,DualSense,a:b1,platform:Linux,\n\
                 xinput,XInput Controller,a:b0,\n";
        assert_eq!(find_community_names(t, 0x054C, 0x0CE6), ["PS5 Controller", "DualSense"]);
        assert!(find_community_names(t, 0x054C, 0x0DF2).is_empty());
    }

    #[test]
    fn article_json() {
        let page = |kind: &str, url: &str| {
            format!(r#"{{"type":"{kind}","title":"T","extract":"E","content_urls":{{"desktop":{{"page":"{url}"}}}}}}"#)
        };
        let ok = "https://en.wikipedia.org/wiki/T";
        assert_eq!(parse_article(&page("standard", ok)).unwrap().url, ok);
        assert_eq!(parse_article(&page("disambiguation", ok)), None);
        assert_eq!(parse_article(&page("standard", "https://example.com/")), None);
        assert_eq!(parse_article("<html>"), None);
    }
}
