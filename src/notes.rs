//! Quiet remarks about results that are out of the ordinary. The window only shows how many there
//! are, and explains them when somebody asks.

use crate::gate;
use crate::keys::{KeyLive, KeyboardInfo};
use crate::metrics::{ClickStat, RateSummary};
use crate::model::{Battery, ChargeState, DeviceInfo, Family, InputApi};
use crate::mouse::{BUTTONS, MouseInfo, MouseLive, Snap};
use crate::snapback::{Level, level};
use crate::stick::{Finding, StickTracker};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub title: String,
    pub text: String,
}

impl Note {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self { title: title.into(), text: text.into() }
    }
}

/// Everything that is looked at for a controller.
pub struct Readings<'a> {
    pub now: Instant,
    pub info: &'a DeviceInfo,
    pub sticks: [&'a StickTracker; 2],
    pub triggers: [f32; 2],
    /// The furthest pull of each trigger.
    pub trigger_max: [f32; 2],
    pub clicks: &'a [(u8, ClickStat)],
    pub rate: &'a RateSummary,
    /// The rate that the controller asks for.
    pub usual_hz: Option<f32>,
    pub drops: usize,
    /// Degrees per second that the gyroscope reads while the controller lies still.
    pub drift: Option<f32>,
    pub battery: Option<Battery>,
}

/// Two presses with a shorter gap cannot come from a finger.
pub const BOUNCE: Duration = Duration::from_millis(20);

fn percent(v: f32) -> String {
    format!("{:.0}%", v.abs() * 100.0)
}

/// The direction in the middle of a sentence.
fn side(angle: f32) -> String {
    gate::direction(angle.rem_euclid(360.0)).to_lowercase()
}

fn stick(out: &mut Vec<Note>, name: &str, t: &StickTracker, digital: bool) {
    if let Some(c) = t.center_error().filter(|c| *c > 0.08) {
        out.push(Note::new(
            format!("The {name} stick rests at {}", percent(c)),
            "Let go of the stick a few times. If it stays away from the center, games with a small deadzone see it as movement. Compressed air, a \
             calibration or a new stick module can help. Raise the deadzone until then.",
        ));
    }
    if digital {
        return;
    }
    if let Finding::Found { value, angle } = t.incomplete_range() {
        let at = angle.map_or(String::new(), |a| format!(" ({})", side(a)));
        out.push(Note::new(
            format!("The {name} stick only reaches {}{at}", percent(value)),
            "Full speed needs full tilt. Roll the stick again with firm pressure. If the direction stays short, calibrate the stick or lower the \
             outer deadzone in the game.",
        ));
    }
    if let Some(a) = t.edge.asymmetry().filter(|a| *a > 0.08) {
        out.push(Note::new(
            format!("The {name} stick is uneven by {}", percent(a)),
            "Opposite directions reach a different distance. That is common for an uncalibrated or worn stick.",
        ));
    }
    if let Finding::Found { value, .. } = t.cardinal_snapping()
        && value > 3.0
    {
        out.push(Note::new(
            format!("The {name} stick snaps to straight directions"),
            format!("Angles up to {value:.0}° beside up, down, left and right are reported as straight. Fine aiming next to these directions is lost."),
        ));
    }
    if let Some((sector, size)) = t.snapback.worst()
        && level(size) == Level::Strong
    {
        out.push(Note::new(
            format!("The {name} stick swings back by {}", percent(size)),
            format!(
                "When you let go from {}, the stick passes the center so far that games see a tilt to the other side. The snapback viewer in the Sticks tab \
                 shows the curve.",
                side(sector as f32 * 45.0)
            ),
        ));
    }
}

