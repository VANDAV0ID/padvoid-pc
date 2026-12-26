//! Hears when a stick hits its rim or a button bottoms out, to time how late the report arrives.
//!
//! Lab rigs start their clock at the mechanical impact too. Sound is analysed as it arrives and
//! is neither stored nor sent.

use crate::latency::{Event, Watcher, median};
use crate::stick::Flick;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub at: Instant,
    pub loudness: f32,
}

/// Finds sudden clicks in a stream of samples.
#[derive(Default)]
pub struct ImpactDetector {
    last_sample: f32,
    floor: f32,
    /// Samples until the next click may be reported.
    quiet_left: u32,
    /// Start and loudest value of a click that is still being measured, and samples left to look at.
    open: Option<(Instant, f32, u32)>,
    seen: u64,
}

impl ImpactDetector {
    /// `start` is when the first sample was captured.
    pub fn feed(&mut self, start: Instant, rate: u32, samples: impl Iterator<Item = f32>, out: &mut Vec<Impact>) {
        let rate = rate.max(8000);
        for (i, x) in samples.enumerate() {
            // The change between samples favours sharp clicks over voices and hum.
            let edge = (x - self.last_sample).abs();
            self.last_sample = x;
            self.seen += 1;
            if let Some((at, peak, left)) = &mut self.open {
                *peak = peak.max(edge);
                *left -= 1;
                if *left == 0 {
                    out.push(Impact { at: *at, loudness: *peak });
                    self.open = None;
                    self.quiet_left = rate * 5 / 1000;
                }
                continue;
            }
            if self.seen <= u64::from(rate / 5) {
                // A plain average finds the background level quickly.
                self.floor += (edge - self.floor) / self.seen as f32;
                continue;
            }
            if self.quiet_left > 0 {
                self.quiet_left -= 1;
            } else if edge > (self.floor * 10.0).max(0.002) {
                let at = start + Duration::from_secs_f64(i as f64 / f64::from(rate));
                self.open = Some((at, edge, rate * 3 / 1000));
                continue;
            }
            // Follows slow changes of the background. Single clicks hardly move it.
            self.floor += (edge.min(self.floor * 4.0 + 1e-5) - self.floor) * 8.0 / rate as f32;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Stick,
    Button,
}

/// Pairs sounds with reports. Positive values mean that the report came after the sound.
#[derive(Default)]
pub struct SoundTest {
    pub part: Part,
    pub stick: Vec<f32>,
    pub button: Vec<f32>,
    /// Movements without a matching sound.
    pub missed: u32,
    impacts: VecDeque<Impact>,
    waiting: VecDeque<(Part, Instant)>,
    flicks: Watcher,
    presses: Watcher,
}

const BEFORE: Duration = Duration::from_millis(60);
const AFTER: Duration = Duration::from_millis(30);
/// Sound arrives in blocks, so it is given time to catch up.
const PATIENCE: Duration = Duration::from_millis(200);

impl SoundTest {
    pub fn update(&mut self, now: Instant, flick: Option<Flick>, press: Option<Event>, heard: impl Iterator<Item = Impact>) {
        self.impacts.extend(heard);
        while self.impacts.front().is_some_and(|i| now.saturating_duration_since(i.at) > Duration::from_secs(2)) {
            self.impacts.pop_front();
        }
        let flicked = self.flicks.new_event(flick.map(|f| Event { seq: f.seq, at: f.at }));
        // A slow push touches the rim without a click.
        if let Some(e) = flicked.filter(|_| flick.is_some_and(|f| f.travel < Duration::from_millis(90))) {
            self.waiting.push_back((Part::Stick, e.at));
        }
        if let Some(e) = self.presses.new_event(press) {
            self.waiting.push_back((Part::Button, e.at));
        }
        while let Some(&(part, at)) = self.waiting.front() {
            if now.saturating_duration_since(at) < PATIENCE {
                break;
            }
            self.waiting.pop_front();
            if part != self.part {
                continue;
            }
            // The finger makes a softer sound when it lands on the stick, so the loudest one counts.
            let near = |i: &&Impact| at.saturating_duration_since(i.at) <= BEFORE && i.at.saturating_duration_since(at) <= AFTER;
            match self.impacts.iter().filter(near).max_by(|a, b| a.loudness.total_cmp(&b.loudness)) {
                Some(i) => {
                    let ms = |d: Duration| d.as_secs_f32() * 1000.0;
                    let delay = ms(at.saturating_duration_since(i.at)) - ms(i.at.saturating_duration_since(at));
                    if part == Part::Stick { &mut self.stick } else { &mut self.button }.push(delay);
                }
                None => self.missed += 1,
            }
        }
    }

    /// How much later sticks arrive than buttons. The microphone's own delay cancels out.
    pub fn stick_minus_button(&self) -> Option<f32> {
        Some(median(&self.stick)? - median(&self.button)?)
    }

    /// With a lab value for the button, the difference becomes a full stick delay.
    pub fn estimate(&self, lab_button_ms: Option<f32>) -> Option<f32> {
        Some(lab_button_ms? + self.stick_minus_button()?)
    }
}

/// An open microphone. Dropping it closes the microphone.
#[cfg(windows)]
pub struct Recorder {
    _stream: cpal::Stream,
    pub name: String,
    heard: std::sync::Arc<std::sync::Mutex<(Vec<Impact>, Option<String>)>>,
}

#[cfg(windows)]
impl Recorder {
    pub fn start() -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use std::sync::{Arc, Mutex, PoisonError};
        let device = cpal::default_host().default_input_device().ok_or("No microphone was found.")?;
        let say = |e: cpal::Error| format!("The microphone could not be used: {e}");
        let name = device.to_string();
        let config = device.default_input_config().map_err(say)?;
        let (rate, channels) = (config.sample_rate(), usize::from(config.channels()).max(1));
        let heard = Arc::new(Mutex::new((Vec::new(), None::<String>)));
        let (to_data, to_error) = (heard.clone(), heard.clone());
        let mut detector = ImpactDetector::default();
        let mut found = Vec::new();
        let on_data = move |data: &cpal::Data, info: &cpal::InputCallbackInfo| {
            let t = info.timestamp();
            let age = t.callback.checked_duration_since(t.capture).unwrap_or_default();
            let start = Instant::now().checked_sub(age).unwrap_or_else(Instant::now);
            // The first channel is enough. Mixing channels could blur the click.
            use cpal::SampleFormat as F;
            match data.sample_format() {
                F::F32 => data.as_slice::<f32>().into_iter().for_each(|s| {
                    detector.feed(start, rate, s.iter().step_by(channels).copied(), &mut found);
                }),
                F::I16 => data.as_slice::<i16>().into_iter().for_each(|s| {
                    detector.feed(start, rate, s.iter().step_by(channels).map(|x| f32::from(*x) / 32768.0), &mut found);
                }),
                F::I32 => data.as_slice::<i32>().into_iter().for_each(|s| {
                    detector.feed(start, rate, s.iter().step_by(channels).map(|x| *x as f32 / 2_147_483_648.0), &mut found);
                }),
                _ => {}
            }
            to_data.lock().unwrap_or_else(PoisonError::into_inner).0.append(&mut found);
        };
        let on_error = move |e: cpal::Error| {
            to_error.lock().unwrap_or_else(PoisonError::into_inner).1 = Some(format!("The microphone stopped: {e}"));
        };
        let format = config.sample_format();
        if !matches!(format, cpal::SampleFormat::F32 | cpal::SampleFormat::I16 | cpal::SampleFormat::I32) {
            return Err(format!("This microphone's format ({format}) is not supported."));
        }
        let stream = device.build_input_stream_raw(config.into(), format, on_data, on_error, None).map_err(say)?;
        stream.play().map_err(say)?;
        Ok(Self { _stream: stream, name, heard })
    }

    pub fn take(&self) -> Vec<Impact> {
        std::mem::take(&mut self.heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner).0)
    }

