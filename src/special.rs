//! Themes for seasons and holidays, and the calendar that can pick them.

use crate::settings::{Looks, Rgb, Special};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Theme {
    Winter,
    Spring,
    Summer,
    Autumn,
    NewYear,
    Valentine,
    StPatrick,
    Easter,
    Norway,
    Midsummer,
    Halloween,
    Christmas,
    Melee,
    ProjectPlus,
}

pub struct Colors {
    pub main: Rgb,
    pub accent: Rgb,
    pub body: Rgb,
}

impl Theme {
    pub const SEASONS: [Theme; 4] = [Theme::Winter, Theme::Spring, Theme::Summer, Theme::Autumn];
    pub const HOLIDAYS: [Theme; 7] = [
        Theme::NewYear,
        Theme::Valentine,
        Theme::StPatrick,
        Theme::Easter,
        Theme::Midsummer,
        Theme::Halloween,
        Theme::Christmas,
    ];
    pub const SMASH: [Theme; 2] = [Theme::Melee, Theme::ProjectPlus];
    pub const ALL: [Theme; 14] = [
        Theme::Winter,
        Theme::Spring,
        Theme::Summer,
        Theme::Autumn,
        Theme::NewYear,
        Theme::Valentine,
        Theme::StPatrick,
        Theme::Easter,
        Theme::Norway,
        Theme::Midsummer,
        Theme::Halloween,
        Theme::Christmas,
        Theme::Melee,
        Theme::ProjectPlus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Winter => "Winter",
            Theme::Spring => "Spring",
            Theme::Summer => "Summer",
            Theme::Autumn => "Autumn",
            Theme::NewYear => "New Year",
            Theme::Valentine => "Valentine's Day",
            Theme::StPatrick => "St. Patrick's Day",
            Theme::Easter => "Easter",
            Theme::Norway => "Norge",
            Theme::Midsummer => "Midsummer",
            Theme::Halloween => "Halloween",
            Theme::Christmas => "Christmas",
            Theme::Melee => "Melee",
            Theme::ProjectPlus => "Project+",
        }
    }

    pub fn colors(self) -> Colors {
        let c = |main, accent, body| Colors { main, accent, body };
        match self {
            Theme::Winter => c([7, 14, 24], [128, 206, 255], [196, 218, 236]),
            Theme::Spring => c([8, 18, 13], [255, 142, 188], [150, 196, 140]),
            Theme::Summer => c([4, 20, 32], [255, 196, 62], [38, 150, 176]),
            Theme::Autumn => c([20, 11, 6], [240, 128, 44], [132, 66, 32]),
            Theme::NewYear => c([7, 7, 17], [255, 208, 92], [44, 44, 74]),
            Theme::Valentine => c([24, 6, 15], [255, 92, 138], [178, 34, 78]),
            Theme::StPatrick => c([4, 17, 9], [66, 206, 104], [28, 112, 58]),
            Theme::Easter => c([22, 18, 34], [255, 216, 82], [188, 164, 226]),
            Theme::Norway => c([5, 13, 38], [239, 58, 74], [186, 22, 46]),
            Theme::Midsummer => c([9, 14, 30], [255, 156, 60], [70, 104, 62]),
            Theme::Halloween => c([13, 7, 18], [255, 124, 24], [70, 40, 96]),
            Theme::Christmas => c([8, 22, 14], [236, 62, 58], [150, 24, 32]),
            // The indigo of the console, and the orange of a certain fast animal.
            Theme::Melee => c([10, 8, 28], [255, 158, 44], [84, 70, 168]),
            Theme::ProjectPlus => c([15, 7, 26], [190, 118, 255], [70, 58, 116]),
        }
    }
}

impl Special {
    /// The theme to show, if any.
    pub fn active(&self, today: Date) -> Option<Theme> {
        if self.calendar { Some(for_date(today)) } else { self.theme }
    }

    /// The theme whose jokes are switched on.
    pub fn humor(&self, today: Date) -> Option<Theme> {
        self.active(today).filter(|t| match t {
            Theme::Norway => self.jokes,
            Theme::Melee | Theme::ProjectPlus => self.smash_jokes,
            _ => false,
        })
    }

