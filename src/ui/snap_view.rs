//! The snapback viewer and the result of the ring test, below the sticks.

use super::words::{Label, RichText, tr};
use super::live_tab::Scene;
use super::theme::*;
use crate::ring::{CELLS, RingTest};
use crate::snapback::{Level, MELEE, Release, SMALL, level, sector};
use crate::stick::StickTracker;
use eframe::egui::*;

/// What the chart covers, in milliseconds and in tilt.
const SPAN: f32 = 110.0;
/// Room on the left of the moment when the stick was let go.
const LEAD: f32 = 4.0;
const TOP: f32 = 1.05;
const BOTTOM: f32 = -0.65;

fn verdict(o: f32) -> &'static str {
    match level(o) {
        Level::Clean => "Clean. No game notices this.",
        Level::Small => "Small. Only games with a very small deadzone notice it.",
        Level::Strong => "Strong. Games see a short tilt to the other side.",
    }
}

fn curve(p: &Painter, area: Rect, r: &Release, stroke: Stroke, dots: bool) {
    let at = |(ms, v): (f32, f32)| pos2(lerp(area.x_range(), ((ms + LEAD) / (SPAN + LEAD)).min(1.0)), remap_clamp(v, BOTTOM..=TOP, area.bottom()..=area.top()));
    let points: Vec<Pos2> = r.points.iter().filter(|p| p.0 <= SPAN).map(|p| at(*p)).collect();
    if dots && points.len() < 90 {
        for q in &points {
            p.circle_filled(*q, 2.4, stroke.color);
        }
    }
    p.add(Shape::line(points, stroke));
}

pub fn snapback(ui: &mut Ui, x: &Scene, sticks: &[(usize, &str, &StickTracker)]) {
    let k = pal();
    // The stick that was let go last.
    let newest = |t: &StickTracker| t.snapback.list.back().map(|r| r.seq);
    let id = Id::unique("snap stick");
    let counts: Vec<u64> = sticks.iter().map(|s| newest(s.2).unwrap_or(0)).collect();
    let (mut chosen, seen): (usize, Vec<u64>) = ui.data(|d| d.get_temp(id)).unwrap_or((0, counts.clone()));
    if let Some(i) = (0..counts.len()).find(|i| seen.get(*i).is_none_or(|s| counts[*i] > *s)) {
        chosen = i;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, s) in sticks.iter().enumerate() {
            if sticks.len() > 1 && choice(ui, chosen == i, s.1, 104.0) {
                chosen = i;
            }
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Push the stick to its edge and let it snap back.").size(13.0).color(k.muted));
    });
    chosen = chosen.min(sticks.len() - 1);
    ui.data_mut(|d| d.insert_temp(id, (chosen, counts)));
    let snaps = &sticks[chosen].2.snapback;
    ui.add_space(4.0);
    let room = ui.available_rect_before_wrap();
    let side = 292.0;
    let area = Rect::from_min_max(room.min + vec2(0.0, 2.0), pos2(room.right() - side - 18.0, room.bottom() - 20.0));
    let p = ui.painter();
    p.rect(area, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
    let y = |v: f32| remap_clamp(v, BOTTOM..=TOP, area.bottom()..=area.top());
    // Below the deadzone, nothing happens in a game.
    p.rect_filled(Rect::from_min_max(pos2(area.left() + 1.0, y(MELEE)), pos2(area.right() - 1.0, y(-MELEE))), 0, k.accent.gamma_multiply(0.10));
    p.hline(area.x_range(), y(0.0), Stroke::new(1.0, k.edge));
    p.add(Shape::dashed_line(&[pos2(area.left(), y(-MELEE)), pos2(area.right(), y(-MELEE))], Stroke::new(1.2, k.muted), 6.0, 5.0));
    p.text(pos2(area.right() - 8.0, y(-MELEE) + 3.0), Align2::RIGHT_TOP, tr("From here on, Melee turns around"), regular(11.5), k.muted);
    p.text(pos2(area.right() - 8.0, y(1.0) + 2.0), Align2::RIGHT_TOP, tr("held"), regular(11.5), k.muted);
    p.text(pos2(area.right() - 8.0, y(0.0) - 2.0), Align2::RIGHT_BOTTOM, tr("center"), regular(11.5), k.muted);
    for ms in [20, 40, 60, 80, 100] {
        let x = lerp(area.x_range(), (ms as f32 + LEAD) / (SPAN + LEAD));
        p.vline(x, area.y_range(), Stroke::new(1.0, k.grid));
        p.text(pos2(x, area.bottom() + 3.0), Align2::CENTER_TOP, tr(format!("{ms} ms")), regular(11.0), k.muted);
    }
    let last = snaps.list.back();
    if let Some(l) = last {
        for r in snaps.list.iter().rev().skip(1).filter(|r| sector(r.angle) == sector(l.angle)).take(6) {
            curve(p, area, r, Stroke::new(1.2, k.accent_dim), false);
        }
        curve(p, area, l, Stroke::new(2.4, k.accent_hi), true);
    } else {
        p.text(pos2(area.center().x, y(0.55)), Align2::CENTER_CENTER, tr("Waiting for a release"), semibold(16.0), k.muted);
    }

    // Each direction with its usual swing.
    let right = Rect::from_min_max(pos2(room.right() - side, room.top()), room.max);
    let c = pos2(right.left() + 60.0, right.top() + 62.0);
    let full = 52.0;
    p.circle(c, full, k.bg, Stroke::new(1.0, k.line));
    for s in 0..8 {
        let a = (s as f32 * 45.0).to_radians();
        let dir = vec2(a.cos(), -a.sin());
        p.line_segment([c, c + dir * full], Stroke::new(1.0, k.grid));
        if let Some(o) = snaps.usual(s) {
            let to = c + dir * full * (o / 0.6).clamp(0.05, 1.0);
            let color = if level(o) == Level::Strong { mix(k.error, k.text, 0.15) } else { k.accent };
            p.line_segment([c, to], Stroke::new(6.0, color));
            p.circle_filled(to, 3.0, color);
        }
    }
    p.circle_stroke(c, full * MELEE / 0.6, Stroke::new(1.2, k.muted));
    let mut head = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(c.x + full + 16.0, right.top()), right.max)).layout(Layout::top_down(Align::Min)));
    head.spacing_mut().item_spacing.y = 2.0;
    head.label(RichText::new(last.map_or("–".into(), |l| format!("{:.0}%", l.overshoot * 100.0))).font(semibold(30.0)).color(k.accent_hi));
    head.label(RichText::new("past the center").size(13.0).color(k.muted));
    head.label(RichText::new(last.map_or(String::new(), |l| crate::gate::direction(l.angle).to_owned())).size(13.0).color(k.muted));
    let mut list = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(right.left(), right.top() + 122.0), right.max)).layout(Layout::top_down(Align::Min)));
    let ui2 = &mut list;
    ui2.spacing_mut().item_spacing.y = 3.0;
    if let Some(l) = last {
        row(ui2, "Largest swing after", format!("{:.0} ms", l.overshoot_ms));
        row(ui2, "Still after", format!("{:.0} ms", l.settle_ms));
        row(ui2, "Crossed the center", format!("{} times", l.swings));
        ui2.add(Label::new(RichText::new(verdict(l.overshoot)).size(13.0)).wrap());
        let slow = x.v.rate.hz > 0.0 && x.v.rate.hz < 400.0;
        if slow {
            muted(ui2, &format!("At {:.0} Hz, the peak can lie between two reports.", x.v.rate.hz));
        } else if level(l.overshoot) == Level::Strong {
            muted(ui2, "A snapback capacitor or a digital filter tames it.");
        }
    } else {
        muted(ui2, &format!("The inner circle is what Melee ignores: {:.0}%. Swings below {:.0}% are normal.", MELEE * 100.0, SMALL * 100.0));
    }
    ui.advance_cursor_after_rect(room);
}

