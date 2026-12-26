//! Outlines of the drawn controllers, measured on product photos, and the code that turns them into
//! smooth filled shapes.
//!
//! One unit is half the controller's width. Points are in thousandths of that, x to the right and
//! y down. Most outlines hold only the right half, from the middle of the upper edge to the middle
//! of the lower one. The left half mirrors it.

use eframe::egui::{Pos2, Rect, pos2, vec2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type P = (i16, i16);

/// Xbox Series X|S. The Xbox One controller has nearly the same outline.
pub const XBOX: &[P] = &[
    (0, -691), (314, -686), (352, -701), (425, -697), (486, -683), (538, -663), (575, -641), (618, -603), (681, -525), (733, -436),
    (817, -269), (865, -158), (920, -9), (960, 124), (989, 248), (1001, 358), (996, 445), (984, 499), (970, 537), (937, 593), (893, 636),
    (850, 658), (810, 665), (760, 640), (700, 575), (640, 480), (580, 375), (530, 285), (500, 235), (460, 205), (400, 192), (0, 188),
];

pub const XBOX_360: &[P] = &[
    (0, -520), (68, -520), (292, -572), (421, -616), (500, -622), (576, -611), (681, -556), (772, -419), (856, -241), (920, -41),
    (973, 192), (1000, 394), (999, 527), (963, 623), (916, 676), (846, 691), (762, 656), (654, 571), (543, 445), (434, 339), (349, 294),
    (225, 271), (0, 255),
];

pub const ELITE: &[P] = &[
    (0, -638), (300, -631), (375, -675), (425, -681), (562, -650), (675, -575), (712, -525), (775, -465), (822, -380), (880, -215),
    (938, -25), (981, 187), (1000, 375), (994, 500), (962, 600), (900, 675), (825, 719), (750, 725), (675, 660), (587, 525), (525, 470),
    (450, 440), (0, 437),
];

pub const DUALSENSE: &[P] = &[
    (0, -704), (215, -698), (371, -686), (385, -680), (400, -663), (409, -659), (420, -663), (442, -681), (467, -689), (536, -693),
    (569, -691), (644, -679), (688, -666), (731, -640), (764, -610), (808, -544), (857, -443), (886, -366), (921, -255), (958, -94),
    (977, 15), (995, 169), (1001, 269), (998, 384), (989, 477), (977, 538), (958, 584), (929, 614), (900, 634), (857, 654), (795, 680),
    (745, 692), (703, 662), (671, 610), (616, 467), (539, 241), (523, 200), (499, 165), (457, 144), (418, 139), (260, 151), (0, 153),
];

pub const DUALSHOCK_4: &[P] = &[
    (0, -653), (286, -654), (332, -646), (382, -650), (446, -648), (474, -656), (495, -680), (515, -691), (547, -701), (584, -705),
    (643, -701), (680, -692), (712, -674), (744, -643), (814, -542), (841, -492), (859, -446), (924, -213), (965, -39), (990, 98),
    (1002, 217), (1002, 391), (988, 460), (963, 515), (931, 556), (881, 588), (822, 604), (780, 604), (739, 593), (697, 570), (670, 548),
    (632, 501), (602, 446), (550, 327), (484, 135), (475, 117), (465, 106), (446, 92), (432, 89), (359, 116), (295, 119), (240, 105),
    (199, 83), (165, 45), (0, 45),
];

/// DualShock 2 and 3.
pub const DUALSHOCK_3: &[P] = &[
    (0, -458), (354, -458), (376, -466), (393, -480), (409, -539), (429, -581), (441, -597), (472, -617), (500, -625), (533, -629),
    (601, -629), (674, -615), (709, -595), (727, -569), (749, -506), (761, -493), (824, -446), (876, -385), (898, -344), (916, -296),
    (947, -71), (1001, 428), (995, 466), (979, 513), (955, 551), (923, 582), (877, 610), (831, 625), (787, 629), (742, 620), (701, 605),
    (673, 589), (620, 541), (579, 482), (499, 329), (464, 275), (451, 274), (410, 304), (348, 329), (313, 337), (275, 337), (243, 333),
    (210, 322), (178, 306), (137, 274), (105, 231), (86, 172), (74, 161), (0, 158),
];

pub const SWITCH_PRO: &[P] = &[
    (0, -690), (300, -690), (330, -695), (400, -715), (460, -712), (580, -690), (680, -640), (760, -570), (820, -520), (860, -460),
    (900, -350), (925, -250), (945, -180), (970, -50), (985, 100), (995, 280), (995, 420), (985, 520), (960, 610), (920, 665), (860, 700),
    (800, 710), (740, 700), (690, 660), (650, 600), (610, 500), (575, 400), (550, 340), (515, 300), (450, 285), (0, 285),
];

pub const STEAM_DECK: &[P] = &[
    (0, -393), (700, -393), (840, -388), (920, -360), (970, -300), (992, -210), (1000, -80), (1000, 110), (992, 230), (965, 320),
    (910, 376), (830, 393), (0, 393),
];

pub const STEAM: &[P] = &[
    (0, -617), (225, -608), (380, -586), (444, -571), (501, -552), (552, -529), (591, -501), (644, -436), (740, -280), (850, -87),
    (908, 28), (941, 104), (978, 212), (997, 297), (1000, 352), (998, 406), (986, 457), (967, 502), (948, 535), (893, 597), (860, 613),
    (833, 614), (786, 602), (742, 582), (698, 555), (650, 516), (547, 411), (413, 249), (386, 222), (361, 204), (328, 194), (280, 190),
    (0, 195),
];

/// The Steam Controller from 2026.
pub const STEAM_2: &[P] = &[
    (0, -660), (450, -640), (620, -600), (720, -530), (790, -400), (880, -150), (950, 50), (990, 250), (1000, 400), (970, 550), (900, 640),
    (800, 660), (700, 620), (650, 520), (600, 350), (550, 270), (480, 220), (400, 203), (0, 200),
];

pub const F310: &[P] = &[
    (0, -495), (219, -495), (276, -547), (310, -592), (390, -621), (503, -636), (600, -636), (697, -619), (788, -575),
    (879, -467), (936, -319), (965, -114), (991, 57), (1000, 228), (982, 399), (925, 524), (856, 592), (765, 609), (674, 569), (595, 478),
    (526, 385), (469, 400), (333, 427), (196, 387), (105, 308), (60, 281), (0, 279),
];

pub const ULTIMATE_2C: &[P] = &[
    (0, -489), (334, -495), (407, -514), (530, -502), (652, -471), (738, -410), (811, -355), (872, -245), (921, -98), (958, 122), (994, 367),
    (1001, 550), (982, 673), (933, 771), (848, 844), (756, 865), (700, 787), (628, 636), (554, 526), (481, 471), (407, 450), (0, 453),
];

pub const VADER_5: &[P] = &[
    (0, -665), (270, -665), (320, -688), (380, -695), (460, -681), (550, -655), (620, -620), (665, -578), (715, -495), (765, -395),
    (815, -285), (865, -170), (920, -10), (965, 170), (992, 330), (1001, 430), (995, 520), (965, 600), (915, 657), (865, 687), (815, 694),
    (770, 665), (720, 590), (640, 460), (560, 350), (495, 285), (440, 256), (380, 248), (0, 248),
];

pub const SN30_PRO: &[P] = &[
    (0, -410), (340, -410), (365, -430), (580, -435), (700, -410), (790, -370), (815, -335), (880, -270), (950, -170), (985, -50), (990, 30),
    (960, 170), (900, 270), (820, 350), (720, 410), (580, 430), (450, 415), (380, 385), (340, 395), (280, 400), (200, 385), (140, 340), (0, 335),
];

pub const GAMECUBE: &[P] = &[
    (0, -752), (140, -749), (239, -736), (404, -703), (495, -675), (619, -683), (650, -679), (687, -667), (717, -649), (785, -583),
    (810, -552), (817, -531), (856, -498), (903, -440), (933, -383), (953, -319), (964, -250), (981, -49), (999, 262), (1000, 352),
    (985, 552), (973, 607), (954, 656), (917, 713), (886, 739), (847, 749), (820, 747), (799, 741), (773, 725), (747, 698), (721, 652),
    (707, 617), (676, 491), (634, 241), (614, 194), (606, 195), (592, 216), (559, 301), (531, 351), (503, 382), (455, 419), (404, 442),
    (337, 455), (268, 449), (207, 428), (172, 406), (140, 379), (103, 331), (75, 269), (67, 230), (65, 189), (72, 137), (90, 86),
    (125, 33), (190, -32), (209, -60), (219, -82), (122, -101), (0, -107),
];

pub const N64: &[P] = &[
    (0, -926), (64, -926), (176, -913), (295, -884), (351, -866), (372, -854), (407, -786), (672, -744), (749, -715), (807, -680),
    (812, -672), (816, -643), (861, -599), (899, -545), (921, -502), (938, -453), (949, -392), (956, -281), (990, -93), (1001, 54),
    (999, 147), (992, 247), (971, 379), (947, 483), (929, 533), (907, 565), (876, 590), (836, 603), (799, 599), (774, 589), (754, 574),
    (736, 547), (664, 344), (632, 229), (598, 82), (587, 64), (569, 50), (547, 44), (416, 55), (365, 70), (331, 95), (300, 133),
    (291, 160), (202, 645), (175, 757), (145, 855), (109, 933), (79, 980), (43, 1004), (0, 1014),
];

pub const SNES: &[P] = &[
    (0, -360), (342, -359), (349, -366), (354, -375), (369, -379), (587, -379), (671, -367), (721, -353), (768, -332), (779, -323),
    (783, -305), (843, -265), (884, -226), (916, -187), (949, -137), (972, -85), (991, -21), (999, 29), (1001, 84), (992, 151), (975, 212),
    (949, 268), (910, 329), (856, 386), (817, 416), (756, 451), (698, 474), (605, 492), (519, 490), (470, 482), (412, 464), (364, 441),
    (314, 411), (279, 399), (256, 396), (0, 396),
];

/// The six-button controller of the Mega Drive.
pub const MEGA_DRIVE: &[P] = &[
    (0, -455), (180, -478), (360, -495), (540, -485), (700, -440), (840, -345), (940, -205), (990, -40), (1000, 130), (975, 300), (910, 440),
    (810, 535), (690, 570), (570, 545), (460, 470), (360, 385), (250, 330), (120, 305), (0, 300),
];

/// The left Joy-Con with its rail. The right one is its mirror image.
pub const JOY_CON: &[P] = &[
    (-345, -967), (-368, -982), (-454, -983), (-492, -1001), (-584, -1002), (-705, -982), (-817, -930), (-913, -844), (-965, -757),
    (-994, -587), (-1008, 586), (-1001, 661), (-971, 754), (-928, 828), (-873, 891), (-809, 939), (-732, 975), (-638, 997), (-567, 1000),
    (-356, 998), (-345, 990),
];

/// Both halves of the flight stick's base.
pub const FLIGHT_BASE: &[P] =
    &[(0, 90), (520, 100), (700, 150), (930, 420), (985, 560), (960, 700), (800, 860), (600, 930), (0, 940)];

pub const FLIGHT_HANDLE: &[P] = &[
    (-60, -985), (90, -985), (190, -950), (250, -870), (255, -770), (215, -690), (175, -600), (160, -480), (170, -330), (185, -180), (215, -40),
    (300, 40), (320, 130), (230, 190), (0, 205), (-230, 190), (-330, 130), (-300, 40), (-215, -60), (-180, -200), (-180, -350), (-205, -500),
    (-255, -620), (-290, -740), (-275, -860), (-190, -950),
];

const SMALLEST: f32 = 1e-6;

/// A filled shape. It keeps its size-independent form, so it is worked out only once.
pub struct Sheet {
    /// Flat strips that cover the inside. Corners are upper left, upper right, lower right, lower left.
    pub strips: Vec<[Pos2; 4]>,
    /// The visible edges.
    pub lines: Vec<Vec<Pos2>>,
    pub closed: bool,
    pub bounds: Rect,
    /// Height of the upper edge for every `STEP` from the left.
    top: Vec<f32>,
}

const STEP: f32 = 0.005;

impl Sheet {
    fn of(edge: Vec<Pos2>) -> Self {
        let bounds = Rect::from_points(&edge);
        let n = (bounds.width() / STEP).ceil() as usize + 1;
        let top = (0..n)
            .map(|i| {
                let x = (bounds.left() + i as f32 * STEP).min(bounds.right() - 1e-4).max(bounds.left() + 1e-4);
                crossings(&edge, x).fold(bounds.bottom(), f32::min)
            })
            .collect();
        Self { strips: fill(&edge, None), closed: true, bounds, top, lines: vec![edge] }
    }

    /// The part of `edge` that lies inside `body`.
    fn cut(body: &Sheet, edge: Vec<Pos2>) -> Self {
        let strips = fill(&edge, Some(&body.lines[0]));
        let mut lines: Vec<Vec<Pos2>> = vec![Vec::new()];
        let mut first_inside = false;
        for i in 0..edge.len() {
            let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
            if inside(&body.lines[0], a.lerp(b, 0.5)) {
                first_inside |= i == 0;
                let last = lines.len() - 1;
                if lines[last].is_empty() {
                    lines[last].push(a);
                }
                lines[last].push(b);
            } else if lines.last().is_some_and(|l| !l.is_empty()) {
                lines.push(Vec::new());
            }
        }
        // A run across the start of the outline is one line.
        if first_inside && lines.len() > 1 && lines.last().is_some_and(|l| !l.is_empty()) {
            let mut run = lines.pop().unwrap_or_default();
            run.extend(lines[0].iter().skip(1));
            lines[0] = run;
        }
        lines.retain(|l| l.len() > 1);
        let bounds = strips.iter().flatten().fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_max(*p, *p)));
        Self { strips, lines, closed: false, bounds, top: Vec::new() }
    }

    /// The upper edge at `x`.
    pub fn top_at(&self, x: f32) -> f32 {
        let at = ((x - self.bounds.left()) / STEP).clamp(0.0, (self.top.len() - 1) as f32);
        let i = (at as usize).min(self.top.len().saturating_sub(2));
        self.top[i] + (self.top[i + 1] - self.top[i]) * (at - i as f32)
    }

    #[cfg(test)]
    pub fn contains(&self, p: Pos2) -> bool {
        inside(&self.lines[0], p)
    }
}

