//! Workplace Shell colours, layout and painting at 96 DPI.
use crate::theme::{BarMetrics, BarStyle, Colors, Theme, WIN2000, rgb};

pub const THEME: Theme = Theme {
    slug: "warp4",
    bar_style: BarStyle::Warp4,
    bar: BarMetrics { height: 32, ..WIN2000.bar },
    colors: Colors {
        face: rgb(0xcccccc),
        light: rgb(0xdddddd),
        dark_shadow: rgb(0x333333),
        shadow: rgb(0x777777),
        menu: rgb(0xcccccc),
        desktop: rgb(0x315f91),
        captions: Some([[rgb(0x002878), rgb(0x406da2), rgb(0xffffff)], [rgb(0x808080), rgb(0xb0b0b0), rgb(0xffffff)]]),
        menu_highlight: rgb(0x000080),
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
    Shredder,
}

pub const TRAYS: &[(&str, &[Tool])] = &[
    ("System", &[Tool::Drives, Tool::Network, Tool::Documents, Tool::Settings, Tool::Programs, Tool::Help]),
    ("Applications", &[Tool::Editor, Tool::Calculator, Tool::Paint, Tool::Web, Tool::Mail]),
    ("Desktop", &[Tool::Desktop, Tool::Windows, Tool::Shredder, Tool::Settings]),
];

pub const OBJECTS: &[(System, &str, Tool)] = &[
    (System::MyComputer, "OS/2 System", Tool::Menu),
    (System::WindowsExplorer, "Programs", Tool::Programs),
    (System::MyNetworkPlaces, "Connections", Tool::Network),
    (System::OutlookExpress, "Assistance Center", Tool::Help),
    (System::MyDocuments, "Information", Tool::Documents),
    (System::InternetExplorer, "WebExplorer", Tool::Web),
    (System::RecycleBin, "Shredder", Tool::Shredder),
];

/// Both the painter and pointer dispatch consume these exact rectangles.
pub struct Center {
    pub tools: Vec<(Tool, Rect)>,
    pub layout: BarLayout,
}

impl Center {
    pub fn new(width: i32, notifications: usize, tray: usize) -> Self {
        let mut tools = vec![];
        let mut x = 3;
        let button = |x, w| Rect::new(x, 3, w, 26);
        let start = button(x, 48);
        tools.push((Tool::Menu, start));
        x = start.right() + 2;
        let clock = if width >= 230 { button(width - 73, 70) } else { button(width, 0) };
        for tool in [Tool::Windows, Tool::Lock, Tool::Find, Tool::Shutdown, Tool::Tray] {
            if x + 26 > clock.x {
                break;
            }
            tools.push((tool, button(x, 26)));
            x += 27;
        }
        let count = notifications.min(((clock.x - x - 56).max(0) / 19) as usize);
        let left = clock.x - count as i32 * 19;
        let icons = (0..count).map(|i| Rect::new(left + 19 * i as i32, 8, 16, 16)).collect();
        let well = button(left, (width - left).max(0));
        x += 4;
        for &tool in TRAYS[tray % TRAYS.len()].1 {
            if x + 26 > left {
                break;
            }
            tools.push((tool, button(x, 26)));
            x += 27;
        }
        if x + 72 < left {
            tools.push((Tool::Monitor, button(left - 70, 66)));
        }
        if clock.w > 0 {
            tools.push((Tool::Clock, clock));
        }
        Self {
            tools,
            layout: BarLayout {
                start,
                tasks: vec![],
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

fn relief(f: &mut Framebuffer, r: Rect, face: u32, down: bool) {
    let c = THEME.colors;
    f.fill(r, face);
    let (a, b) = if down { (c.shadow, c.highlight) } else { (c.highlight, c.shadow) };
    f.frame(r, a, b);
}

const NAVY: u32 = rgb(0x002269);
const BLUE: u32 = rgb(0x3289cd);
const WHITE: u32 = rgb(0xffffff);
const GOLD: u32 = rgb(0xffcc40);
const INK: u32 = rgb(0x171717);

/// Small pixel drawings shared by the WarpCenter and the desktop objects.
fn symbol(f: &mut Framebuffer, tool: Tool, x: i32, y: i32) {
    use Tool::*;
    let r = |a, b, w, h| Rect::new(x + a, y + b, w, h);
    match tool {
        Calculator | Editor | Paint | Web | Mail => {
            let file = match tool {
                Calculator => "calculator.exe",
                Editor => "notepad.exe",
                Paint => "paint.exe",
                Web => "explorer-web.exe",
                _ => "mail.exe",
            };
            if let Some(program) = crate::programs::OWN_PROGRAMS.iter().find(|p| p.file == file) {
                f.draw_icon(&(program.icon)(THEME.era).square(18), x + 1, y + 1);
            } else {
                relief(f, r(1, 2, 18, 16), BLUE, false);
            }
        }
        Shredder => f.draw_icon(&object(System::RecycleBin, false).square(18), x + 1, y + 1),
        Settings => {
            relief(f, r(1, 2, 18, 16), rgb(0x8091a0), false);
            for i in 0..3 {
                f.hline(x + 3, y + 5 + i * 5, 14, INK);
                relief(f, r(4 + i * 4, 3 + i * 5, 4, 5), WHITE, false);
            }
        }
        Drives | Network | Desktop | Windows | Monitor => {
            for d in if matches!(tool, Network | Windows) { &[0, 5][..] } else { &[2][..] } {
                let b = r(*d, *d, 15, 13);
                relief(f, b, rgb(0xbfbfbf), false);
                f.fill(b.inset(2, 2, 2, 2), NAVY);
                f.fill(b.inset(3, 3, 3, 4), if tool == Network { rgb(0x00a0a0) } else { BLUE });
                f.hline(x + d + 3, y + d + 13, 9, INK);
            }
        }
        Find => {
            for i in 0..9 {
                f.fill(r(10 + i, 10 + i, 3, 3), INK);
            }
            for i in 0i32..13 {
                let w = match (i - 6).abs() {
                    6 => 5,
                    5 => 9,
                    4 => 11,
                    _ => 13,
                };
                f.fill(r(7 - w / 2, 1 + i, w, 1), NAVY);
                if i > 0 && i < 12 {
                    f.fill(r(8 - w / 2, 1 + i, w - 2, 1), rgb(0x89e3f4));
                }
            }
            f.fill(r(4, 4, 4, 2), WHITE);
        }
        Lock => {
            f.frame(r(5, 1, 10, 12), WHITE, INK);
            f.frame(r(6, 2, 8, 10), INK, WHITE);
            relief(f, r(2, 8, 16, 11), GOLD, false);
            f.fill(r(9, 10, 3, 5), INK);
        }
        Shutdown => {
            relief(f, r(2, 2, 16, 16), rgb(0xb81014), false);
            f.fill(r(5, 9, 10, 3), WHITE);
        }
        Tray => {
            for i in 0..3 {
                relief(f, r(2, 2 + i * 5, 16, 5), BLUE, false);
            }
            for i in 0..5 {
                f.hline(x + 6 + i, y + 14 + i, 9 - i * 2, INK);
            }
        }
        _ => {
            let face = match tool {
                Help => rgb(0xb24253),
                Programs => rgb(0x388456),
                Menu => BLUE,
                _ => GOLD,
            };
            relief(f, r(1, 2, 9, 6), face, false);
            relief(f, r(1, 5, 18, 13), face, false);
            f.fill(r(4, 6, 13, 8), WHITE);
            for j in 0..3 {
                f.hline(x + 5, y + 7 + j * 2, 8 - j, NAVY);
            }
            relief(f, r(2, 11, 17, 7), face, false);
        }
    }
}

pub fn object(system: System, selected: bool) -> Icon {
    let mut f = Framebuffer::new(32, 32, 0);
    let tool = OBJECTS.iter().find(|(s, _, _)| *s == system).map_or(Tool::Programs, |o| o.2);
    if system == System::RecycleBin {
        relief(&mut f, Rect::new(5, 10, 22, 18), rgb(0x989898), false);
        relief(&mut f, Rect::new(8, 2, 16, 12), WHITE, false);
        for i in 0..6 {
            f.vline(9 + i * 2, 20, 11, WHITE);
        }
        f.fill(Rect::new(5, 14, 22, 5), NAVY);
    } else {
        let mut small = Framebuffer::new(21, 21, 0);
        symbol(&mut small, tool, 0, 0);
        for y in 0..31 {
            for x in 0..31 {
                f.set(x, y, small.get(x * 2 / 3, y * 2 / 3));
            }
        }
    }
    if selected {
        f.frame(Rect::new(0, 0, 32, 32), WHITE, WHITE);
    }
    Icon { width: 32, height: 32, pixels: f.pixels }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct State {
    pub tray: usize,
    pub pressed: Option<Tool>,
    pub memory_load: u32,
}

pub fn paint(f: &mut Framebuffer, fonts: &Fonts, bar: &Bar, state: State) -> BarLayout {
    let center = Center::new(f.width, bar.tray.len(), state.tray);
    let c = THEME.colors;
    relief(f, Rect::new(0, 0, f.width, 32), c.face, false);
    for &(t, r) in &center.tools {
        let down = state.pressed == Some(t);
        let d = i32::from(down);
        relief(f, r, c.face, down);
        let x = r.x + 3 + d;
        let y = r.y + 3 + d;
        match t {
            Tool::Menu => {
                for i in 0..20 {
                    f.hline(x, y + i, 42, rgb(0x001040 + 0x20205 * (19 - i) as u32));
                }
                fonts.bold.draw(f, x + 8, y + 3, "OS/2", WHITE);
            }
            Tool::Clock => {
                relief(f, r.inset(1, 1, 1, 1), INK, true);
                fonts.bold.draw_clipped(
                    f,
                    r.right() - 2,
                    x + ((r.w - 6 - fonts.bold.measure(&bar.clock)) / 2).max(0),
                    y + 3,
                    &bar.clock,
                    rgb(0x83ff65),
                );
            }
            Tool::Monitor => {
                relief(f, r.inset(1, 1, 1, 1), INK, true);
                fonts.regular.draw(f, x + 2, y, &format!("RAM {}%", state.memory_load), WHITE);
                for i in 0..20 {
                    f.fill(
                        Rect::new(x + 3 * i, y + 15, 2, 4),
                        if i * 5 < state.memory_load as i32 { rgb(0x40da80) } else { rgb(0x405050) },
                    );
                }
            }
            _ => symbol(f, t, x, y),
        }
    }
    for (rect, icon) in center.layout.tray.iter().zip(&bar.tray) {
        if let Some(icon) = icon {
            f.draw_icon(&icon.square(16), rect.x, rect.y);
        }
    }
    center.layout
}

/// A woven ground and a two-colour sweeping wave, drawn once per desktop size.
pub fn ground(w: i32, h: i32) -> Framebuffer {
    let mut f = Framebuffer::new(w, h, THEME.colors.desktop);
    for y in 0..h {
        let row = 0x254d80 + ((h - y) * 24 / h.max(1)) as u32 * 0x010101;
        for x in 0..w {
            let shade = (((x ^ y) & 3) + ((x * 31 + y * 17) % 7)) as u32;
            f.set(x, y, rgb(row + shade * 0x010101));
        }
    }
    let span = (w * 2 / 3).min(h).max(1);
    for x in 0..span {
        let u = x as f64 / span as f64;
        let wave = ((u * 2. - 1.) * std::f64::consts::PI).sin();
        let y = h / 2 + (wave * span as f64 * 0.09) as i32;
        let a = (span as f64 * 0.064 * (1. - (u * 2. - 1.).powi(2))) as i32;
        let x = x + (w - span) / 2;
        for i in 0..a {
            let k = (i * 66 / a) as u32;
            f.set(x, y + i, rgb(0x93abbb + k * 0x010101));
            f.set(x, y + i + a + 2, rgb(0x183987 + k * 0x010101));
        }
    }
    // The logotype is part of the ground. Use a small slanted pixel alphabet
    // so the wallpaper is independent of the installed fonts.
    let letters = [
        [14, 17, 17, 17, 17, 17, 14],
        [15, 16, 16, 14, 1, 1, 30],
        [1, 1, 2, 4, 8, 16, 16],
        [14, 17, 1, 2, 4, 8, 31],
        [17, 17, 17, 17, 21, 21, 10],
        [14, 17, 17, 31, 17, 17, 17],
        [30, 17, 17, 30, 20, 18, 17],
        [30, 17, 17, 30, 16, 16, 16],
    ];
    let unit = (span / 68).max(1);
    for (i, letter) in letters.iter().enumerate() {
        let x0 = w / 2 + (i as i32 % 4 * 6 - 12) * unit + if i < 4 { -span / 7 } else { span / 7 };
        let y0 = h / 2 + if i < 4 { span / 26 } else { -span / 7 };
        for depth in (0..=unit).rev() {
            for y in 0..7 * unit {
                let shade =
                    if depth > 0 { rgb(0x0c2748) } else { rgb(0xf5f8ff - 0x010101 * (y * 70 / (7 * unit)) as u32) };
                for x in 0..5 * unit {
                    if letter[(y / unit) as usize] & (16 >> (x / unit)) != 0 {
                        f.set(x0 + x + (7 * unit - y) / 3 + depth, y0 + y + depth, shade);
                    }
                }
            }
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_keeps_its_commands_and_notifications_apart() {
        for width in [96, 240, 320, 640, 1280] {
            for tray in 0..TRAYS.len() {
                let c = Center::new(width, 12, tray);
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

pub fn caption(f: &mut Framebuffer, fonts: &Fonts, r: Rect, frame: &crate::window::Frame<'_>) {
    use crate::window::TitleButton::*;
    let face = if frame.active { rgb(0x000080) } else { rgb(0x808080) };
    relief(f, r, face, false);
    let left = Rect::new(r.x + 1, r.y + 1, r.h - 2, r.h - 2);
    relief(f, left, THEME.colors.face, false);
    f.fill(Rect::new(left.x + 3, left.y + 7, 11, 3), INK);
    f.hline(left.x + 3, left.y + 7, 10, WHITE);
    let right = frame.buttons.first().map_or(r.right(), |b| b.rect.x);
    fonts.bold.draw_clipped(f, right - 2, left.right() + 4, r.y + 2, frame.title, WHITE);
    for button in frame.buttons {
        let b = button.rect;
        let d = i32::from(button.pressed);
        let x = b.x + 4 + d;
        let y = b.y + 3 + d;
        let ink = if button.enabled { INK } else { THEME.colors.shadow };
        relief(f, b, THEME.colors.face, button.pressed);
        match button.button {
            Minimize => f.fill(Rect::new(x, y + 6, 8, 2), ink),
            Maximize => f.frame(Rect::new(x, y, 8, 8), ink, ink),
            Help => {
                fonts.bold.draw(f, x, b.y, "?", ink);
            }
            Close => {
                for i in 0..8 {
                    f.set(x + i, y + i, ink);
                    f.set(x + i, y + 7 - i, ink);
                }
            }
        }
    }
}