/// The way along the ring, rolled out into a line.
pub fn ring(ui: &mut Ui, name: &str, t: &RingTest, running: bool) {
    let k = pal();
    let report = t.report();
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).font(semibold(14.5)));
        ui.label(RichText::new(match (&report, running) {
            (Some(_), _) => format!("{:.1} rounds", t.laps()),
            (None, true) => format!("Roll along the ring, {:.0}% done", t.coverage() * 100.0),
            (None, false) => "Not finished".into(),
        }).size(13.0).color(k.muted));
    });
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::hover());
    let area = Rect::from_min_max(area.min, area.max - vec2(0.0, 16.0));
    let p = ui.painter();
    p.rect(area, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
    const MOST: f32 = 0.20;
    let y = |v: f32| remap_clamp(v, -MOST..=MOST, area.bottom()..=area.top());
    p.rect_filled(Rect::from_min_max(pos2(area.left() + 1.0, y(0.05)), pos2(area.right() - 1.0, y(-0.05))), 0, k.accent.gamma_multiply(0.10));
    p.hline(area.x_range(), y(0.0), Stroke::new(1.0, k.edge));
    for (i, text) in ["Right", "Up", "Left", "Down", "Right"].into_iter().enumerate() {
        let x = lerp(area.x_range(), i as f32 / 4.0);
        let align = [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::CENTER_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][i];
        p.text(pos2(x, area.bottom() + 2.0), align, tr(text), regular(11.0), k.muted);
        if (1..4).contains(&i) {
            p.vline(x, area.y_range(), Stroke::new(1.0, k.grid));
        }
    }
    p.text(area.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, tr("+20%"), regular(10.5), k.muted);
    p.text(area.left_bottom() + vec2(6.0, -4.0), Align2::LEFT_BOTTOM, tr("−20%"), regular(10.5), k.muted);
    let Some(r) = report else { return };
    let at = |i: usize| pos2(lerp(area.x_range(), (i as f32 + 0.5) / CELLS as f32), y(r.line[i % CELLS]));
    p.add(Shape::line((0..CELLS).map(at).collect(), Stroke::new(2.4, k.accent_hi)));
    ui.spacing_mut().item_spacing.y = 3.0;
    let share = |v: f32| format!("{:.1}%", v * 100.0);
    row(ui, "Average tilt", share(r.average));
    row(ui, "Uneven by", share(r.uneven));
    row(ui, "Middle of the ring, X and Y", format!("{:+.1}%, {:+.1}%", r.offset.x * 100.0, r.offset.y * 100.0));
    row(ui, "Left-right against up-down", format!("{:+.1}%", r.stretch * 100.0));
    row(ui, "Diagonals against straight", format!("{:+.1}%", r.square * 100.0));
    row(ui, "Deepest dip", format!("{:.1}% at {:.0}°", r.dip.1 * 100.0, r.dip.0));
    row(ui, "Turning left against right", r.direction.map_or("Roll both ways".into(), share));
    row(ui, "Rounds differ by", r.repeat.map_or("Roll 3 rounds".into(), share));
    ui.add_space(4.0);
    let remarks = r.remarks();
    if remarks.is_empty() {
        ui.label(RichText::new("Even in all directions").font(semibold(13.5)).color(k.accent_hi));
    }
    for m in remarks.iter().take(4) {
        remark(ui, &m.title, m.text);
    }
}
