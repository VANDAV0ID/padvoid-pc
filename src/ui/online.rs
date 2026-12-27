//! Loads published information in the background and shows it.

use super::words::{tr};
use super::theme::*;
use crate::features::{self, Item, Profile, Status};
use crate::gamepadla::{self, LabReport};
use crate::model::DeviceInfo;
use crate::settings::Online;
use eframe::egui::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Default)]
enum Load<T> {
    #[default]
    Idle,
    Running,
    Ready(Arc<T>),
    Failed(String, Instant),
}

impl<T> Load<T> {
    /// A failed download is tried again after a while, in case the connection came back.
    fn wanted(&self) -> bool {
        match self {
            Load::Idle => true,
            Load::Failed(_, at) => at.elapsed() > Duration::from_secs(120),
            _ => false,
        }
    }

    fn done(r: Result<T, String>) -> Self {
        match r {
            Ok(v) => Load::Ready(Arc::new(v)),
            Err(e) => Load::Failed(e, Instant::now()),
        }
    }
}

#[derive(Default)]
struct Inner {
    models: Load<Vec<String>>,
    reports: HashMap<String, Load<LabReport>>,
    functions: Load<Vec<Profile>>,
}

/// What is known about the lab results of one controller.
pub enum Lab {
    Off,
    Loading,
    /// No page belongs to this controller.
    NoMatch,
    Failed(String),
    Ready(Arc<LabReport>),
}

impl Lab {
    pub fn report(&self) -> Option<&LabReport> {
        match self {
            Lab::Ready(r) => Some(r),
            _ => None,
        }
    }

    pub fn note(&self) -> String {
        match self {
            Lab::Off => "Gamepadla is switched off in the settings.".into(),
            Lab::Loading => "Loading results from Gamepadla".into(),
            Lab::NoMatch => "Gamepadla has no page that clearly matches this controller. You can pick a model on the Device tab.".into(),
            Lab::Failed(e) => format!("Gamepadla could not be read: {e}."),
            Lab::Ready(r) => format!("Tested by Gamepadla: {}", r.name),
        }
    }
}

/// The controller functions to test, and where the list comes from.
pub struct Functions {
    pub profiles: Arc<Vec<Profile>>,
    pub note: &'static str,
}

#[derive(Clone, Default)]
pub struct OnlineData(Arc<Mutex<Inner>>);

impl OnlineData {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn spawn(&self, ctx: &Context, work: impl FnOnce(&OnlineData) + Send + 'static) {
        let (me, ctx) = (self.clone(), ctx.clone());
        std::thread::spawn(move || {
            work(&me);
            ctx.request_repaint();
        });
    }

    pub fn models(&self) -> Option<Arc<Vec<String>>> {
        match &self.lock().models {
            Load::Ready(m) => Some(m.clone()),
            _ => None,
        }
    }

    pub fn lab(&self, ctx: &Context, i: &DeviceInfo, s: &Online) -> Lab {
        if !s.gamepadla {
            return Lab::Off;
        }
        let mut inner = self.lock();
        let chosen = s.models.get(&i.model_key()).cloned();
        let slug = match chosen {
            Some(slug) if slug.is_empty() => return Lab::NoMatch,
            Some(slug) => slug,
            None => {
                if inner.models.wanted() {
                    inner.models = Load::Running;
                    self.spawn(ctx, |me| {
                        let r = Load::done(gamepadla::models());
                        me.lock().models = r;
                    });
                }
                match &inner.models {
                    Load::Ready(m) => match gamepadla::guess_model(i, m) {
                        Some(slug) => slug,
                        None => return Lab::NoMatch,
                    },
                    Load::Failed(e, _) => return Lab::Failed(e.clone()),
                    _ => return Lab::Loading,
                }
            }
        };
        let entry = inner.reports.entry(slug.clone()).or_default();
        if entry.wanted() {
            *entry = Load::Running;
            self.spawn(ctx, move |me| {
                let r = Load::done(gamepadla::report(&slug));
                me.lock().reports.insert(slug, r);
            });
            return Lab::Loading;
        }
        match entry {
            Load::Ready(r) => Lab::Ready(r.clone()),
            Load::Failed(e, _) => Lab::Failed(e.clone()),
            _ => Lab::Loading,
        }
    }