    /// The user's looks with the colors of the theme on top.
    pub fn over(&self, looks: &Looks, today: Date) -> Looks {
        let mut l = looks.clone();
        if let Some(t) = self.active(today) {
            let c = t.colors();
            (l.main, l.accent, l.body, l.cycle) = (c.main, c.accent, Some(c.body), false);
        }
        l
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub const fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    pub fn today() -> Self {
        #[cfg(windows)]
        {
            // SAFETY: the call fills the whole structure and cannot fail.
            let t = unsafe {
                let mut t = std::mem::zeroed();
                windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
                t
            };
            Self::new(i32::from(t.wYear), u32::from(t.wMonth), u32::from(t.wDay))
        }
        #[cfg(not(windows))]
        {
            let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            Self::from_days((s / 86_400) as i64)
        }
    }

    /// Days since 1970-01-01 in the Gregorian calendar.
    fn days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let m = (i64::from(self.month) + 9) % 12;
        let year_of_era = y.rem_euclid(400);
        let day_of_year = (153 * m + 2) / 5 + i64::from(self.day) - 1;
        y.div_euclid(400) * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let e = z.rem_euclid(146_097);
        let y = (e - e / 1460 + e / 36_524 - e / 146_096) / 365;
        let d = e - (365 * y + y / 4 - y / 100);
        let m = (5 * d + 2) / 153;
        let month = if m < 10 { m + 3 } else { m - 9 };
        let year = y + z.div_euclid(146_097) * 400 + i64::from(month <= 2);
        Self::new(year as i32, month as u32, (d - (153 * m + 2) / 5 + 1) as u32)
    }
}

