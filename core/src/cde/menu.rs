//! The Front Panel, Workspace Menu and Style Manager use the same popup host.
use super::*;
use crate::{
    bar_menu::BarCommand as B,
    paint::{EntryKind, Menu, MenuLayout},
    panel::{Command as C, Panel, Presentation, Tool},
};
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Install(usize),
    Remove(usize, usize),
    Bookmarks,
    Search,
    Terminal,
    Press(Control),
    Move(usize, usize),
    Reset,
    Style(usize),
    Manager,
    Palette,
}

const STYLE: [(&str, i32, i32); 9] = [
    ("Color", 11, 52),
    ("Font", 73, 54),
    ("Backdrop", 135, 72),
    ("Keyboard", 217, 74),
    ("Mouse", 297, 54),
    ("Beep", 355, 62),
    ("Screen", 421, 56),
    ("Window", 487, 59),
    ("Startup", 551, 69),
];
pub fn manager() -> Panel {
    let mut p = Panel::default();
    p.1 = Presentation::StyleManager;
    for (i, (label, _, _)) in STYLE.iter().enumerate() {
        p.add(label, C::Front(Action::Style(i)));
    }
    p
}
pub fn palette() -> Panel {
    let mut p = Panel::default();
    p.1 = Presentation::Palette;
    for (i, &(era, style)) in crate::theme::LOOKS.iter().enumerate() {
        p.add(crate::theme::look_title(era, style), C::Theme(i));
        p.check(style == BarStyle::Cde);
    }
    p
}
fn style(p: &mut Panel) {
    p.add("&Style Manager...", C::Front(Action::Manager));
    p.add("&Color", C::Child(palette()));
}
pub fn workspace(windows: Panel, space: usize) -> Panel {
    let mut p = Panel::default();
    let mut programs = Panel::default();
    programs.bar("Run...", B::Run);
    programs.add("Applications", C::Programs);
    programs.add("Calculator", C::Tool(Tool::Calculator));
    programs.add("Web Browser", C::Tool(Tool::Web));
    p.add("&Programs", C::Child(programs));
    p.add("&Windows", C::Child(windows));
    let mut spaces = Panel::default();
    for (i, name) in SPACES.iter().enumerate() {
        spaces.add(name, C::Front(Action::Press(Control::Space(i))));
        spaces.check(i == space);
    }
    p.add("Workspaces", C::Child(spaces));
    p.sep();
    p.bar("&File Manager", B::Explorer);
    p.add("Text &Editor", C::Tool(Tool::Editor));
    p.add("&Mail", C::Tool(Tool::Mail));
    style(&mut p);
    p.sep();
    p.add("&Lock Display", C::Tool(Tool::Lock));
    p.add("&Log Out...", C::Front(Action::Press(Control::Exit)));
    p
}
pub fn context(s: &State, target: Option<Control>, windows: Panel) -> Panel {
    let mut p = Panel::default();
    match target {
        Some(Control::Launcher(i) | Control::Drawer(i)) => {
            p.add(NAMES[s.order[i]], C::Front(Action::Press(Control::Launcher(i))));
            p.add("Open Subpanel", C::Front(Action::Press(Control::Drawer(i))));
            p.sep();
            if i > 0 {
                p.add("Move Left", C::Front(Action::Move(i, i - 1)));
            }
            if i < 9 {
                p.add("Move Right", C::Front(Action::Move(i, i + 1)));
            }
            p.add("Restore Front Panel", C::Front(Action::Reset));
            p.sep();
        }
        Some(Control::Space(i)) => {
            p.add(&format!("Switch to {}", SPACES[i]), C::Front(Action::Press(Control::Space(i))));
        }
        Some(t) => p.add(
            match t {
                Control::Exit => "Log Out...",
                Control::Lock => "Lock Display",
                Control::Minimize if s.collapsed => "Restore Front Panel",
                Control::Minimize => "Minimize Front Panel",
                Control::Activity => "Run...",
                _ => "Window List",
            },
            C::Front(Action::Press(t)),
        ),
        _ => {}
    }
    p.add("Workspace Menu", C::Child(workspace(windows, s.space)));
    style(&mut p);
    p.bar("Front Panel Settings...", B::Settings);
    p.add("Help", C::Tool(Tool::Help));
    p.sep();
    p.bar("Switch to Windows", B::SwitchToWindowsTaskbar);
    p.bar("Exit Bevel95", B::Exit);
    p
}
pub const DRAWERS: [&str; 10] =
    ["Links", "Cards", "Files", "Applications", "Mail", "Personal Printers", "Tools", "Hosts", "Help", "Trash"];
