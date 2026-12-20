//! Workplace Shell colours, layout and painting at 96 DPI.
use crate::theme::{BarMetrics, BarStyle, Colors, Theme, WIN2000, rgb};

pub const THEME: Theme = Theme {
    slug: "warp4",
    bar_style: BarStyle::Warp4,
    bar: BarMetrics { height: 22, ..WIN2000.bar },
    colors: Colors {
        face: rgb(0xcfcfcf),
        light: rgb(0x828282),
        dark_shadow: rgb(0x000000),
        shadow: rgb(0x828282),
        menu: rgb(0xcfcfcf),
        desktop: rgb(0x2800aa),
        captions: Some([[rgb(0x2800aa), rgb(0x2800aa), rgb(0xffffff)], [rgb(0x808080), rgb(0xb0b0b0), rgb(0xffffff)]]),
        menu_highlight: rgb(0x0000aa),
        ..WIN2000.colors
    },
    ..WIN2000
};

use crate::desktop_icons::System;
use crate::fb::{Framebuffer, Icon, Rect};
use crate::layout::BarLayout;
use crate::paint::Bar;
use crate::text::Fonts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Menu,
    Slot(usize),
    More,
    Windows,
    Lock,
    Find,
    Shutdown,
    Tray,
    Drives,
    Network,
    Documents,
    Settings,
    Programs,
    Help,
    Editor,
    Calculator,
    Web,
    Paint,
    Mail,
    Clock,
    Desktop,
    Monitor,
    OpenFolder,
    Navigator,
    Information,
    Shredder,
}

pub const TRAYS: &[(&str, &[Tool])] = &[
    ("System", &[Tool::Drives, Tool::Network, Tool::Documents, Tool::Settings, Tool::Programs, Tool::Information]),
    ("Applications", &[Tool::Editor, Tool::Calculator, Tool::Paint, Tool::Web, Tool::Mail]),
    ("Desktop", &[Tool::Desktop, Tool::Windows, Tool::Shredder, Tool::Settings]),
];

pub const OBJECTS: &[(System, &str, Tool)] = &[
    (System::OutlookExpress, "Assistance Center", Tool::Help),
    (System::MyNetworkPlaces, "Connections", Tool::Network),
    (System::MyComputer, "OS/2 System", Tool::Menu),
    (System::WindowsExplorer, "Programs", Tool::Programs),
    (System::InternetExplorer, "WebExplorer", Tool::Web),
    (System::MyDocuments, "Get Netscape Navigator", Tool::Navigator),
    (System::RecycleBin, "Shredder", Tool::Shredder),
];

/// Both the painter and pointer dispatch consume these exact rectangles.
pub struct Center {
    pub tools: Vec<(Tool, Rect)>,
    pub layout: BarLayout,
}

