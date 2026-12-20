//! Solaris 9 Common Desktop Environment. All measurements are logical pixels.
use crate::{
    fb::{Framebuffer, Icon, Rect},
    layout::BarLayout,
    text::Fonts,
    theme::{BarMetrics, BarStyle, Colors, Theme, WIN2000, rgb},
};
use std::sync::LazyLock;

pub mod menu;
const FACE: u32 = rgb(0xaeb2c3);
const LIGHT: u32 = rgb(0xdcdee5);
const DARK: u32 = rgb(0x5d6069);
const ACTIVE: u32 = rgb(0xb24d7a);
const TOP: u32 = rgb(0xdcadc2);
const BOTTOM: u32 = rgb(0x57253b);
const INDIGO: u32 = rgb(0x63639c);
const WHITE: u32 = rgb(0xffffff);
const BLACK: u32 = rgb(0);
const WIDTH: i32 = 953;
pub const HEIGHT: i32 = 86;
pub const THEME: Theme = Theme {
    slug: "cde",
    bar_style: BarStyle::Cde,
    bar: BarMetrics { height: HEIGHT, ..WIN2000.bar },
    colors: Colors {
        window: rgb(0xfff7e7),
        face: FACE,
        light: LIGHT,
        highlight: LIGHT,
        shadow: DARK,
        dark_shadow: DARK,
        desktop: rgb(0x574c8f),
        menu: FACE,
        menu_highlight: INDIGO,
        captions: Some([[ACTIVE, ACTIVE, WHITE], [INDIGO, INDIGO, WHITE]]),
        ..WIN2000.colors
    },
    ..WIN2000
};
static FONT: LazyLock<crate::text::Font> = LazyLock::new(|| crate::text::Font::parse(bevel_art::CDE_FONT).unwrap());
static ART: LazyLock<Vec<Icon>> = LazyLock::new(|| crate::fb::indexed(bevel_art::CDE));
fn icon(f: &mut Framebuffer, i: usize, x: i32, y: i32) {
    f.draw_icon(&ART[i], x, y);
}
pub fn ground(w: i32, h: i32, top: i32) -> Framebuffer {
    let mut f = Framebuffer::new(w, h, THEME.colors.desktop);
    let paper = &ART[0];
    for y in 0..h {
        let row = (top + y).rem_euclid(paper.height) * paper.width;
        for chunk in f.pixels[(w * y) as usize..(w * (y + 1)) as usize].chunks_mut(paper.width as usize) {
            chunk.copy_from_slice(&paper.pixels[row as usize..row as usize + chunk.len()]);
        }
    }
    f
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Launcher(usize),
    Drawer(usize),
    Space(usize),
    Lock,
    Exit,
    Activity,
    Windows,
    Minimize,
}
pub const NAMES: [&str; 10] = [
    "Clock",
    "Calendar",
    "File Manager",
    "Text Editor",
    "Mailer",
    "Printer",
    "Style Manager",
    "Performance Meter",
    "Help Viewer",
    "Trash",
];
pub const SPACES: [&str; 4] = ["One", "Two", "Three", "Four"];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub order: [usize; 10],
    pub space: usize,
    pub pressed: Option<Control>,
    pub hour: u16,
    pub minute: u16,
    pub month: u16,
    pub day: u16,
    pub meters: [i32; 2],
    pub top: i32,
    pub collapsed: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            order: std::array::from_fn(|i| i),
            space: 0,
            pressed: None,
            hour: 0,
            minute: 0,
            day: 1,
            month: 1,
            meters: [0; 2],
            top: 0,
            collapsed: false,
        }
    }
}
impl State {
    pub fn restore(&mut self, s: &str) {
        let Some(order) = s.split_whitespace().map(str::parse::<usize>).collect::<Result<Vec<_>, _>>().ok() else {
            return;
        };
        if order.len() == 10 && (0..10).all(|v| order.contains(&v)) {
            self.order.copy_from_slice(&order);
        }
    }
    pub fn save(&self) -> String {
        self.order.map(|n| n.to_string()).join(" ")
    }
}

