//! Knowledge and tools for speedrunning: exact times from videos, frame rates of consoles and the
//! words that runners use.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Ticked points of the list before a run.
    pub ready: u32,
}

/// "1:02:03.456" with as many parts as needed.
pub fn clock(seconds: f64, digits: usize) -> String {
    let unit = 10f64.powi(digits as i32);
    // Rounded once, so that 59.9996 does not become 60.000 seconds.
    let all = (seconds.abs() * unit).round();
    let sign = if seconds < 0.0 && all > 0.0 { "−" } else { "" };
    let whole = (all / unit).floor();
    let rest = all - whole * unit;
    let (h, m, s) = ((whole / 3600.0).floor(), (whole / 60.0).floor() % 60.0, whole % 60.0);
    let part = if digits == 0 { String::new() } else { format!(".{:0digits$}", rest as u64) };
    match (h > 0.0, m > 0.0) {
        (true, _) => format!("{sign}{h}:{m:02}:{s:02}{part}"),
        (_, true) => format!("{sign}{m}:{s:02}{part}"),
        _ => format!("{sign}{s}{part}"),
    }
}

/// Reads "1:02:03.456", "83.5" or "1h 2m 3s 456ms".
pub fn parse_time(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase().replace(',', ".");
    if t.is_empty() {
        return None;
    }
    if t.contains(['h', 'm', 's']) {
        let mut total = 0.0;
        let mut number = String::new();
        let mut unit = String::new();
        let mut take = |number: &mut String, unit: &mut String| -> Option<()> {
            let n: f64 = number.parse().ok()?;
            total += n * match unit.as_str() {
                "h" => 3600.0,
                "m" | "min" => 60.0,
                "s" | "sec" => 1.0,
                "ms" => 0.001,
                _ => return None,
            };
            number.clear();
            unit.clear();
            Some(())
        };
        for c in t.chars().filter(|c| !c.is_whitespace()) {
            if c.is_ascii_digit() || c == '.' {
                if !unit.is_empty() {
                    take(&mut number, &mut unit)?;
                }
                number.push(c);
            } else {
                unit.push(c);
            }
        }
        take(&mut number, &mut unit)?;
        return Some(total);
    }
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit() || c == '.')) {
        return None;
    }
    // Only the seconds can have a fraction.
    if parts[..parts.len() - 1].iter().any(|p| p.contains('.')) {
        return None;
    }
    parts.iter().try_fold(0.0, |all, p| p.parse::<f64>().ok().map(|n| all * 60.0 + n))
}

/// The frame of a video that somebody means: a whole number is a frame, anything else is a time.
/// The text that YouTube copies with "Copy debug info" works too.
pub fn parse_frame(text: &str, fps: f64) -> Option<i64> {
    let t = text.trim();
    if t.starts_with('{') {
        // Only the current time of the video matters in there.
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        let time = &v["cmt"];
        let s = time.as_str().and_then(|s| s.trim().parse().ok()).or(time.as_f64())?;
        return frame_at(s, fps);
    }
    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
        return t.parse().ok();
    }
    frame_at(parse_time(t)?, fps)
}

fn frame_at(seconds: f64, fps: f64) -> Option<i64> {
    // A time that sits right on a frame must not fall into the one before it.
    let f = (seconds * fps + 0.001).floor();
    (f.is_finite() && (0.0..1e12).contains(&f)).then_some(f as i64)
}

/// The exact time of a run in a video.
#[derive(Clone, Debug, PartialEq)]
pub struct Retime {
    pub start: i64,
    pub end: i64,
    pub fps: f64,
    /// Frames of loading screens.
    pub loads: i64,
}

impl Retime {
    pub fn with_loads(&self) -> f64 {
        (self.end - self.start) as f64 / self.fps
    }

    pub fn without_loads(&self) -> f64 {
        (self.end - self.start - self.loads) as f64 / self.fps
    }

    /// The text that people add to a submission, so that everybody can check it.
    pub fn note(&self) -> String {
        let mut t = format!(
            "Retimed at {} fps. Start: frame {}, end: frame {}. Time: {}",
            trim(self.fps),
            self.start,
            self.end,
            clock(self.with_loads(), 3)
        );
        if self.loads > 0 {
            t += &format!(". Without {} frames of loading: {}", self.loads, clock(self.without_loads(), 3));
        }
        t
    }
}