/// Easter Sunday in the western churches.
pub fn easter(year: i32) -> Date {
    let (a, b, c) = (year % 19, year / 100, year % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    Date::new(year, (n / 31) as u32, (n % 31 + 1) as u32)
}

/// The holiday around this day, or else the season on the northern half of the world.
pub fn for_date(d: Date) -> Theme {
    let from_easter = d.days() - easter(d.year).days();
    match (d.month, d.day) {
        (12, 31) | (1, 1..=2) => Theme::NewYear,
        (12, _) => Theme::Christmas,
        (2, 10..=14) => Theme::Valentine,
        _ if (-9..=1).contains(&from_easter) => Theme::Easter,
        (3, 15..=17) => Theme::StPatrick,
        (5, 14..=17) => Theme::Norway,
        (6, 20..=24) => Theme::Midsummer,
        (10, 18..=31) => Theme::Halloween,
        (1..=2, _) => Theme::Winter,
        (3..=5, _) => Theme::Spring,
        (6..=8, _) => Theme::Summer,
        _ => Theme::Autumn,
    }
}

/// Remarks for the Norwegian theme.
const NORWEGIAN: [&str; 24] = [
    "Ut på tur, aldri sur.",
    "Det finnes ikke dårlig vær, bare dårlige kontrollere.",
    "Brunost gir lavere latency. Kilde: bestemor.",
    "Regn i Bergen i dag. Og i morgen.",
    "Elg i deadzone. Kjør forsiktig.",
    "Dugnad: alle kalibrerer sin egen stikke.",
    "Du skal ikke tro at din kontroller er bedre enn vår.",
    "Pølse i lompe, stikke i sirkel.",
    "Taco på fredag, wavedash på lørdag.",
    "Strømmen er dyr. Vibrer med måte.",
    "Uff da. Den bommet.",
    "Det ordner seg for snille kontrollere.",
    "Helt Texas i høyre stikke.",
    "Harrytur til Sverige for billigere knapper.",
    "Matpakke er meta.",
    "Kaffe først. Så kalibrering.",
    "Smør deg med tålmodighet. Og brunost.",
    "Vaffel med brunost: 1000 Hz kos.",
    "Trollet under broa har null input lag.",
    "Koselig rundtur på stikken, 360 grader.",
    "Ikke fyr av raketter i kontrolleren.",
    "Hytta har ikke wifi, men kontrolleren har kabel.",
    "Ull innerst. Også rundt kabelen.",
    "Hurra for syttende mai og null snapback!",
];

const MELEE: [&str; 24] = [
    "No johns.",
    "Where you at? WHERE YOU AT?",
    "20XX is now. Everybody plays Fox.",
    "My notches are bad. (No johns.)",
    "Wavedash to the fridge: 17.1 degrees.",
    "One more friendly. It is 4 am.",
    "This CRT weighs more than your PC.",
    "Full hop. The saddest words in Melee.",
    "Shield drop? In this economy?",
    "Frame perfect. Wrong direction.",
    "My snapback has snapback.",
    "Mango for scale.",
    "Best of three. Best of five. Best of sunrise.",
    "L-cancel rate: yes.",
    "Pausing costs a stock. Breathing is still free.",
    "Four stock incoming. Direction unknown.",
    "The controller port is fine. Blow into it anyway.",
    "Ledgedash? More like ledge splash.",
    "Hold it by the grips, not by the cable.",
    "Falcon Punch solves most problems. Once.",
    "Friendlies are not friendly.",
    "Up tilt. Up tilt. Up tilt. Congratulations.",
    "Final Destination, no items, one very tired TV.",
    "Released in 2001. Patched by willpower.",
];

const PROJECT_PLUS: [&str; 24] = [
    "0% tripping. Guaranteed.",
    "It is Brawl, but it went to the gym.",
    "Loading from SD card. Please do not sneeze.",
    "Everyone is viable. Even you.",
    "Nothing to see here. Just a box.",
    "Do not call it Melee 2.",
    "The plus stands for plus frames.",
    "DACUS? Bless you.",
    "Stages: all of them. Legal: a handful.",
    "Turbo mode is a lifestyle.",
    "Build updated. Muscle memory not found.",
    "Found in the wild: a Wii that still works.",
    "Recovery so long it needs a passport.",
    "Netplay ping: 40. Excuses: 400.",
    "Wavedashing is a feature. We checked.",
    "The banana peel is only decoration.",
    "Hitstun you can trust.",
    "Your alt costume adds 5% damage. Source: trust me.",
    "Crawl, wall jump, glide, panic.",
    "Someone patched the patch.",
    "If the box moves, no it did not.",
    "Motion controls? We do not talk about them.",
    "SD card found. Social life not found.",
    "One more replay, then sleep. Promise.",
];

/// Remarks of a theme with humor.
fn remarks(theme: Theme) -> &'static [&'static str; 24] {
    match theme {
        Theme::Melee => &MELEE,
        Theme::ProjectPlus => &PROJECT_PLUS,
        _ => &NORWEGIAN,
    }
}

/// A remark for this moment. It changes every 25 seconds.
pub fn remark(theme: Theme, seconds: f64) -> &'static str {
    let list = remarks(theme);
    // The step visits all of them before one comes back.
    list[(seconds / 25.0) as usize * 7 % list.len()]
}

/// The remark for someone who presses a button very fast.
pub fn fast(theme: Theme) -> &'static str {
    match theme {
        Theme::Melee => "That is a multishine. Someone call a doctor for that thumb.",
        Theme::ProjectPlus => "Easy. That button has a family.",
        _ => "Rolig nå, dette er ikke Birken.",
    }
}

/// The remark when no controller is connected.
pub fn empty(theme: Theme) -> &'static str {
    match theme {
        Theme::Melee => "No controller. That is a john.",
        Theme::ProjectPlus => "No controller found. Did you look under the box?",
        _ => "Ingen kontroller her. Den er sikkert på hytta.",
    }
}

/// Damage at which the target on the little TV is knocked out.
pub const KNOCKOUT: u32 = 150;

/// Everything that is measured, for the cards with odd units.
#[derive(Clone, Copy, Default)]
pub struct Measured {
    pub hz: f32,
    pub best_cps: u32,
    pub presses: u32,
    pub circle_error: Option<f32>,
    pub center_error: Option<f32>,
}