pub fn drawer(s: &State, i: usize) -> Panel {
    let id = s.order[i];
    let mut p = Panel::default();
    p.1 = Presentation::Drawer(id);
    p.add("Install Icon", C::Front(Action::Install(id)));
    p.0.last_mut().unwrap().0.icon = Some(ART[35].clone());
    let mut row = |label: &str, image: usize, command: C| {
        p.add(label, command);
        p.0.last_mut().unwrap().0.icon = Some(ART[image].clone());
    };
    let launch = C::Front(Action::Press(Control::Launcher(i)));
    match id {
        0 => {
            row("Web Browser", 36, launch);
            row("Personal Bookmarks", 37, C::Front(Action::Bookmarks));
            row("Find Web Page", 38, C::Front(Action::Search));
        }
        1 => {
            row("Calendar", 4, launch);
            row("Mail", 9, C::Tool(Tool::Mail));
        }
        2 => {
            row("Home Folder", 39, launch);
            row("Removable Media Manager", 40, C::Bar(B::MyComputer));
            row("Find Files", 38, C::Bar(B::Find));
            row("Network", 37, C::Tool(Tool::Network));
        }
        3 => {
            row("Text Editor", 42, launch);
            row("Terminal", 44, C::Front(Action::Terminal));
            row("Applications", 47, C::Tool(Tool::Programs));
            row("Calculator", 43, C::Tool(Tool::Calculator));
        }
        4 => {
            row("Mailer", 9, launch);
            row("Web Browser", 36, C::Tool(Tool::Web));
        }
        5 => {
            row("Print Manager", 45, launch);
            row("Documents", 39, C::Bar(B::MyDocuments));
        }
        6 => {
            row("Style Manager", 43, launch);
            row("Color", 23, C::Front(Action::Palette));
            row("Applications", 47, C::Tool(Tool::Programs));
        }
        7 => {
            row("Performance Meter", 46, launch);
            row("Window List", 44, C::Front(Action::Press(Control::Windows)));
        }
        8 => {
            row("Help Manager", 13, launch);
            row("About Bevel95", 47, C::Bar(B::About));
        }
        _ => {
            row("Trash", 14, launch);
            row("File Manager", 39, C::Bar(B::Explorer));
        }
    }
    p
}
fn drawer_layout(id: usize, m: &Menu) -> MenuLayout {
    let width = m
        .entries
        .iter()
        .map(|e| (FONT.measure_label(&e.label) + 55).min(380))
        .max()
        .unwrap_or(0)
        .max(FONT.measure(DRAWERS[id]) + 48)
        .max(203);
    let mut rects = vec![Rect::new(5, 24, width - 10, 40)];
    for i in 1..m.entries.len() {
        rects.push(Rect::new(5, 76 + 45 * (i as i32 - 1), width - 10, 40));
    }
    base(width, rects.last().unwrap().bottom() + 6, rects)
}
fn drawer_paint(f: &mut Framebuffer, id: usize, m: &Menu, l: &MenuLayout) {
    let (w, h) = (f.width, f.height);
    f.fill(Rect::new(0, 0, w, h), FACE);
    let title_bar = Rect::new(0, 0, w, 19);
    f.fill(title_bar, ACTIVE);
    bevel(f, title_bar, TOP, BOTTOM);
    for r in [Rect::new(1, 1, 18, 17), Rect::new(19, 1, w - 20, 17)] {
        bevel(f, r, TOP, BOTTOM);
        if r.x == 1 {
            f.set(r.right() - 1, r.y, BOTTOM);
        }
    }
    bevel(f, Rect::new(4, 7, 11, 4), TOP, BOTTOM);
    let title = DRAWERS[id];
    FONT.draw(f, 19 + (w - 19 - FONT.measure(title)) / 2, 4, title, WHITE);
    edge(f, Rect::new(0, 19, w, 51), false);
    edge(f, Rect::new(0, 70, w, h - 70), false);
    f.set(w - 1, 70, DARK);
    for (i, (e, &r)) in m.entries.iter().zip(&l.rects).enumerate() {
        if m.hover == Some(i) {
            f.frame(r, ACTIVE, ACTIVE);
        }
        if let Some(pic) = &e.icon {
            let pic = pic.downscaled(32);
            f.draw_icon(&pic, (if i == 0 { 9 } else { 10 }) + (32 - pic.width) / 2, r.y + 4 + (32 - pic.height) / 2);
        }
        let x = if i == 0 { 44 } else { 45 };
        let y = r.y + 14;
        FONT.draw_label(f, (x + 1, y + 1), &e.label, w - 50, DARK, false);
        FONT.draw_label(f, (x, y), &e.label, w - 50, WHITE, false);
    }
}
fn base(w: i32, h: i32, rects: Vec<Rect>) -> MenuLayout {
    MenuLayout {
        width: w,
        height: h,
        frame: 2,
        columns: vec![(2, w - 4)],
        rects,
        lines: vec![],
        scroll: None,
        shortcut_x: w - 50,
    }
}
pub(crate) fn layout(fonts: &Fonts, m: &Menu, max: i32) -> MenuLayout {
    match m.presentation {
        Presentation::Drawer(id) => drawer_layout(id, m),
        Presentation::StyleManager => {
            base(629, 140, STYLE.iter().map(|&(_, x, w)| Rect::new(x - 2, 57, w + 4, 74)).collect())
        }
        Presentation::Palette => base(
            342,
            51 + m.entries.len() as i32 * 25,
            m.entries.iter().enumerate().map(|(i, _)| Rect::new(18, 39 + i as i32 * 25, 306, 25)).collect(),
        ),
        _ => {
            // One shortcut column per popup, sized for both the CDE glyphs and
            // translated labels that need the host's fallback typeface.
            let (mut label, mut shortcut) = (40, 0);
            for e in &m.entries {
                let (name, hint) = e.parts();
                let font = if e.bold { fonts.bold } else { fonts.regular };
                label = label.max(FONT.measure_label(name)).max(font.measure_label(name) + font.overhang);
                if let Some(hint) = hint {
                    shortcut = shortcut.max(FONT.measure(hint)).max(font.measure(hint));
                }
            }
            let width = label + 50 + shortcut;
            let mut rects = vec![];
            let (mut x, mut y, mut height) = (3, 3, 3);
            let mut columns = vec![(x, width)];
            for e in &m.entries {
                let h = if e.kind == EntryKind::Separator { 6 } else { 22 };
                if y + h + 3 > max && y > 3 {
                    x += width + 2;
                    y = 3;
                    columns.push((x, width));
                }
                rects.push(Rect::new(x, y, width, h));
                y += h;
                height = height.max(y + 3);
            }
            MenuLayout { columns, shortcut_x: width - shortcut - 10, ..base(x + width + 3, height, rects) }
        }
    }
}
fn shell(f: &mut Framebuffer) {
    let r = Rect::new(0, 0, f.width, f.height);
    frame(f, r, true);
    bevel(f, r.inset(4, 4, 4, 4), BOTTOM, TOP);
    let inside = r.inset(5, 5, 5, 5);
    f.fill(inside, FACE);
    edge(f, inside, false);
}
fn style_manager(f: &mut Framebuffer, hover: Option<usize>) {
    shell(f);
    let tile = |f: &mut Framebuffer, r| {
        f.fill(r, ACTIVE);
        bevel(f, r, TOP, BOTTOM);
    };
    tile(f, Rect::new(5, 5, 19, 19));
    tile(f, Rect::new(24, 5, 581, 19));
    tile(f, Rect::new(605, 5, 19, 19));
    bevel(f, Rect::new(9, 12, 11, 4), TOP, BOTTOM);
    bevel(f, Rect::new(612, 12, 4, 4), TOP, BOTTOM);
    icon(f, 32, 265, 9);
    edge(f, Rect::new(5, 24, 619, 29), false);
    edge(f, Rect::new(5, 53, 619, 82), false);
    icon(f, 33, 22, 33);
    icon(f, 34, 581, 33);
    for (i, &(_, x, w)) in STYLE.iter().enumerate() {
        icon(f, 23 + i, x, 63);
        if i == hover.unwrap_or(0) {
            f.frame(Rect::new(x - 2, 57, w + 4, 74), ACTIVE, ACTIVE);
        }
    }
}
pub(crate) fn paint(f: &mut Framebuffer, _fonts: &Fonts, m: &Menu, l: &MenuLayout) {
    let r = Rect::new(0, 0, f.width, f.height);
    let font = &*FONT;
    let palette = m.presentation == Presentation::Palette;
    match m.presentation {
        Presentation::Drawer(id) => return drawer_paint(f, id, m, l),
        Presentation::StyleManager => return style_manager(f, m.hover),
        Presentation::Palette => {
            shell(f);
            let title = "Style Manager - Color";
            let header = Rect::new(5, 5, f.width - 10, 19);
            f.fill(header, ACTIVE);
            bevel(f, header, TOP, BOTTOM);
            font.draw(f, (r.w - font.measure(title)) / 2, 8, title, WHITE);
            edge(f, r.inset(16, 37, 16, 10), true);
            font.draw(f, 18, 24, "Palettes", BLACK);
        }
        _ => {
            f.fill(r, FACE);
            edge(f, r, false);
            edge(f, r.inset(1, 1, 1, 1), false);
        }
    }
    for (i, (e, &r)) in m.entries.iter().zip(&l.rects).enumerate() {
        if e.kind == EntryKind::Separator {
            edge(f, Rect::new(r.x + 2, r.y + 2, r.w - 4, 2), true);
            continue;
        }
        let on = m.hover == Some(i);
        let ink = if palette {
            let selected = on || m.hover.is_none() && e.mark.is_some();
            f.fill(r, if selected { BLACK } else { rgb(0xfff7e7) });
            let (era, style) = crate::theme::LOOKS[i];
            let c = crate::theme::bar_theme(era, crate::theme::Depth::TrueColor, style).colors;
            for (k, v) in
                [c.captions.map_or(c.menu_highlight, |v| v[0][0]), c.face, c.desktop, c.menu].into_iter().enumerate()
            {
                let box_ = Rect::new(r.right() - 89 + 21 * k as i32, r.y + 3, 19, 19);
                f.fill(box_, v);
                edge(f, box_, true);
            }
            if selected { WHITE } else { BLACK }
        } else {
            if on {
                edge(f, r, false);
            }
            if e.disabled { DARK } else { BLACK }
        };
        let mid = r.y + r.h / 2;
        if let Some(pic) = &e.icon {
            f.draw_icon(&pic.square(16), r.x + 2, mid - 8);
        }
        if !palette && e.mark.is_some() {
            edge(f, Rect::new(r.x + 5, mid - 5, 10, 10), true);
        }
        let (label, key) = e.label.split_once('\t').unwrap_or((&e.label, ""));
        let left = if palette { r.x + 5 } else { r.x + 21 };
        font.draw_label(f, (left, mid - font.height / 2), label, r.w - 24, ink, m.show_keys);
        if !key.is_empty() {
            font.draw(f, r.x + l.shortcut_x, mid - font.height / 2, key, ink);
        }
        if e.kind == EntryKind::Submenu {
            for n in 0..5 {
                f.vline(r.right() - 9 + n, mid - 4 + n, 9 - 2 * n, DARK);
                f.set(r.right() - 9 + n, mid - 4 + n, LIGHT);
            }
        }
    }
}