const ARROWS: [i32; 10] = [55, 115, 173, 231, 289, 664, 724, 782, 842, 900];
const EDGES: [i32; 10] = [25, 85, 143, 201, 259, 639, 696, 752, 812, 870];
const MID: [i32; 10] = [55, 113, 171, 229, 287, 667, 723, 781, 841, 899];
fn workspace(i: usize) -> Rect {
    Rect::new(352 + 129 * (i as i32 % 2), 12 + 34 * (i as i32 / 2), 122, 27)
}
fn offset(width: i32) -> i32 {
    ((width - WIDTH + 9) / 10 * 5).clamp(0, (width - WIDTH).max(0))
}
fn targets() -> impl Iterator<Item = (Control, Rect)> {
    use Control::*;
    (0..10)
        .flat_map(|i| {
            let x = EDGES[i];
            let right = match i {
                4 => 314,
                9 => 927,
                _ => EDGES[i + 1],
            };
            [(Drawer(i), Rect::new(x, 5, right - x, 15)), (Launcher(i), Rect::new(x, 20, right - x, 60))]
        })
        .chain((0..4).map(|i| (Space(i), workspace(i))))
        .chain([
            (Lock, Rect::new(315, 6, 36, 34)),
            (Activity, Rect::new(604, 6, 35, 34)),
            (Exit, Rect::new(604, 45, 35, 34)),
            (Windows, Rect::new(4, 4, 21, 16)),
            (Minimize, Rect::new(927, 4, 22, 16)),
        ])
}
pub fn hit(width: i32, state: &State, x: i32, y: i32) -> Option<Control> {
    if width <= 0 || x < 0 || x >= width {
        return None;
    }
    let local = (x - offset(width)) * WIDTH / width.min(WIDTH);
    if state.collapsed {
        return Rect::new(width / 2 - 40, HEIGHT - 23, 80, 23).contains(x, y).then_some(Control::Minimize);
    }
    targets().find(|(_, r)| r.contains(local, y)).map(|(c, _)| c)
}
pub fn layout(width: i32) -> BarLayout {
    let empty = Rect::new(0, 0, 0, 0);
    BarLayout {
        start: Rect::new(offset(width), 0, 25, 20),
        tasks: vec![],
        first_task: 0,
        scroll: None,
        well: empty,
        tray: vec![],
        clock: empty,
        number: None,
        quick: None,
        task_band: None,
        pinned: vec![],
        show_desktop: None,
        tray_arrow: None,
        task_pages: vec![],
        language: None,
        aero: false,
    }
}
// Motif assigns both diagonal corners to the top shadow.
fn bevel(f: &mut Framebuffer, r: Rect, tl: u32, br: u32) {
    f.frame(r, tl, br);
    f.set(r.right() - 1, r.y, tl);
    f.set(r.x, r.bottom() - 1, tl);
}
fn edge(f: &mut Framebuffer, r: Rect, down: bool) {
    let (l, d) = if down { (DARK, LIGHT) } else { (LIGHT, DARK) };
    bevel(f, r, l, d);
}
fn frame(f: &mut Framebuffer, r: Rect, active: bool) {
    let (face, tl, br) = if active { (ACTIVE, TOP, BOTTOM) } else { (INDIGO, rgb(0xb7b7d1), rgb(0x2f2f4a)) };
    f.fill(r, face);
    for k in 0..2 {
        bevel(f, r.inset(k, k, k, k), tl, br);
    }
}
fn clock(f: &mut Framebuffer, x: i32, s: &State) {
    icon(f, 1, x, 26);
    // Rotate the two masks separately about the spindle. Inverse mapping avoids holes.
    let minutes = (s.hour % 12 * 60 + s.minute) as f32;
    for (i, angle) in [(2, (minutes - 683.) / 720.), (3, (s.minute as f32 - 23.) / 60.)] {
        let (sin, cos) = (angle * std::f32::consts::TAU).sin_cos();
        for y in -24..24 {
            for u in -24..24 {
                let a = (u as f32 * cos + y as f32 * sin).round() as i32 + 24;
                let b = (y as f32 * cos - u as f32 * sin).round() as i32 + 24;
                if (0..48).contains(&a) && (0..48).contains(&b) {
                    let color = ART[i].pixels[(b * 48 + a) as usize];
                    if color != 0 {
                        f.set(x + 24 + u, 50 + y, color);
                    }
                }
            }
        }
    }
}
fn calendar(f: &mut Framebuffer, fonts: &Fonts, x: i32, s: &State) {
    icon(f, 4, x, 27);
    let font = fonts.regular;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        [(s.month.clamp(1, 12) - 1) as usize];
    if month == "Jul" {
        icon(f, 5, x + 9, 36);
    } else {
        font.draw(f, x + 18 - font.measure(month) / 2, 35, month, BLACK);
    }
    let day = s.day.to_string();
    for (i, c) in day.chars().enumerate() {
        let left = x + 19 - day.len() as i32 * 4 + 9 * i as i32 - 1;
        if c == '2' {
            icon(f, 6, left, 52);
        } else {
            font.draw(f, left, 50, &c.to_string(), BLACK);
        }
    }
}
fn tools(f: &mut Framebuffer, fonts: &Fonts, s: &State) {
    for (slot, &id) in s.order.iter().enumerate() {
        let x = MID[slot];
        let arrow = ARROWS[slot];
        icon(f, 22, arrow - 6, 9);
        if slot == 0 {
            f.hline(26, 5, 57, ACTIVE);
            f.hline(26, 18, 57, ACTIVE);
            f.vline(82, 5, 14, ACTIVE);
        }
        let (picture, dx, y) = match id {
            0 => {
                clock(f, x - 24, s);
                continue;
            }
            1 => {
                calendar(f, fonts, x - 18, s);
                continue;
            }
            2 => (7, -21, 26),
            3 => (8, -23, 27),
            4 => (9, -24, 38),
            5 => (10, -21, 40),
            6 => (11, -24, 26),
            7 => {
                for (k, v) in s.meters.iter().enumerate() {
                    let h = (*v).clamp(0, 37);
                    let left = x - 22 + k as i32 * 28;
                    f.fill(Rect::new(left, 63 - h, 16, h), rgb(0xff0000));
                    let blue = h.min(18);
                    f.fill(Rect::new(left, 63 - blue, 16, blue), rgb(0x0013ff));
                }
                (12, -23, 64)
            }
            8 => (13, -20, 35),
            _ => (14, -11, 35),
        };
        icon(f, picture, x + dx, y);
    }
    for (i, (x, y)) in [(323, 13), (611, 10), (611, 54)].into_iter().enumerate() {
        icon(f, 15 + i, x, y);
    }
}
fn panel(fonts: &Fonts, s: &State) -> Framebuffer {
    let mut f = Framebuffer::new(WIDTH, HEIGHT, FACE);
    frame(&mut f, Rect::new(0, 0, WIDTH, HEIGHT), true);
    f.fill(Rect::new(4, 4, 945, 78), FACE);
    edge(&mut f, Rect::new(4, 4, 945, 78), false);
    for (x, w) in [(5, 20), (928, 20)] {
        edge(&mut f, Rect::new(x, 5, w, 14), false);
        for y in 19..81 {
            f.hline(x, y, w, if y % 2 == 1 { LIGHT } else { DARK });
        }
    }
    edge(&mut f, Rect::new(9, 10, 12, 4), false);
    edge(&mut f, Rect::new(936, 10, 4, 4), false);
    f.set(939, 10, DARK);
    f.hline(25, 19, 902, LIGHT);
    f.hline(25, 80, 902, DARK);
    f.vline(25, 5, 76, LIGHT);
    f.vline(927, 5, 76, DARK);
    for &x in &EDGES[1..] {
        if x == 639 {
            continue;
        }
        f.vline(x - 1, 5, 14, DARK);
        f.vline(x, 5, 14, LIGHT);
    }
    f.vline(749, 20, 60, DARK);
    f.vline(750, 20, 60, LIGHT);
    f.vline(811, 20, 60, DARK);
    f.set(812, 20, LIGHT);
    f.set(812, 79, LIGHT);
    let sw = Rect::new(314, 5, 326, 76);
    f.fill(sw, FACE);
    edge(&mut f, sw, false);
    for (i, (x, y)) in [(360, 21), (489, 21), (360, 54), (490, 55)].into_iter().enumerate() {
        let r = workspace(i);
        f.fill(r, INDIGO);
        for k in 0..3 {
            let (l, d) = (rgb(0xb7b7d1), rgb(0x2f2f4a));
            let r = r.inset(k, k, k, k);
            if k == 0 || i == s.space {
                bevel(&mut f, r, d, l);
            } else {
                bevel(&mut f, r, l, d);
            }
        }
        icon(&mut f, 18 + i, x, y);
    }
    tools(&mut f, fonts, s);
    if let Some((_, r)) = targets().find(|(c, _)| Some(*c) == s.pressed) {
        edge(&mut f, r, true);
        edge(&mut f, r.inset(1, 1, 1, 1), true);
    }
    f
}
pub fn paint(f: &mut Framebuffer, fonts: &Fonts, s: &State) -> BarLayout {
    *f = ground(f.width, f.height, s.top);
    if s.collapsed {
        let r = Rect::new(f.width / 2 - 40, HEIGHT - 23, 80, 23);
        f.fill(r, FACE);
        edge(f, r, false);
        fonts.regular.draw(f, r.x + 10, r.y + 5, "Front Panel", BLACK);
    } else {
        let panel = panel(fonts, s);
        if f.width >= WIDTH {
            f.blit(&panel, offset(f.width), 0);
        } else {
            for y in 0..HEIGHT {
                for x in 0..f.width {
                    f.set(x, y, panel.get(x * WIDTH / f.width, y));
                }
            }
        }
    }
    layout(f.width)
}