    pub fn error(&self) -> Option<String> {
        self.heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner).1.clone()
    }
}

#[cfg(not(windows))]
pub struct Recorder {
    pub name: String,
}

#[cfg(not(windows))]
impl Recorder {
    pub fn start() -> Result<Self, String> {
        Err("The microphone test works only on Windows so far.".into())
    }

    pub fn take(&self) -> Vec<Impact> {
        Vec::new()
    }

    pub fn error(&self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Room noise with clicks at the given times (ms) and levels.
    fn sound(ms: u32, clicks: &[(f32, f32)]) -> Vec<f32> {
        let mut seed = 1u32;
        (0..RATE / 1000 * ms)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 16) as f32 / 65536.0 - 0.5;
                let t = i as f32 * 1000.0 / RATE as f32;
                let hum = 0.05 * (t * 0.05 * std::f32::consts::TAU).sin();
                let click: f32 = clicks
                    .iter()
                    .filter(|c| t >= c.0)
                    .map(|c| c.1 * (-(t - c.0) / 1.5).exp() * ((t - c.0) * 3.0 * std::f32::consts::TAU).cos())
                    .sum();
                hum + noise * 0.002 + click
            })
            .collect()
    }

    fn hear(samples: &[f32], start: Instant) -> Vec<Impact> {
        let mut d = ImpactDetector::default();
        let mut out = Vec::new();
        // Windows delivers sound in blocks of 10 ms.
        for (i, block) in samples.chunks(480).enumerate() {
            d.feed(start + Duration::from_millis(10) * i as u32, RATE, block.iter().copied(), &mut out);
        }
        out
    }

    #[test]
    fn clicks_are_found_to_a_fraction_of_a_millisecond() {
        let start = Instant::now();
        let found = hear(&sound(1500, &[(500.0, 0.3), (900.4, 0.1)]), start);
        let at: Vec<f32> = found.iter().map(|i| (i.at - start).as_secs_f32() * 1000.0).collect();
        assert_eq!(at.len(), 2, "{at:?}");
        assert!((at[0] - 500.0).abs() < 0.1 && (at[1] - 900.4).abs() < 0.1, "{at:?}");
        assert!(found[0].loudness > found[1].loudness);
    }

    #[test]
    fn noise_and_hum_are_not_clicks() {
        assert!(hear(&sound(3000, &[]), Instant::now()).is_empty());
    }

    #[test]
    fn delays_are_paired_and_the_microphone_delay_cancels_out() {
        let start = Instant::now();
        let at = |ms: f32| start + Duration::from_secs_f32(ms / 1000.0);
        // Everything is heard 6 ms late. True delays: stick 9 ms, button 4 ms.
        let clicks: Vec<(f32, f32)> = (0..12)
            .flat_map(|i| {
                let t = 1000.0 + 500.0 * i as f32;
                // The thumb lands softly 25 ms before the rim is hit.
                [(t - 25.0 + 6.0, 0.05), (t + 6.0, 0.3)]
            })
            .collect();
        let impacts = hear(&sound(8000, &clicks), start);
        let mut test = SoundTest::default();
        test.update(start, None, None, std::iter::empty());
        for i in 0..12u32 {
            let t = 1000.0 + 500.0 * i as f32;
            let stick = i < 6;
            test.part = if stick { Part::Stick } else { Part::Button };
            let report = at(t + if stick { 9.0 } else { 4.0 });
            let flick = stick.then_some(Flick { seq: u64::from(i) + 1, at: report, travel: Duration::from_millis(30), reports: 9 });
            let press = (!stick).then_some(Event { seq: u64::from(i), at: report });
            let near = impacts.iter().copied().filter(|x| x.at > at(t - 200.0) && x.at < at(t + 200.0));
            test.update(report, flick, press, near);
            test.update(report + Duration::from_millis(250), flick, press, std::iter::empty());
        }
        assert_eq!((test.stick.len(), test.button.len(), test.missed), (6, 6, 0));
        assert!((median(&test.stick).unwrap() - 3.0).abs() < 0.2, "{:?}", test.stick);
        assert!((median(&test.button).unwrap() + 2.0).abs() < 0.2, "{:?}", test.button);
        assert!((test.stick_minus_button().unwrap() - 5.0).abs() < 0.3);
        assert!((test.estimate(Some(4.0)).unwrap() - 9.0).abs() < 0.3);
        assert_eq!(test.estimate(None), None);
    }
}