fn point(p: P) -> Pos2 {
    pos2(f32::from(p.0), f32::from(p.1)) / 1000.0
}

/// All points of a shape. A half is completed with its mirror image.
fn all_points(points: &[P], half: bool, side: f32) -> Vec<Pos2> {
    let mut v: Vec<Pos2> = points.iter().map(|p| point(*p)).map(|p| pos2(p.x * side, p.y)).collect();
    if half {
        let on_middle = |p: &Pos2| p.x.abs() < 1e-4;
        let mirrored: Vec<Pos2> = v.iter().rev().filter(|p| !on_middle(p)).map(|p| pos2(-p.x, p.y)).collect();
        v.extend(mirrored);
    }
    v
}

/// A smooth curve through the points. Where the direction changes a lot, the corner stays sharp.
pub fn smooth(points: &[Pos2], closed: bool) -> Vec<Pos2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points[i.rem_euclid(n as isize) as usize];
    let corner = |i: isize| {
        if !closed && (i <= 0 || i >= n as isize - 1) {
            return true;
        }
        let (a, b) = ((at(i) - at(i - 1)).normalized(), (at(i + 1) - at(i)).normalized());
        a.dot(b) < 0.55
    };
    let mut out = Vec::new();
    let segments = if closed { n } else { n - 1 } as isize;
    for i in 0..segments {
        let (p1, p2) = (at(i), at(i + 1));
        let p0 = if corner(i) { p1 - (p2 - p1) } else { at(i - 1) };
        let p3 = if corner(i + 1) { p2 + (p2 - p1) } else { at(i + 2) };
        let steps = ((p2 - p1).length() / 0.010).ceil().clamp(1.0, 24.0) as usize;
        // Knots at the square root of the distance avoid loops and overshooting.
        let knot = |t: f32, a: Pos2, b: Pos2| t + (b - a).length().max(1e-5).sqrt();
        let t0 = 0.0;
        let t1 = knot(t0, p0, p1);
        let t2 = knot(t1, p1, p2);
        let t3 = knot(t2, p2, p3);
        for k in 0..steps {
            let t = t1 + (t2 - t1) * k as f32 / steps as f32;
            let mid = |a: Pos2, b: Pos2, ta: f32, tb: f32| a + (b - a) * ((t - ta) / (tb - ta));
            let (a1, a2, a3) = (mid(p0, p1, t0, t1), mid(p1, p2, t1, t2), mid(p2, p3, t2, t3));
            let (b1, b2) = (mid(a1, a2, t0, t2), mid(a2, a3, t1, t3));
            out.push(mid(b1, b2, t1, t2));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

/// Heights at which the outline crosses the vertical line at `x`.
fn crossings(edge: &[Pos2], x: f32) -> impl Iterator<Item = f32> + '_ {
    (0..edge.len()).filter_map(move |i| {
        let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
        ((a.x <= x) != (b.x <= x)).then(|| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
    })
}

fn inside(edge: &[Pos2], p: Pos2) -> bool {
    crossings(edge, p.x).filter(|y| *y < p.y).count() % 2 == 1
}

/// Left and right end of one filled piece at the top and at the bottom of a strip.
type Span = [[f32; 2]; 2];

fn spans(edge: &[Pos2], y0: f32, y1: f32) -> Vec<Span> {
    let middle = (y0 + y1) / 2.0;
    let mut cuts: Vec<[f32; 2]> = (0..edge.len())
        .filter_map(|i| {
            let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
            ((a.y <= middle) != (b.y <= middle)).then(|| {
                let x = |y: f32| a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
                [x(y0), x(y1)]
            })
        })
        .collect();
    cuts.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    cuts.as_chunks::<2>().0.to_vec()
}

/// Covers the inside of an outline with flat strips, optionally only where `within` is filled too.
fn fill(edge: &[Pos2], within: Option<&[Pos2]>) -> Vec<[Pos2; 4]> {
    let mut heights: Vec<f32> = edge.iter().chain(within.into_iter().flatten()).map(|p| p.y).collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let mut strips = Vec::new();
    for w in heights.windows(2) {
        // Where two outlines cross inside a strip, a low strip keeps the error invisible.
        let parts = if within.is_some() { ((w[1] - w[0]) / 0.002).ceil().max(1.0) as usize } else { 1 };
        for i in 0..parts {
            let y = |k: usize| w[0] + (w[1] - w[0]) * k as f32 / parts as f32;
            let (y0, y1) = (y(i), y(i + 1));
            if y1 - y0 < SMALLEST {
                continue;
            }
            let own = spans(edge, y0, y1);
            let limits = within.map(|e| spans(e, y0, y1));
            for [l, r] in own {
                let mut add = |l: [f32; 2], r: [f32; 2]| {
                    if l[0] + l[1] < r[0] + r[1] {
                        strips.push([pos2(l[0], y0), pos2(r[0], y0), pos2(r[1], y1), pos2(l[1], y1)]);
                    }
                };
                match &limits {
                    None => add(l, r),
                    Some(limits) => {
                        for [a, b] in limits {
                            let left = if a[0] + a[1] > l[0] + l[1] { *a } else { l };
                            let right = if b[0] + b[1] < r[0] + r[1] { *b } else { r };
                            add(left, right);
                        }
                    }
                }
            }
        }
    }
    strips
}

type CacheKey = (usize, usize, usize, bool, i8);

thread_local! {
    static CACHE: RefCell<HashMap<CacheKey, Rc<Sheet>>> = RefCell::default();
}

fn cached(key: CacheKey, make: impl FnOnce() -> Sheet) -> Rc<Sheet> {
    if let Some(s) = CACHE.with_borrow(|c| c.get(&key).cloned()) {
        return s;
    }
    let s = Rc::new(make());
    CACHE.with_borrow_mut(|c| c.insert(key, Rc::clone(&s)));
    s
}

/// The filled shape inside an outline. `half` completes it with its mirror image.
pub fn sheet(points: &'static [P], half: bool, side: f32) -> Rc<Sheet> {
    let key = (points.as_ptr() as usize, points.len(), 0, half, side as i8);
    cached(key, || Sheet::of(smooth(&all_points(points, half, side), true)))
}

/// The part of a region that lies on the body. A region may reach far beyond it.
pub fn zone(body: &Rc<Sheet>, region: &'static [P], half: bool, side: f32) -> Rc<Sheet> {
    // Bodies live as long as the cache, so their address identifies them.
    let key = (region.as_ptr() as usize, region.len(), Rc::as_ptr(body) as usize, half, side as i8);
    cached(key, || Sheet::cut(body, smooth(&all_points(region, half, side), true)))
}

/// A line on the body, such as the gap between two parts of the shell.
pub fn seam(points: &[P], side: f32) -> Vec<Pos2> {
    let v: Vec<Pos2> = points.iter().map(|p| point(*p)).map(|p| pos2(p.x * side, p.y)).collect();
    smooth(&v, false)
}

/// A rectangle with round corners as an outline, for shapes that are drawn with [`Sheet`].
pub fn plate(center: Pos2, half: eframe::egui::Vec2, r: f32) -> Vec<Pos2> {
    let mut v = Vec::with_capacity(36);
    for (sx, sy, from) in [(1.0, -1.0, -90.0f32), (1.0, 1.0, 0.0), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0)] {
        let c = center + vec2(sx * (half.x - r), sy * (half.y - r));
        v.extend((0..=8).map(|i| {
            let a = (from + i as f32 * 11.25).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALVES: [(&str, &[P]); 21] = [
        ("Xbox", XBOX), ("Xbox 360", XBOX_360), ("Elite", ELITE), ("DualSense", DUALSENSE), ("DualShock 4", DUALSHOCK_4),
        ("DualShock 3", DUALSHOCK_3), ("Switch Pro", SWITCH_PRO), ("Steam Deck", STEAM_DECK), ("Steam", STEAM), ("Steam 2", STEAM_2),
        ("F310", F310), ("Ultimate 2C", ULTIMATE_2C), ("Vader 5", VADER_5), ("SN30 Pro", SN30_PRO), ("GameCube", GAMECUBE), ("N64", N64),
        ("SNES", SNES), ("Mega Drive", MEGA_DRIVE), ("Flight base", FLIGHT_BASE), ("Joy-Con", JOY_CON), ("Handle", FLIGHT_HANDLE),
    ];

    fn area(strips: &[[Pos2; 4]]) -> f32 {
        strips.iter().map(|s| ((s[1].x - s[0].x) + (s[2].x - s[3].x)) / 2.0 * (s[3].y - s[0].y)).sum()
    }

    /// Area by the shoelace formula.
    fn exact(edge: &[Pos2]) -> f32 {
        (0..edge.len()).map(|i| (edge[i], edge[(i + 1) % edge.len()])).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>().abs() / 2.0
    }

    fn whole(name: &str) -> bool {
        matches!(name, "Joy-Con" | "Handle")
    }

    #[test]
    fn outlines_are_filled_completely_and_only_once() {
        for (name, points) in HALVES {
            let s = sheet(points, !whole(name), 1.0);
            let (filled, want) = (area(&s.strips), exact(&s.lines[0]));
            assert!((filled - want).abs() < 0.002 * want, "{name}: {filled} instead of {want}");
        }
    }

    #[test]
    fn outlines_are_as_wide_as_one_unit_and_do_not_cross_themselves() {
        for (name, points) in HALVES {
            let s = sheet(points, !whole(name), 1.0);
            if !whole(name) {
                assert!((s.bounds.right() - 1.0).abs() < 0.02, "{name}: {:?}", s.bounds);
                assert!((s.bounds.left() + s.bounds.right()).abs() < 1e-3, "{name}");
            }
            let e = &s.lines[0];
            let turns = |a: Pos2, b: Pos2, c: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
            for i in (0..e.len()).step_by(3) {
                for j in (i + 2..e.len()).step_by(1) {
                    let (a, b, c, d) = (e[i], e[i + 1 - if i + 1 == e.len() { e.len() } else { 0 }], e[j], e[(j + 1) % e.len()]);
                    if (j + 1) % e.len() == i {
                        continue;
                    }
                    let crosses = turns(a, b, c) * turns(a, b, d) < -1e-12 && turns(c, d, a) * turns(c, d, b) < -1e-12;
                    assert!(!crosses, "{name} crosses itself near {a:?}");
                }
            }
        }
    }

    #[test]
    fn the_upper_edge_is_found() {
        let s = sheet(GAMECUBE, true, 1.0);
        assert!((s.top_at(0.0) + 0.752).abs() < 0.004);
        assert!((s.top_at(-0.619) + 0.683).abs() < 0.006);
        assert!(s.contains(pos2(0.0, -0.3)) && !s.contains(pos2(0.0, 0.3)), "there is a gap between the two halves");
    }

    #[test]
    fn a_region_stays_on_the_body() {
        const REGION: &[P] = &[(0, -400), (600, -400), (600, 900), (0, 900)];
        let body = sheet(N64, true, 1.0);
        let z = zone(&body, REGION, true, 1.0);
        assert!(area(&z.strips) < area(&body.strips) * 0.8);
        for p in z.strips.iter().map(|s| s[0].lerp(s[2], 0.5)) {
            // Where both edges meet, a strip has no width, and its middle lies on the edge itself.
            let near = [vec2(0.0, 0.0), vec2(0.005, 0.0), vec2(-0.005, 0.0), vec2(0.0, 0.005), vec2(0.0, -0.005)];
            assert!(near.iter().any(|d| body.contains(p + *d)) && p.y > -0.41 && p.x.abs() < 0.61, "{p:?}");
        }
        assert!(z.lines.iter().flatten().all(|p| body.contains(*p + vec2(0.0, 0.0)) || p.y > 0.0 || p.x.abs() > 0.55));
    }
}