/// A number without useless zeros.
pub fn trim(n: f64) -> String {
    let t = format!("{n:.4}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// How often consoles draw. The numbers are from TASVideos, whose tools have to match the real
/// hardware exactly.
pub const SYSTEMS: [(&str, f64); 20] = [
    ("60 fps video or PC game", 60.0),
    ("30 fps video", 30.0),
    ("59.94 fps video (NTSC capture)", 60_000.0 / 1001.0),
    ("29.97 fps video (NTSC capture)", 30_000.0 / 1001.0),
    ("50 fps video (PAL capture)", 50.0),
    ("NES and SNES", 60.0988),
    ("NES and SNES, PAL", 50.0070),
    ("Game Boy, Color and Advance", 59.7275),
    ("Mega Drive and Genesis", 59.9228),
    ("Mega Drive, PAL", 49.7015),
    ("Master System", 59.9228),
    ("PC Engine", 59.826),
    ("Saturn", 59.883),
    ("PlayStation", 59.94),
    ("PlayStation, PAL", 49.76),
    ("Nintendo 64, GameCube and Wii", 59.94),
    ("Nintendo 64, GameCube and Wii, PAL", 50.0),
    ("Nintendo DS", 59.8261),
    ("Nintendo 3DS", 59.831),
    ("Switch, PS4, PS5 and Xbox at 60 fps", 60.0),
];

/// The three ways to measure a run.
pub const METHODS: [(&str, &str, &str); 3] = [
    ("RTA", "Real time", "A clock runs from the start to the end, with loading, menus and pauses. Simple and fair on consoles, where everybody has the same hardware."),
    ("LRT", "Real time without loads", "Loading screens are taken out, so that a fast SSD does not win the run. Common for PC games. Auto splitters often do this for you."),
    ("IGT", "In-game time", "The game measures itself. Check what its clock does in menus, cutscenes and after a death, because that decides the best strategy."),
];

pub const STEPS: [(&str, &str); 8] = [
    ("Choose a game that you love", "You will see it hundreds of times. Look at its leaderboard and its community: guides, a Discord server and active moderators help more than an easy world record."),
    ("Choose one category", "Any% means reaching the end as fast as possible, 100% means doing everything. Start with the shortest category that has a written route, or with single levels."),
    ("Read the rules before the first run", "They say when the time starts and ends, which versions, emulators and controllers are allowed, and what the video must show. A great run under the wrong rules does not count."),
    ("Learn the route", "Watch the best run once for fun and once with a notepad. Write down every part with its safe way. Fast tricks that fail half of the time come later."),
    ("Practice parts, not runs", "Use save files, save states or practice mods for the hardest 30 seconds. Ten tries at one trick teach more than one full run."),
    ("Set up a program for splits", "Splits show where time is lost. Compare with your own best, not with the world record. LiveSplit is the usual program for that."),
    ("Record every attempt", "Record the whole game picture with sound and without cuts. Many leaderboards need a video, and the best run always comes when nothing is recording."),
    ("Submit and stay honest", "Send the video, the version and the system. Moderators may measure the time again, and a small correction is normal."),
];

/// Before a run. The position is the bit in the settings.
pub const READY: [(&str, &str); 10] = [
    ("The right version, language and region", "Text speed and frame rate can differ."),
    ("A new save file, or the one that the rules ask for", ""),
    ("The recording runs, with game sound", "Look at a short test first."),
    ("Enough free space for a long video", ""),
    ("Your split program shows the right category", "And its last attempt is cleared."),
    ("The controller has no drift and no stuck button", "The Sticks tab shows it in seconds."),
    ("Turbo and macros are off", "Nearly every leaderboard forbids them."),
    ("The battery is full, or the cable is in", ""),
    ("Notifications and updates are off", ""),
    ("Hands are warm and water is ready", ""),
];

pub const TOOLS: [(&str, &str, &str); 11] = [
    ("speedrun.com", "https://www.speedrun.com", "Leaderboards, rules, guides and forums for most games. Every game page links to its community."),
    ("LiveSplit", "https://livesplit.org", "The usual split program for Windows, with auto splitters and load removal for many games."),
    ("LiveSplit One", "https://one.livesplit.org", "The same idea in the browser, for phones, Mac and Linux."),
    ("OBS Studio", "https://obsproject.com", "Free recording and streaming. PadVoid's input viewer has a green screen for it."),
    ("LosslessCut", "https://github.com/mifi/lossless-cut", "Cuts videos without encoding them again. It takes seconds, and no frame changes."),
    ("Discord", "https://discord.com", "Most games have their runners on a server. The leaderboard of a game usually links to it."),
    ("yt-dlp", "https://github.com/yt-dlp/yt-dlp", "Saves your own runs as files, so that you can step through single frames."),
    ("Avidemux", "https://avidemux.sourceforge.net", "Shows videos frame by frame, for exact start and end points."),
    ("TASVideos", "https://tasvideos.org", "Runs made with tools, and deep knowledge about glitches and frame rates."),
    ("Speed Demos Archive", "https://speeddemosarchive.com", "One of the oldest archives, with strict quality rules and commented runs."),
    ("PCGamingWiki", "https://www.pcgamingwiki.com", "How to limit the frame rate, skip intros and find save files of PC games."),
];

pub const WORDS: [(&str, &str); 72] = [
    ("100%", "A category in which everything counts, as the community defines it."),
    ("ACE", "Arbitrary code execution. The player makes the game run data as a program, often to jump to the credits."),
    ("Any%", "Reach the end as fast as possible, no matter how much is left out."),
    ("Auto splitter", "A script that reads the game and splits at the right moment."),
    ("Backup strat", "The plan for when a trick has failed."),
    ("Buffering", "Holding or entering an input early, so that it happens in the first possible frame."),
    ("Category extension", "A leaderboard for unusual goals that do not fit the main one."),
    ("Choke", "Losing a very good run near the end."),
    ("Clip", "Passing through a wall or a floor."),
    ("Comparison", "The times that you are measured against, such as your best run."),
    ("Credits warp", "A glitch that starts the ending directly."),
    ("Cutscene skip", "Leaving out a scene, by a button or by a glitch."),
    ("Cycle", "Something that repeats, such as a moving platform. Being too late costs a whole round."),
    ("Damage boost", "Getting hit on purpose to move faster or farther."),
    ("Death warp", "Dying on purpose, because the way back is shorter."),
    ("Deathless", "A run without dying."),
    ("Despawn", "Making an object or enemy disappear, usually by distance."),
    ("Dupe", "Getting more than one of an item by a glitch."),
    ("Estimate", "The time that a marathon plans for a run."),
    ("Frame perfect", "There is only one frame in which the input works. At 60 fps that is 16.7 milliseconds."),
    ("Full game", "A run from start to finish, not a single level."),
    ("Glitchless", "A category without glitches. The rules say what counts as one."),
    ("Gold split", "The fastest time that you have ever had in one part."),
    ("Grinding", "Many attempts in a row to beat a time."),
    ("Hardlock", "The game stops completely and has to be restarted."),
    ("I-frames", "The short time in which nothing can hurt you, for example after a hit."),
    ("IGT", "In-game time, measured by the game itself."),
    ("IL", "Individual level. One level as its own leaderboard."),
    ("Lag frame", "A frame in which the game was too busy and did nothing. Fewer objects on the screen can prevent it."),
    ("Load removal", "Taking loading screens out of the time."),
    ("Low%", "Finish with as few items or upgrades as possible."),
    ("LRT", "Load removed time."),
    ("Manip", "Doing the same inputs each time so that the game's chance gives the same result."),
    ("Marathon", "An event with many runs in a row, often for charity."),
    ("Marathon strat", "A safer way for a live show, where a reset is not possible."),
    ("Mash", "Pressing as fast as you can, usually through text. The Live tab counts your presses per second."),
    ("Menuing", "Moving through menus quickly and without mistakes."),
    ("Moderator", "Somebody who checks runs and looks after the rules of a game."),
    ("Movement tech", "Ways to move that are faster than running."),
    ("NG+", "New game plus. A second game that keeps items from the first."),
    ("NMG", "No major glitches. The rules list what is not allowed."),
    ("Obsolete", "An older run of somebody who has a faster one now."),
    ("OoB", "Out of bounds. Outside of the area that the game wants you in."),
    ("Pace", "How a run is doing compared with an earlier one."),
    ("Pause buffer", "Pausing again and again to hit an exact frame. Some rules forbid it."),
    ("PB", "Personal best."),
    ("Possible time save", "Your best run compared with the gold splits. It shows which part is worth practicing."),
    ("Quick kill", "Beating a boss much faster than planned."),
    ("Race", "Several runners start together. A reset means a loss."),
    ("Reset", "Giving up an attempt and starting again."),
    ("Retime", "Measuring a run again from its video, frame by frame."),
    ("RNG", "The game's random numbers, and so everything that depends on luck."),
    ("Route", "The plan of a run: what to do in which order."),
    ("RTA", "Real time attack. The time on a normal clock."),
    ("Save warp", "Saving and loading to get to another place."),
    ("Savestate", "A copy of the whole game at one moment. Great for practice, not allowed in runs."),
    ("Segment", "The part between two splits."),
    ("Sequence break", "Doing things in an order that the game did not plan."),
    ("Setup", "Steps that bring you to an exact place or angle, so that a hard trick becomes easy."),
    ("Skip", "Leaving out a part of the game."),
    ("Softlock", "The game still runs, but you cannot go on."),
    ("Splits", "The times at the end of each part."),
    ("Storage", "A glitch that keeps an action or a state for later."),
    ("Strat", "Short for strategy. One way to do a part."),
    ("Subpixel", "Positions that are finer than the pixels on the screen. They can decide whether a trick works."),
    ("Sum of best", "All gold splits together. The best time that you could have with what you can do now."),
    ("TAS", "Tool-assisted. Made frame by frame with an emulator, to show what is possible."),
    ("Turbo", "A function that presses a button by itself. Not allowed on most leaderboards."),
    ("Verified", "A moderator has checked the run."),
    ("World record", "The fastest verified run of a category."),
    ("Wrong warp", "A door or a warp that takes you to the wrong place, on purpose."),
    ("Zip", "Being pushed through the level at high speed, often from inside a wall."),
];

/// Words that fit the search, those with a matching name first.
pub fn words(search: &str) -> Vec<&'static (&'static str, &'static str)> {
    let want = search.trim().to_lowercase();
    let mut out: Vec<_> = WORDS.iter().filter(|w| w.0.to_lowercase().contains(&want)).collect();
    out.extend(WORDS.iter().filter(|w| !w.0.to_lowercase().contains(&want) && w.1.to_lowercase().contains(&want)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_and_read() {
        assert_eq!(clock(3723.456, 3), "1:02:03.456");
        assert_eq!(clock(59.9996, 3), "1:00.000");
        assert_eq!(clock(5.0, 0), "5");
        assert_eq!(clock(-1.25, 2), "−1.25");
        for (text, s) in [("1:02:03.456", 3723.456), ("83.5", 83.5), ("1h 2m 3s 456ms", 3723.456), ("2m30s", 150.0), ("0:07,25", 7.25)] {
            assert!((parse_time(text).unwrap() - s).abs() < 1e-9, "{text}");
        }
        for text in ["", "abc", "1:2:3:4", "1.5:30", "5 parrots", "1::2"] {
            assert_eq!(parse_time(text), None, "{text}");
        }
    }

    #[test]
    fn videos_are_measured_in_frames() {
        assert_eq!(parse_frame("754", 60.0), Some(754));
        assert_eq!(parse_frame("0:12.5", 60.0), Some(750));
        assert_eq!(parse_frame(r#"{"ns":"yt","cmt":"12.517","vfmt":"299"}"#, 60.0), Some(751));
        assert_eq!(parse_frame("{broken", 60.0), None);
        let r = Retime { start: 750, end: 6157, fps: 60.0, loads: 607 };
        assert_eq!(clock(r.with_loads(), 3), "1:30.117");
        assert_eq!(clock(r.without_loads(), 3), "1:20.000");
        assert!(r.note().contains("frame 750") && r.note().contains("1:20.000"));
        assert_eq!((trim(60.0), trim(60_000.0 / 1001.0)), ("60".into(), "59.9401".into()));
    }

    #[test]
    fn the_words_are_in_order_and_can_be_found() {
        let key = |w: &str| w.to_lowercase();
        assert!(WORDS.windows(2).all(|w| key(w[0].0) < key(w[1].0)), "{:?}", WORDS.windows(2).find(|w| key(w[0].0) >= key(w[1].0)));
        assert_eq!(words("rta")[0].0, "RTA");
        assert_eq!(words("").len(), WORDS.len());
        assert!(words("luck").iter().any(|w| w.0 == "RNG"));
        assert!(READY.len() <= 32);
    }
}