pub fn controller(r: &Readings, button: impl Fn(u8) -> String) -> Vec<Note> {
    let mut out = Vec::new();
    let i = r.info;
    // Box controllers send a few fixed positions and have no spring.
    let digital = matches!(i.family, Family::BoxController | Family::AnalogKeyboard);
    for (on, name, t) in [(i.layout.left_stick, "left", r.sticks[0]), (i.layout.right_stick, "right", r.sticks[1])] {
        if on {
            stick(&mut out, name, t, digital);
        }
    }
    for (n, name) in [(0, "left"), (1, "right")] {
        let (now, most) = (r.triggers[n], r.trigger_max[n]);
        let pulls = r.clicks.iter().find(|c| c.0 == [crate::model::btn::L2, crate::model::btn::R2][n]).map_or(0, |c| c.1.total);
        if i.layout.triggers && !digital && pulls >= 4 && (0.4..0.95).contains(&most) {
            out.push(Note::new(
                format!("The {name} trigger stops at {}", percent(most)),
                "It never reached the end although it was pulled several times. A trigger stop, a plug or dirt can cause that. Racing games need the full way.",
            ));
        }
        if i.layout.triggers && (0.04..0.25).contains(&now) && r.rate.idle && r.rate.total > 200 {
            out.push(Note::new(
                format!("The {name} trigger rests at {}", percent(now)),
                "Nobody seems to pull it, but it does not read zero. Some games then brake or aim by themselves. Pull it once and let it snap back.",
            ));
        }
    }
    for (b, c) in r.clicks {
        if c.bounces >= 2 {
            out.push(Note::new(
                format!("{} pressed twice by itself, {} times", button(*b), c.bounces),
                "Presses with less than 20 ms between them do not come from a finger. That can be a worn contact, a very light press or a turbo function.",
            ));
        }
        if c.down_since.is_some_and(|t| r.now.saturating_duration_since(t) > Duration::from_secs(45)) {
            out.push(Note::new(format!("{} has been down for a long time", button(*b)), "If nobody holds it, the button is stuck."));
        }
    }
    let hz = r.rate.hz;
    if r.rate.samples > 400 && hz > 0.0 {
        if r.rate.jitter_ms > r.rate.mean_ms * 0.6 && r.rate.jitter_ms > 0.8 {
            out.push(Note::new(
                "Reports arrive unevenly",
                format!(
                    "They come every {:.1} ms on average, but the gaps differ by {:.1} ms. A USB hub, a weak wireless signal or a busy PC can cause that.",
                    r.rate.mean_ms, r.rate.jitter_ms
                ),
            ));
        }
        if let Some(usual) = r.usual_hz.filter(|u| r.rate.peak_hz < u * 0.6) {
            out.push(Note::new(
                "Slower than it could be",
                format!("The controller asks the PC for {usual:.0} reports per second, but only {hz:.0} arrive. Move a stick in circles and look again. If it stays low, try another USB port without a hub."),
            ));
        }
    }
    if r.drops == 1 {
        out.push(Note::new("The connection was lost once", "It came back by itself. If this happens again, try another cable or move the receiver closer."));
    }
    if let Some(d) = r.drift.filter(|d| *d > 3.0) {
        out.push(Note::new(
            format!("The gyroscope drifts by {d:.1} degrees per second"),
            "Put the controller on a table for a few seconds. Many controllers calibrate themselves there, others have a function for it.",
        ));
    }
    if let Some(b) = r.battery
        && b.state != ChargeState::Charging
        && b.percent.is_some_and(|p| p <= 15)
    {
        out.push(Note::new("The battery is nearly empty", "Some controllers report less often or vibrate weaker with a low battery, so test again after charging."));
    }
    if matches!(i.api, InputApi::GameCubeAdapter { .. }) && r.rate.samples > 200 && hz > 0.0 && hz < 200.0 {
        out.push(Note::new(
            format!("The adapter reports {hz:.0} times per second"),
            "That is normal for an original one at its own speed. Many Slippi players raise it to 1000 with a filter driver, and a GC Ultimate in Slippi mode sends 1000 by itself.",
        ));
    }
    if matches!(i.api, InputApi::XInput { .. }) && i.vid == Some(0x2E8A) {
        out.push(Note::new("This controller also has a faster mode", "HOJA controllers such as the GC Ultimate send 1000 reports per second and motion in SInput mode. Hold B while you plug it in."));
    }
    out
}

fn slow(out: &mut Vec<Note>, asked: Option<u32>, measured: Option<f32>, how: &str) {
    if let (Some(a), Some(m)) = (asked, measured)
        && m < a as f32 * 0.6
    {
        out.push(Note::new(
            "Slower than it could be",
            format!("The device asks the PC for {a} reports per second, but only about {m:.0} arrive. {how} If it stays low, try another USB port without a hub."),
        ));
    }
}

pub fn keyboard(info: Option<&KeyboardInfo>, l: &KeyLive, now: Instant, mut name: impl FnMut(crate::keys::Key) -> String) -> Vec<Note> {
    let mut out = Vec::new();
    for (key, s) in &l.stats {
        if s.bounces >= 2 {
            out.push(Note::new(
                format!("{} pressed twice by itself, {} times", name(*key), s.bounces),
                "A press this soon after the release is faster than a finger. On normal switches it means a worn contact, and compressed air or a new switch helps.",
            ));
        }
        if s.down.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(45)) {
            out.push(Note::new(format!("{} has been down for a long time", name(*key)), "If nobody holds it, the key is stuck."));
        }
    }
    // Keys show the rate only roughly, and Windows blurs everything above 1000 Hz.
    let asked = info.and_then(KeyboardInfo::rate).map(|r| r.min(1000));
    slow(&mut out, asked, l.report_gap().map(|g| 1000.0 / g), "Roll over many keys at once and look again.");
    out
}