/// Title and lines of the card with odd units.
pub fn units(theme: Theme, m: Measured) -> (&'static str, Vec<(&'static str, String)>) {
    match theme {
        Theme::Melee => ("Melee units", smash_units(m, ["Mangos eaten", "Notches", "Stick"], ["Blessed by the notch gods", "Tournament legal", "Friendlies only"], [
            "No johns possible",
            "Walks a little by itself",
            "Runs off the stage alone",
        ])),
        Theme::ProjectPlus => ("Project+ units", smash_units(m, ["Boxes searched", "Roundness", "Stick"], ["Rounder than Kirby", "Round enough for ranked", "Potato, but fast"], [
            "0% tripping",
            "2% tripping",
            "This is Brawl again",
        ])),
        _ => ("Norske måleenheter", norwegian_units(m.hz, m.best_cps, m.presses, m.circle_error, m.center_error)),
    }
}

fn smash_units(m: Measured, names: [&'static str; 3], round: [&str; 3], calm: [&str; 3]) -> Vec<(&'static str, String)> {
    let grade = |v: Option<f32>, limits: [f32; 2], texts: [&str; 3], wait: &str| match v {
        None => wait.to_owned(),
        Some(e) if e < limits[0] => texts[0].to_owned(),
        Some(e) if e < limits[1] => texts[1].to_owned(),
        Some(_) => texts[2].to_owned(),
    };
    // Both games show 59.94 frames per second.
    let rate = if m.hz > 0.0 { format!("{:.1} reports per frame", m.hz / 59.94) } else { "Waiting for the set to start".into() };
    // A match lasts eight minutes at most.
    let pace = if m.best_cps > 0 { format!("{} presses per match", m.best_cps * 480) } else { "Still on the character screen".into() };
    vec![
        ("Update rate", rate),
        ("At your best pace", pace),
        (names[0], format!("{:.1}", m.presses as f32 / 50.0)),
        (names[1], grade(m.circle_error, [0.03, 0.08], round, "Roll the stick first")),
        (names[2], grade(m.center_error, [0.02, 0.06], calm, "Let go of the stick")),
    ]
}

/// Real measurements in units that make sense in Norway.
fn norwegian_units(hz: f32, best_cps: u32, presses: u32, circle_error: Option<f32>, center_error: Option<f32>) -> Vec<(&'static str, String)> {
    let rate = match hz {
        h if h <= 0.0 => "Dugnaden har ikke startet".to_owned(),
        h => format!("{h:.0} vafler i sekundet"),
    };
    // A woodpecker hits a tree about 20 times per second.
    let pecks = match best_cps {
        0 => "Hakkespetten sover".to_owned(),
        n => format!("{} % hakkespett", n * 5),
    };
    let skis = match presses {
        0 => "Smører skiene".to_owned(),
        // About three meters of track for each push, and 54 km from Rena to Lillehammer.
        n if n * 3 >= 54_000 => "I mål på Birken. Gratulerer!".to_owned(),
        n => format!("{} m gått, {:.1} km igjen", n * 3, 54.0 - n as f32 * 0.003),
    };
    let round = match circle_error {
        None => "Rull stikken rundt kanten",
        Some(e) if e < 0.03 => "Rund som en lefse",
        Some(e) if e < 0.08 => "Rund nok for folk flest",
        Some(_) => "Stikken tror den er noe",
    };
    let calm = match center_error {
        None => "Slipp stikken, så ser vi",
        Some(e) if e < 0.02 => "Stille som Finnmarksvidda",
        Some(e) if e < 0.06 => "Lett bris på Karmøy",
        Some(_) => "Full storm på Stad",
    };
    vec![
        ("Oppdatering", rate),
        ("Klikkefart", pecks),
        ("Birken-meter", skis),
        ("Janteloven", round.to_owned()),
        ("Værmelding for stikken", calm.to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_go_both_ways() {
        assert_eq!(Date::new(1970, 1, 1).days(), 0);
        assert_eq!(Date::new(2000, 3, 1).days(), 11_017);
        for n in -1000..40_000 {
            assert_eq!(Date::from_days(n).days(), n);
        }
        assert_eq!(Date::from_days(Date::new(2024, 2, 28).days() + 1), Date::new(2024, 2, 29));
        assert!((2024..2100).contains(&Date::today().year));
    }

    #[test]
    fn easter_is_found() {
        for (y, m, d) in [(2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28), (2030, 4, 21), (2038, 4, 25)] {
            assert_eq!(easter(y), Date::new(y, m, d));
        }
    }

    #[test]
    fn the_calendar_knows_the_holidays() {
        for (m, d, want) in [
            (1, 1, Theme::NewYear),
            (1, 20, Theme::Winter),
            (2, 14, Theme::Valentine),
            (3, 17, Theme::StPatrick),
            (4, 5, Theme::Easter),
            (4, 7, Theme::Spring),
            (5, 17, Theme::Norway),
            (6, 23, Theme::Midsummer),
            (7, 10, Theme::Summer),
            (9, 30, Theme::Autumn),
            (10, 31, Theme::Halloween),
            (12, 24, Theme::Christmas),
            (12, 31, Theme::NewYear),
        ] {
            assert_eq!(for_date(Date::new(2026, m, d)), want, "{m}-{d}");
        }
    }

    #[test]
    fn own_colors_stay_untouched() {
        let own = Looks { accent: [1, 2, 3], radius: 9, cycle: true, ..Default::default() };
        let day = Date::new(2026, 12, 26);
        let mut s = Special::default();
        assert_eq!(s.over(&own, day), own);
        s.theme = Some(Theme::Norway);
        let shown = s.over(&own, day);
        assert_eq!((shown.accent, shown.radius, shown.cycle), (Theme::Norway.colors().accent, 9, false));
        s.calendar = true;
        assert_eq!(s.over(&own, day).accent, Theme::Christmas.colors().accent);
    }

    #[test]
    fn norwegian_units_follow_the_measurements() {
        let u = norwegian_units(1000.0, 11, 1000, Some(0.01), Some(0.10));
        let texts: Vec<&str> = u.iter().map(|x| x.1.as_str()).collect();
        let want = ["1000 vafler i sekundet", "55 % hakkespett", "3000 m gått, 51.0 km igjen", "Rund som en lefse", "Full storm på Stad"];
        assert_eq!(texts, want);
        assert!(norwegian_units(0.0, 0, 18_000, None, None)[2].1.starts_with("I mål"));
    }

    #[test]
    fn all_remarks_get_their_turn() {
        for theme in [Theme::Norway, Theme::Melee, Theme::ProjectPlus] {
            let seen: std::collections::HashSet<_> = (0..24).map(|i| remark(theme, i as f64 * 25.0 + 1.0)).collect();
            assert_eq!(seen.len(), 24, "{theme:?}");
        }
        assert_eq!(Theme::SEASONS.len() + Theme::HOLIDAYS.len() + Theme::SMASH.len() + 1, Theme::ALL.len());
    }

    #[test]
    fn smash_units_follow_the_measurements() {
        let m = Measured { hz: 1000.0, best_cps: 10, presses: 125, circle_error: Some(0.01), center_error: Some(0.09) };
        let (title, u) = units(Theme::Melee, m);
        let texts: Vec<&str> = u.iter().map(|x| x.1.as_str()).collect();
        assert_eq!(title, "Melee units");
        assert_eq!(texts, ["16.7 reports per frame", "4800 presses per match", "2.5", "Blessed by the notch gods", "Runs off the stage alone"]);
        assert_eq!(units(Theme::ProjectPlus, Measured::default()).1.len(), 5);
    }

    #[test]
    fn humor_has_its_own_switches() {
        let day = Date::new(2026, 7, 1);
        let mut s = Special { theme: Some(Theme::Melee), ..Default::default() };
        assert_eq!(s.humor(day), Some(Theme::Melee));
        s.smash_jokes = false;
        assert_eq!(s.humor(day), None);
        s.theme = Some(Theme::Norway);
        assert_eq!(s.humor(day), Some(Theme::Norway));
        s.theme = Some(Theme::Winter);
        assert_eq!(s.humor(day), None);
    }
}