    pub fn functions(&self, ctx: &Context, s: &Online) -> Functions {
        thread_local! {
            static BUILT_IN: Arc<Vec<Profile>> = Arc::new(features::built_in());
        }
        let built_in = |note| Functions { profiles: BUILT_IN.with(Arc::clone), note };
        if !s.gamepadcontroller {
            return built_in("Built-in list");
        }
        let mut inner = self.lock();
        if inner.functions.wanted() {
            inner.functions = Load::Running;
            self.spawn(ctx, |me| {
                let r = Load::done(features::fetch());
                me.lock().functions = r;
            });
        }
        match &inner.functions {
            Load::Ready(p) => Functions { profiles: p.clone(), note: "Read from gamepadcontroller.com" },
            Load::Failed(..) => built_in("Built-in copy of the gamepadcontroller.com list"),
            _ => built_in("Loading from gamepadcontroller.com"),
        }
    }
}

fn check_mark(p: &Painter, c: Pos2, done: bool, possible: bool) {
    let k = pal();
    if done {
        p.circle(c, 9.0, k.button, Stroke::new(1.0, k.accent));
        let points = vec![c + vec2(-4.0, 0.2), c + vec2(-1.2, 3.2), c + vec2(4.2, -3.2)];
        p.add(Shape::line(points, Stroke::new(1.9, k.on_button)));
    } else if possible {
        p.circle(c, 9.0, k.bg, Stroke::new(1.4, k.rim));
    } else {
        p.line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.8, k.muted));
    }
}

pub const FUNCTION_ROW: f32 = 42.0;

/// The test list of one controller, in as many columns as fit.
pub fn function_list(ui: &mut Ui, items: &[Item], columns: usize) {
    let k = pal();
    let tests: Vec<&Item> = items.iter().filter(|i| i.status != Status::Fact).collect();
    let gap = 14.0;
    let width = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
    ui.spacing_mut().item_spacing.y = 0.0;
    for line in tests.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in line {
                let (r, _) = ui.allocate_exact_size(vec2(width, FUNCTION_ROW), Sense::hover());
                let (text, done, possible) = match &i.status {
                    Status::Done(t) => (t.as_str(), true, true),
                    Status::Todo(t) => (t.as_str(), false, true),
                    Status::Unavailable(t) => (t.as_str(), false, false),
                    Status::Fact => ("", false, false),
                };
                check_mark(ui.painter(), pos2(r.left() + 10.0, r.center().y), done, possible);
                let name = super::elided(ui, &i.text, semibold(13.5), if possible { k.text } else { k.muted }, width - 34.0);
                let state = super::elided(ui, text, regular(12.5), if done { k.accent_hi } else { k.muted }, width - 34.0);
                ui.painter().galley(pos2(r.left() + 30.0, r.top() + 3.0), name, k.text);
                ui.painter().galley(pos2(r.left() + 30.0, r.top() + 21.0), state, k.text);
            }
        });
    }
}

/// Number of tests in a list, for working out the height of a card.
pub fn test_count(items: &[Item]) -> usize {
    items.iter().filter(|i| i.status != Status::Fact).count()
}

/// Facts about the controller in one line.
pub fn facts(items: &[Item]) -> String {
    let v: Vec<&str> = items.iter().filter(|i| i.status == Status::Fact).map(|i| i.text.as_str()).collect();
    v.join("  \u{2022}  ")
}

/// The picker for a Gamepadla page. Returns the new choice: `None` inside means automatic.
pub fn model_picker(ui: &mut Ui, data: &OnlineData, i: &DeviceInfo, s: &Online, search: &mut String) -> Option<Option<String>> {
    let models = data.models()?;
    let now = s.models.get(&i.model_key());
    let shown = match now {
        None => "Find automatically".to_owned(),
        Some(m) if m.is_empty() => "None".to_owned(),
        Some(m) => gamepadla::pretty(m),
    };
    let mut picked = None;
    // By default, a click anywhere closes the list, also one into the search field.
    let list = ComboBox::from_id_salt("gamepadla-model").close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let opened = ui.unique_id().with("model list opened");
    let shown = list.width(ui.available_width()).selected_text(tr(shown)).height(360.0).show_ui(ui, |ui| {
        let field = ui.add(TextEdit::singleline(search).hint_text(tr("Search models")).desired_width(f32::INFINITY));
        // Typing works at once, without a click into the field.
        if !ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(opened), true)) {
            field.request_focus();
        }
        let want: Vec<String> = search.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let found: Vec<&String> = models.iter().filter(|m| fits(m, &want)).collect();
        // Enter takes the first match.
        if field.lost_focus() && !want.is_empty() && ui.input(|i| i.key_pressed(Key::Enter)) {
            picked = found.first().map(|m| Some((*m).clone()));
        }
        ScrollArea::vertical().id_salt("models").max_height(300.0).show(ui, |ui| {
            if want.is_empty() {
                if ui.selectable_label(now.is_none(), tr("Find automatically")).clicked() {
                    picked = Some(None);
                }
                if ui.selectable_label(now.is_some_and(String::is_empty), tr("None")).clicked() {
                    picked = Some(Some(String::new()));
                }
            }
            for m in &found {
                if ui.selectable_label(now == Some(*m), tr(gamepadla::pretty(m))).clicked() {
                    picked = Some(Some((*m).clone()));
                }
            }
            if found.is_empty() {
                muted(ui, "No model on Gamepadla matches.");
            }
        });
        if picked.is_some() {
            ui.close();
        }
    });
    if shown.inner.is_none() || picked.is_some() {
        search.clear();
        ui.data_mut(|d| d.remove::<bool>(opened));
    }
    picked
}