impl Center {
    pub fn new(width: i32, notifications: usize, task_count: usize, p: &Preferences) -> Self {
        let shown = |t| !p.hidden.contains(&t);
        let mut tools = vec![];
        let start = Rect::new(1, 1, 40, 21);
        tools.push((Tool::Menu, start));
        let mut x = 42;
        let cw = if width >= 310 && shown(Tool::Clock) { 91 } else { 0 };
        let clock = Rect::new(width - cw, 1, cw, 21);
        let help = shown(Tool::Help) && clock.x >= 90;
        let end = clock.x - if help { 23 } else { 0 };
        let mut add = |tool, w, gap| {
            if shown(tool) && x + w + gap <= end {
                tools.push((tool, Rect::new(x, 1, w, 21)));
                x += w + gap;
            }
        };
        for t in [Tool::Windows, Tool::Lock, Tool::Find, Tool::Shutdown] {
            add(t, 23, 0);
        }
        if width >= 530 {
            add(Tool::Monitor, 177, 1);
        }
        add(Tool::Tray, 22, 1);
        let well = Rect::new(x, 1, (end - 1 - x).max(0), 21);
        x += 1;
        let pins = &p.pins[p.selected];
        let available = (well.w - 2).max(0);
        let list = p.buttons != Buttons::Off && task_count != 0;
        let pin_min = if pins.is_empty() { 0 } else { 23 };
        let task_min = if list { (available / 3).clamp(23, 120) } else { 0 };
        let count = notifications.min(((available - pin_min - task_min).max(0) / 19) as usize);
        let icons = (1..=count).rev().map(|i| Rect::new(well.right() - 19 * i as i32, 3, 16, 16)).collect();
        let limit = well.right() - 19 * count as i32 - 1;
        let slots = ((limit - x - task_min).max(0) / 23) as usize;
        for i in 0..pins.len().min(slots) {
            let tool = if i + 1 == slots && pins.len() > slots { Tool::More } else { Tool::Slot(i) };
            tools.push((tool, Rect::new(x, 2, 22, 19)));
            x += 23;
        }
        let mut tasks = vec![];
        if list {
            let room = (limit - x).max(0);
            let min = if p.buttons == Buttons::Icons { 23 } else { 44 };
            let visible = task_count.min((room / min) as usize);
            if visible > 0 {
                let max = if p.buttons == Buttons::Icons { 23 } else { p.width };
                let stride = (room / visible as i32).min(max);
                for _ in 0..visible {
                    tasks.push(Rect::new(x, 2, stride - 1, 19));
                    x += stride;
                }
            }
        }
        if help {
            tools.push((Tool::Help, Rect::new(end, 1, 22, 21)));
        }
        if cw > 0 {
            tools.push((Tool::Clock, clock));
        }
        Self {
            tools,
            layout: BarLayout {
                start,
                tasks,
                first_task: 0,
                scroll: None,
                well,
                tray: icons,
                clock,
                number: None,
                quick: None,
                task_band: None,
                pinned: vec![],
                show_desktop: None,
                tray_arrow: None,
                task_pages: vec![],
                language: None,
                aero: false,
            },
        }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Tool> {
        self.tools.iter().find(|(_, r)| r.contains(x, y)).map(|(t, _)| *t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_keeps_its_commands_and_notifications_apart() {
        for width in [96, 240, 320, 640, 1280] {
            for tray in 0..TRAYS.len() {
                let c = Center::new(width, 12, 0, &Preferences { selected: tray, ..Default::default() });
                for &(t, r) in &c.tools {
                    assert_eq!(c.hit(r.x + 1, r.y + 1), Some(t));
                    assert!(r.right() <= width);
                }
                for r in c.layout.tray {
                    assert!(!c.tools.iter().any(|(_, b)| b.contains(r.x, r.y)));
                }
            }
        }
    }
}

use crate::text::Font;
use std::sync::LazyLock;
pub mod menu;
pub mod trays;
use std::sync::Arc;
use trays::{Buttons, Pin, Preferences};

const BLACK: u32 = rgb(0);
const WHITE: u32 = rgb(0xffffff);
const GRAY: u32 = rgb(0x828282);
const FACE: u32 = rgb(0xcfcfcf);
const BLUE: u32 = rgb(0x0000aa);

/// Indexed art, one shared palette, each image prefixed by its u16 width and height.
static SPRITES: LazyLock<Vec<Icon>> = LazyLock::new(|| {
    let (pal, mut bytes) = bevel_art::warp4::SPRITES.split_at(1024);
    let mut result = Vec::new();
    while !bytes.is_empty() {
        let width = u16::from_le_bytes([bytes[0], bytes[1]]) as i32;
        let height = u16::from_le_bytes([bytes[2], bytes[3]]) as i32;
        let (image, rest) = bytes[4..].split_at((width * height) as usize);
        let pixels = image
            .iter()
            .map(|&v| {
                let i = v as usize * 4;
                u32::from_le_bytes(pal[i..i + 4].try_into().unwrap())
            })
            .collect();
        result.push(Icon { width, height, pixels });
        bytes = rest;
    }
    result
});

/// Complete the sampled alphabet with the kit's stored characters for user text.
static SMALL: LazyLock<Font> = LazyLock::new(|| {
    let sampled = Font::parse(bevel_art::warp4::LETTERS).unwrap();
    let mut glyphs = sampled.glyphs().to_vec();
    // Bearings that the samples share with the adjacent cell.
    for g in &mut glyphs {
        if g.ch == 'h' {
            g.ink_x += 1;
            g.advance += 1;
        }
    }
    let fallback = crate::text::ms_sans_serif();
    for g in fallback.glyphs() {
        if sampled.glyphs().iter().any(|s| s.ch == g.ch) {
            continue;
        }
        let mut g = g.clone();
        g.ink.resize((g.ink_w * sampled.height) as usize, false);
        glyphs.push(g);
    }
    Font::new(sampled.name, false, sampled.height, sampled.ascent, glyphs).unwrap()
});

fn index(s: System) -> usize {
    OBJECTS.iter().position(|o| o.0 == s).unwrap_or(2)
}
pub fn object(s: System, _selected: bool) -> Icon {
    SPRITES[1 + 3 * index(s)].clone()
}
fn label(s: System) -> &'static Icon {
    &SPRITES[2 + 3 * index(s)]
}

pub(crate) fn label_rect(s: System, cell: Rect) -> Rect {
    let l = label(s);
    Rect::new(cell.x + 37 - (l.width + 1) / 2, cell.y + 39, l.width, l.height)
}

pub(crate) fn selection(f: &mut Framebuffer, x: i32, y: i32) {
    for j in -4..36 {
        for i in -4..36 {
            if (-2..34).contains(&i) && (-2..34).contains(&j) {
                f.set(x + i, y + j, if (i + j) % 2 == 0 { rgb(0x7d7d7d) } else { GRAY });
            } else if (i == -4 || i == 35 || j == -4 || j == 35) && (i + j) % 2 != 0 {
                f.set(x + i, y + j, GRAY);
            }
        }
    }
}

pub(crate) fn paint_label(f: &mut Framebuffer, s: System, r: Rect, selected: bool) {
    f.fill(r, if selected { GRAY } else { THEME.colors.desktop });
    f.draw_icon(label(s), r.x, r.y);
}

/// The system objects have conventional resting places. Dragged positions still
/// belong to the desktop's normal saved layout.
pub(crate) fn position(s: System, area: Rect) -> (i32, i32) {
    let (x, y) = match s {
        System::MyComputer => (30, 42),
        System::OutlookExpress => (30, 129),
        System::MyNetworkPlaces => (30, 205),
        System::WindowsExplorer => (30, 282),
        System::InternetExplorer => (30, 359),
        System::MyDocuments => (94, 359),
        _ => (area.w - 98, area.h - 61),
    };
    (x, y)
}

pub fn ground(w: i32, h: i32) -> Framebuffer {
    let paper = &SPRITES[0];
    let mut f = Framebuffer::new(w, h, THEME.colors.desktop);
    // Scale uniformly about the logo. On wide monitors repeat only the outer
    // texture, keeping the lettering at its original aspect ratio.
    let span = (h * 4 / 3).min(w).max(1);
    for y in 0..h {
        let sy = (y - (h - span * 3 / 4) / 2) * 640 / span;
        for x in 0..w {
            let sx = (x - (w - span) / 2) * 640 / span;
            let edge = |v: i32, n: i32| {
                if v < 0 {
                    v.rem_euclid(64)
                } else if v >= n {
                    n - 64 + v % 64
                } else {
                    v
                }
            };
            f.set(x, y, paper.pixels[(edge(sy, 480) * 640 + edge(sx, 640)) as usize]);
        }
    }
    f
}

#[derive(Clone, Debug)]
pub struct State {
    pub prefs: Arc<Preferences>,
    pub pictures: Arc<std::collections::HashMap<String, Icon>>,
    pub pressed: Option<Tool>,
    pub disk: Option<Disk>,
}
impl Default for State {
    fn default() -> Self {
        static DEFAULT: LazyLock<Arc<Preferences>> = LazyLock::new(Arc::default);
        Self { prefs: DEFAULT.clone(), pictures: Default::default(), pressed: None, disk: None }
    }
}
impl State {
    pub fn pins(&self) -> &[Pin] {
        &self.prefs.pins[self.prefs.selected]
    }
    pub fn picture(&self, pin: &Pin) -> Icon {
        use Tool::*;
        let t = match pin {
            Pin::File(path) => {
                return self
                    .pictures
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| crate::icons::program_group(THEME.era))
                    .square(16);
            }
            Pin::Builtin(t) => *t,
        };
        if let Some(i) = TRAYS[0].1.iter().position(|&action| action == t) {
            return SPRITES[29 + i].clone();
        }
        let file = match t {
            Desktop => return object(System::MyComputer, false).square(16),
            Windows => return SPRITES[23].clone(),
            Shredder => return object(System::RecycleBin, false).square(16),
            Editor => "notepad.exe",
            Calculator => "calculator.exe",
            Web => "explorer-web.exe",
            Paint => "paint.exe",
            _ => "mail.exe",
        };
        crate::programs::OWN_PROGRAMS
            .iter()
            .find(|p| p.file == file)
            .map_or_else(|| crate::icons::program_group(THEME.era), |p| (p.icon)(THEME.era))
            .square(16)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Disk {
    pub drive: char,
    pub filesystem: [u8; 8],
    pub free_mb: u64,
    pub total_mb: u64,
}

// The WarpCenter status fields use wider word spacing and tabular digits.
static STATUS: LazyLock<Font> = LazyLock::new(|| {
    let mut glyphs = SMALL.glyphs().to_vec();
    for g in &mut glyphs {
        match g.ch {
            ' ' => g.advance = 3,
            'P' | 'C' => g.advance = 7,
            'r' => {
                g.advance = 4;
                g.ink_x = 1;
            }
            _ => {}
        }
    }
    Font::new("WarpCenter status".into(), false, 14, 11, glyphs).unwrap()
});
fn meter(f: &mut Framebuffer, r: Rect, d: Disk) {
    let fs = std::str::from_utf8(&d.filesystem).unwrap_or("").trim_end_matches('\0');
    let x = r.x + 69;
    let label = STATUS.elide(&format!("{}:({fs})", d.drive), 48);
    STATUS.draw(f, r.x + 21, 4, &label, BLACK);
    let well = Rect::new(x, 3, 105, 16);
    f.frame(well, BLACK, BLACK);
    let fill = (103u64.saturating_mul(d.free_mb) / d.total_mb.max(1)).min(103) as i32;
    f.fill(Rect::new(x + 1, 4, fill, 14), BLUE);
    let free =
        if d.free_mb >= 10240 { format!("{} GB Free", d.free_mb / 1024) } else { format!("{} MB Free", d.free_mb) };
    STATUS.draw(f, x + 2, 4, &STATUS.elide(&free, 102), BLACK);
    for j in 4..18 {
        for i in x + 1..x + 1 + fill {
            if j < f.height && i < f.width && f.get(i, j) == BLACK {
                f.set(i, j, WHITE);
            }
        }
    }
}

fn raised(f: &mut Framebuffer, r: Rect, down: bool) {
    let (l, h) = if down { (BLACK, WHITE) } else { (WHITE, BLACK) };
    f.frame(r, l, h);
    f.set(r.right() - 1, r.y, l);
}

pub fn paint(f: &mut Framebuffer, _fonts: &Fonts, bar: &Bar, state: &State) -> BarLayout {
    let center = Center::new(f.width, bar.tray.len(), bar.tasks.len(), &state.prefs);
    f.fill(Rect::new(0, 0, f.width, 22), FACE);
    raised(f, center.layout.well, false);

    for &(t, r) in &center.tools {
        use Tool::*;
        let down = state.pressed == Some(t);
        if r.y == 2 {
            f.vline(r.x, r.y, r.h, if down { BLACK } else { WHITE });
            f.vline(r.right() - 1, r.y, r.h, if down { WHITE } else { BLACK });
        } else {
            raised(f, if t == Clock { Rect::new(r.x, r.y, r.w + 1, r.h) } else { r }, down);
        }
        let d = i32::from(down);
        let (n, dx, y) = match t {
            Menu => (0, 1, 4),
            Windows if r.y == 1 => (1, 2, 4),
            Lock => (2, 2, 4),
            Find => (3, 2, 4),
            Shutdown => (4, 2, 4),
            Monitor => {
                if let Some(disk) = state.disk {
                    meter(f, r, disk);
                }
                (5, 1, 2)
            }
            Tray => (6, 2, 4),
            Help => (13, 2, 4),
            Clock => {
                STATUS.draw(f, r.x + (r.w + 1 - STATUS.measure(&bar.clock)) / 2 + 1, 4, &bar.clock, BLACK);
                continue;
            }
            Slot(i) => {
                f.draw_icon(&state.picture(&state.pins()[i]), r.x + 2 + d, 3 + d);
                continue;
            }
            More => {
                SMALL.draw(f, r.x + 5 + d, 3 + d, ">>", BLACK);
                continue;
            }
            _ => continue,
        };
        f.draw_icon(&SPRITES[22 + n], r.x + dx + d, y + d);
    }
    for (r, task) in center.layout.tasks.iter().zip(&bar.tasks) {
        use crate::paint::TaskState;
        let pressed = matches!(task.state, TaskState::Active);
        let lit = matches!(task.state, TaskState::Flashing);
        f.fill(
            *r,
            if lit {
                BLUE
            } else if pressed {
                rgb(0xaaaaaa)
            } else {
                FACE
            },
        );
        raised(f, *r, pressed);
        let mut left = r.x + 3;
        if state.prefs.buttons != Buttons::Text {
            let side = if state.prefs.small_icons { 12 } else { 16 };
            let icon = task.icon.clone().unwrap_or_else(|| crate::icons::program_group(THEME.era));
            f.draw_icon(&icon.square(side), left + (16 - side) / 2, 3 + (16 - side) / 2);
            left += 19;
        }
        if state.prefs.buttons != Buttons::Icons {
            let label = SMALL.elide(&task.title, (r.right() - left - 3).max(0));
            SMALL.draw(f, left, 4 + i32::from(pressed), &label, if lit { WHITE } else { BLACK });
        }
    }
    for (r, i) in center.layout.tray.iter().zip(&bar.tray) {
        if let Some(i) = i {
            f.draw_icon(&i.square(16), r.x, r.y);
        }
    }
    center.layout
}

pub fn caption(f: &mut Framebuffer, fonts: &Fonts, r: Rect, frame: &crate::window::Frame<'_>) {
    use crate::window::TitleButton::*;
    let outer = Rect::new(0, 0, f.width, f.height);
    f.frame(outer, GRAY, BLACK);
    f.vline(f.width - 1, 0, f.height - 1, GRAY);
    f.hline(0, f.height - 1, 1, GRAY);
    f.frame(outer.inset(1, 1, 1, 1), WHITE, GRAY);
    f.vline(f.width - 2, 2, f.height - 4, FACE);
    f.set(f.width - 2, 1, WHITE);
    f.set(1, f.height - 2, WHITE);
    let x = r.x + 19;
    let y = r.y + 1;
    let right = frame.buttons.first().map_or(r.right() - 1, |b| b.rect.x);
    let title = Rect::new(x, y, right - x, 18);
    f.fill(title, if frame.active { THEME.colors.desktop } else { GRAY });
    raised_caption(f, title);
    if let Some(icon) = frame.icon {
        f.draw_icon(&icon.square(16), x - 17, y + 1);
    } else {
        f.draw_icon(&SPRITES[36], x - 17, y + 1);
    }
    fonts.bold.draw(f, x + 10, y + 2, &fonts.bold.elide(frame.title, (right - x - 12).max(0)), WHITE);
    for b in frame.buttons {
        let n = match b.button {
            Close => 37,
            Minimize => 39,
            Maximize => 40,
            Help => {
                fonts.bold.draw(f, b.rect.x + 3, b.rect.y, "?", BLACK);
                continue;
            }
        };
        let d = i32::from(b.pressed);
        f.draw_icon(&SPRITES[n], b.rect.x + 2 + d, y + 2 + d);
        if b.pressed {
            f.frame(b.rect, GRAY, WHITE);
        }
    }
}
fn raised_caption(f: &mut Framebuffer, r: Rect) {
    f.frame(r, GRAY, WHITE);
    f.set(r.x, r.bottom() - 1, GRAY);
}