/// Bevel applications retain their title-button hit rectangles. Use the dtwm
/// system menu, centred title and inset gadgets within those bounds.
pub(crate) fn caption(f: &mut Framebuffer, r: Rect, window: &crate::window::Frame<'_>) {
    use crate::window::TitleButton::*;
    let (color, l, d) = if window.active { (ACTIVE, TOP, BOTTOM) } else { (INDIGO, rgb(0xb7b7d1), rgb(0x2f2f4a)) };
    let outer = Rect::new(0, 0, f.width, f.height);
    frame(f, outer, window.active);
    let inside = outer.inset(r.x - 1, r.y - 1, r.x - 1, r.y - 1);
    bevel(f, inside, d, l);
    let body = Rect::new(r.x, r.bottom(), r.w, f.height - r.bottom() - r.x);
    f.fill(body, FACE);
    edge(f, body, false);
    let cell = |f: &mut Framebuffer, b: Rect, down: bool| {
        f.fill(b, color);
        if down {
            bevel(f, b, d, l);
        } else {
            bevel(f, b, l, d);
        }
    };
    let end = window.buttons.first().map_or(r.right(), |b| b.rect.x - 1);
    let title = Rect::new(r.x + 19, r.y, end - r.x - 19, r.h);
    cell(f, Rect::new(r.x, r.y, 19, r.h), false);
    bevel(f, Rect::new(r.x + 4, r.y + 7, 11, 4), l, d);
    cell(f, title, false);
    let font = &*FONT;
    let text = font.elide(window.title, (title.w - 8).max(0));
    font.draw(f, title.x + (title.w - font.measure(&text)) / 2, title.y + (title.h - font.height) / 2, &text, WHITE);
    for (i, b) in window.buttons.iter().enumerate() {
        let x = b.rect.x - 1;
        let right = window.buttons.get(i + 1).map_or(r.right(), |b| b.rect.x - 1);
        let tile = Rect::new(x, r.y, right - x, r.h);
        cell(f, tile, b.pressed);
        let cx = x + tile.w / 2;
        let cy = r.y + r.h / 2;
        match b.button {
            Minimize => bevel(f, Rect::new(cx - 2, cy - 2, 4, 4), l, d),
            Maximize => bevel(f, Rect::new(cx - 5, cy - 5, 11, 11), l, d),
            Help => {
                font.draw(f, cx - 3, cy - font.height / 2, "?", l);
            }
            Close => {
                for i in -4..=4 {
                    f.set(cx + i, cy + i, d);
                    f.set(cx - i, cy + i, d);
                    f.set(cx + i, cy + i - 1, l);
                    f.set(cx - i, cy + i - 1, l);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn style_manager_and_palettes_route_every_click() {
        let fonts = Fonts { regular: &FONT, bold: &FONT };
        for panel in [menu::manager(), menu::palette(), menu::drawer(&State::default(), 0)] {
            let menu = panel.menu();
            let positions = menu::layout(&fonts, &menu, 768);
            assert_eq!(positions.rects.len(), panel.0.len());
            for (index, r) in positions.rects.iter().enumerate() {
                assert!(r.right() <= positions.width && r.bottom() <= positions.height);
                assert_eq!(
                    positions.hit(&menu, crate::paint::MenuStyle::Popup, r.x + r.w / 2, r.y + r.h / 2),
                    Some(index)
                );
            }
        }
    }
    #[test]
    fn controls_are_reachable_at_each_width() {
        for width in [320, 640, 952, 953, 1024, 3840] {
            for (target, r) in targets() {
                let x = (r.x + r.w / 2) * width.min(WIDTH) / WIDTH + offset(width);
                assert_eq!(hit(width, &State::default(), x, r.y + r.h / 2), Some(target));
            }
        }
    }
    #[test]
    fn moving_tools_keeps_the_drawer_and_rejects_a_broken_order() {
        let mut s = State::default();
        s.order.swap(0, 6);
        let mut read = State::default();
        read.restore(&s.save());
        read.restore("9 9 9 9 9 9 9 9 9 9");
        assert_eq!(read.order, s.order);
        assert_eq!(menu::drawer(&read, 0).0[1].0.label, "Style Manager");
    }
}