/// Whether a model's address contains all words, no matter how the user separates them.
fn fits(model: &str, words: &[String]) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let all = plain(model);
    words.iter().all(|w| all.contains(&plain(w)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme;
    use crate::backend::demo::demo_devices;

    /// The list used to close as soon as the search field was clicked.
    #[test]
    fn the_search_field_can_be_clicked_and_used() {
        let ctx = Context::default();
        crate::ui::theme::install_fonts(&ctx);
        let models = ["8bitdo-sn30-pro", "flydigi-vader-5-pro", "gamesir-g7", "sony-dualsense"];
        let data = OnlineData::default();
        data.lock().models = Load::Ready(Arc::new(models.map(str::to_owned).into()));
        let (info, online) = (demo_devices().remove(0), Online::default());
        let (mut search, mut time, mut picked) = (String::new(), 0.0, None);
        let mut frame = |events: Vec<Event>, search: &mut String| {
            time += 0.05;
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(500.0, 600.0));
            let input = RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                theme::apply(ui.ctx(), &crate::settings::Looks::default());
                if let Some(p) = model_picker(ui, &data, &info, &online, search) {
                    picked = Some(p);
                }
            });
            out.textures_delta.clear();
            // Where each text is on the screen.
            let mut texts = Vec::new();
            for s in &out.shapes {
                if let Shape::Text(t) = &s.shape {
                    texts.push((t.galley.text().to_owned(), t.visual_bounding_rect().center()));
                }
            }
            (texts, picked.take())
        };
        let find = |t: &[(String, Pos2)], what: &str| t.iter().find(|x| x.0 == what).map(|x| x.1);
        let click = |pos: Pos2| {
            let b = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            [vec![Event::PointerMoved(pos)], vec![b(true)], vec![b(false)], vec![], vec![]]
        };
        frame(vec![], &mut search);
        let (t, _) = frame(vec![], &mut search);
        let button = find(&t, "Find automatically").unwrap();
        let mut t = Vec::new();
        for e in click(button) {
            t = frame(e, &mut search).0;
        }
        let field = find(&t, "Search models").expect("the list is open");
        for e in click(field) {
            t = frame(e, &mut search).0;
        }
        assert!(find(&t, "Search models").is_some(), "a click into the field keeps the list open");
        frame(vec![Event::Text("vader 5".into())], &mut search);
        let (t, _) = frame(vec![], &mut search);
        assert_eq!(search, "vader 5");
        assert!(find(&t, "GameSir G7").is_none(), "{t:?}");
        let hit = find(&t, &gamepadla::pretty("flydigi-vader-5-pro")).expect("the match is listed");
        let mut choice = None;
        for e in click(hit) {
            choice = frame(e, &mut search).1.or(choice);
        }
        assert_eq!(choice, Some(Some("flydigi-vader-5-pro".to_owned())));
        assert!(search.is_empty() && find(&frame(vec![], &mut search).0, "Search models").is_none(), "a choice closes the list");
    }

    #[test]
    fn searching_ignores_spaces_and_dashes() {
        let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert!(fits("8bitdo-sn30-pro", &words("sn30 pro")) && fits("8bitdo-sn30-pro", &words("sn30-pro")));
        assert!(fits("flydigi-vader-5-pro", &words("vader5")) && !fits("flydigi-vader-5-pro", &words("vader 4")));
    }
}