pub fn mouse(info: Option<&MouseInfo>, l: &MouseLive, rate: &RateSummary) -> Vec<Note> {
    let mut out = Vec::new();
    for (b, name) in l.buttons.iter().zip(BUTTONS) {
        if b.bounces >= 2 {
            out.push(Note::new(
                format!("The {} button clicks twice by itself, {} times", name.to_lowercase(), b.bounces),
                "There were less than 25 ms between a release and the next press. That is typical for a worn switch. Some mice have a longer debounce time in their software, which hides it.",
            ));
        }
    }
    if l.wheel.wrong >= 2 {
        out.push(Note::new(
            format!("The wheel jumped back {} times", l.wheel.wrong),
            "Single steps went against the direction in the middle of a quick turn. Dust in the wheel is the usual reason. Compressed air often helps.",
        ));
    }
    if rate.samples > 1500 {
        slow(&mut out, info.and_then(MouseInfo::rate), Some(rate.peak_hz.max(rate.hz)), "Move the mouse fast in circles, because slow movement has less to report.");
        if rate.jitter_ms > rate.mean_ms * 1.5 && rate.jitter_ms > 0.8 {
            out.push(Note::new(
                "Reports arrive unevenly",
                format!("They come every {:.2} ms on average, but the gaps differ by {:.2} ms. A weak wireless signal, a hub or a busy PC can cause that.", rate.mean_ms, rate.jitter_ms),
            ));
        }
    }
    if let Some(Snap::Likely(share)) = l.snapping() {
        out.push(Note::new(
            "The mouse seems to straighten lines",
            format!("{share}% of your nearly straight strokes were exactly straight. Turn off angle snapping in the software of the mouse if you want to aim freely."),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Layout, Stick, btn};

    fn info() -> DeviceInfo {
        let hub = crate::hub::Hub::default();
        crate::hub::refresh(&hub, &crate::backend::demo::DemoBackend);
        hub.snapshot().devices[0].info.clone()
    }

    fn look(clicks: &[(u8, ClickStat)], rate: &RateSummary, triggers: [f32; 2], trigger_max: [f32; 2], left: &StickTracker) -> Vec<String> {
        let mut i = info();
        i.layout = Layout { left_stick: true, right_stick: false, triggers: true };
        let r = Readings { now: Instant::now(), info: &i, sticks: [left, left], triggers, trigger_max, clicks, rate, usual_hz: Some(1000.0), drops: 0, drift: None, battery: None };
        controller(&r, |b| format!("Button {b}")).into_iter().map(|n| n.title).collect()
    }

    #[test]
    fn a_healthy_controller_has_no_remarks() {
        let rate = RateSummary { hz: 998.0, peak_hz: 1000.0, mean_ms: 1.0, jitter_ms: 0.1, samples: 5000, total: 5000, ..Default::default() };
        let click = ClickStat { total: 20, ..Default::default() };
        assert_eq!(look(&[(btn::SOUTH, click.clone()), (btn::L2, click)], &rate, [0.0; 2], [1.0, 0.0], &StickTracker::default()), [""; 0]);
    }

    #[test]
    fn odd_results_are_explained() {
        let rate = RateSummary { hz: 250.0, peak_hz: 260.0, mean_ms: 4.0, jitter_ms: 3.9, samples: 5000, total: 5000, idle: true, ..Default::default() };
        let clicks = [(btn::SOUTH, ClickStat { total: 20, bounces: 3, ..Default::default() }), (btn::L2, ClickStat { total: 9, ..Default::default() })];
        let mut t = StickTracker::default();
        let start = Instant::now();
        for i in 0..6 {
            t.update(start + Duration::from_millis(i * 1000), Stick { x: 1.0, y: 0.0 });
            t.update(start + Duration::from_millis(i * 1000 + 10), Stick { x: 0.12, y: 0.0 });
            t.tick(start + Duration::from_millis(i * 1000 + 900));
        }
        let all = look(&clicks, &rate, [0.08, 0.0], [0.8, 0.0], &t);
        for want in ["The left stick rests at 12%", "The left trigger stops at 80%", "The left trigger rests at 8%", "Button 0 pressed twice", "Reports arrive unevenly", "Slower than it could be"] {
            assert!(all.iter().any(|t| t.starts_with(want)), "{want}: {all:?}");
        }
    }
}
