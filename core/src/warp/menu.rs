//! Shared Workplace Shell panel definitions, layout, painting and action mapping.
use super::*;
use crate::{
    bar_menu::BarCommand as B,
    desktop::DesktopCommand as D,
    desktop_icons::Arrange,
    paint::{EntryKind, Mark, Menu, MenuEntry, MenuLayout},
};
#[derive(Clone, Debug)]
pub enum Command {
    Bar(B),
    Desktop(D, u32),
    Tool(Tool),
    Theme(usize),
    Edit(trays::Edit),
    Browse,
    Tray(usize),
    Window(u64),
    Shortcut(String),
    Child(Panel),
    Programs,
    None,
}

#[derive(Default, Clone, Debug)]
pub struct Panel(pub Vec<(MenuEntry, Command)>);

impl Panel {
    pub fn menu(&self) -> Menu {
        Menu { workplace: true, ..Menu::new(self.0.iter().map(|(e, _)| e.clone()).collect()) }
    }
    pub fn command(&self, i: usize) -> Option<&Command> {
        self.0.get(i).map(|row| &row.1)
    }

    pub fn add(&mut self, label: &str, command: Command) {
        let mut entry = if matches!(command, Command::Child(_) | Command::Programs) {
            MenuEntry::submenu(label, None)
        } else {
            MenuEntry::item(label, None)
        };
        entry.disabled = matches!(command, Command::None);
        self.0.push((entry, command));
    }
    pub fn check(&mut self, yes: bool) {
        if yes && let Some((entry, _)) = self.0.last_mut() {
            entry.mark = Some(Mark::Check);
        }
    }
    pub fn sep(&mut self) {
        self.0.push((MenuEntry::separator(), Command::None));
    }
    pub fn bar(&mut self, name: &str, c: B) {
        self.add(name, Command::Bar(c));
    }
    pub fn desk(&mut self, name: &str, c: D) {
        self.add(name, Command::Desktop(c, 0));
    }
}

pub fn system() -> Panel {
    let mut p = Panel::default();
    p.bar("&Drives", B::MyComputer);
    p.bar("&Command prompts...", B::Run);
    p.bar("&System Setup...", B::Settings);
    p.bar("&Task Manager", B::TaskManager);
    p.bar("Date and &Time...", B::AdjustDateTime);
    p
}

pub fn launcher() -> Panel {
    let mut p = Panel::default();
    for (i, &(_, label, t)) in OBJECTS.iter().enumerate() {
        if i == 5 {
            p.sep();
        }
        let cmd = match t {
            Tool::Menu => Command::Child(system()),
            Tool::Programs => Command::Programs,
            Tool::Help | Tool::Network | Tool::Web => {
                let mut group = Panel::default();
                group.add(&format!("Open {label}"), Command::Tool(t));
                match t {
                    Tool::Network => group.bar("Drives", B::MyComputer),
                    Tool::Web => group.add("Mail", Command::Tool(Tool::Mail)),
                    _ => group.bar("About Bevel95...", B::About),
                }
                Command::Child(group)
            }
            _ => Command::Tool(t),
        };
        p.add(label, cmd);
        p.0.last_mut().unwrap().0.icon = Some(SPRITES[3 + i * 3].clone());
    }
    p
}
pub fn object(id: u32, empty: bool) -> Panel {
    let mut p = Panel::default();
    p.add("&Open", Command::Desktop(D::Open, id));
    if empty {
        p.add("Empty Shredder...", Command::Desktop(D::EmptyRecycleBin, id));
    }
    p.desk("&Properties...", D::Settings);
    p.add("&Help", Command::Tool(Tool::Help));
    p
}
pub fn trays(tray: usize, custom: Panel) -> Panel {
    let mut p = Panel::default();

    for (i, (name, _)) in TRAYS.iter().enumerate() {
        p.add(name, Command::Tray(i));
        p.check(i == tray);
    }
    p.sep();
    p.add("My shortcuts", Command::Child(custom));
    p
}

pub fn desktop_menu(clipboard: bool, undo: bool, auto: bool, settings: Panel) -> Panel {
    let mut p = Panel::default();
    let mut as_menu = Panel::default();
    as_menu.add("Icon view", Command::Tool(Tool::OpenFolder));
    as_menu.bar("Tree view", B::Explorer);
    p.add("&Open as", Command::Child(as_menu));
    p.desk("&Properties...", D::Settings);
    p.add("&Help", Command::Tool(Tool::Help));
    p.sep();

    for (label, c) in [("Paste...", D::Paste), ("Create shadow...", D::PasteShortcut)] {
        p.add(label, if clipboard { Command::Desktop(c, 0) } else { Command::None });
    }
    let mut create = Panel::default();
    create.desk("Folder", D::NewFolder);
    create.desk("Program...", D::NewShortcut);
    create.desk("Text file", D::NewTextDocument);
    p.add("Create &another", Command::Child(create));
    if undo {
        p.desk("&Undo", D::Undo);
    }
    p.sep();
    p.bar("&Find...", B::Find);
    let mut view = Panel::default();
    view.desk("Refresh now", D::Refresh);
    view.desk("Windows desktop", D::SwitchToWindowsDesktop);
    p.add("&View", Command::Child(view));
    let mut sort = Panel::default();
    for (name, by) in
        [("Name", Arrange::Name), ("Type", Arrange::Type), ("Size", Arrange::Size), ("Last write date", Arrange::Date)]
    {
        sort.desk(name, D::Arrange(by));
    }
    p.add("S&ort", Command::Child(sort));
    let mut arrange = Panel::default();
    arrange.desk("Line up", D::LineUp);
    arrange.desk("Always arrange", D::AutoArrange);
    arrange.check(auto);
    p.add("&Arrange", Command::Child(arrange));
    p.sep();
    p.add("&Lockup now", Command::Tool(Tool::Lock));
    p.bar("Shut &down...", B::ShutDown);
    p.add("System setup", Command::Child(system()));
    p.add("Pro&grams", Command::Programs);
    p.add("&Bevel95", Command::Child(settings));
    p
}

fn letters<'a>(fonts: &'a Fonts, menu: &Menu, e: &MenuEntry) -> &'a Font {
    if e.bold {
        fonts.bold
    } else if menu.workplace && e.label.is_ascii() {
        &SMALL
    } else {
        fonts.regular
    }
}

pub(crate) fn layout(fonts: &Fonts, menu: &Menu, max_height: i32) -> MenuLayout {
    let mut item_w = 32;
    let mut shortcut = 0;
    for e in &menu.entries {
        let (title, key) = e.label.split_once('\t').unwrap_or((&e.label, ""));
        let font = letters(fonts, menu, e);
        let width = font.measure_label(title) + font.overhang + if e.kind == EntryKind::Submenu { 12 } else { 0 };
        item_w = item_w.max(width + 28);
        shortcut = shortcut.max(font.measure(key));
    }
    if shortcut > 0 {
        item_w += shortcut + 16;
    }
    let (mut x, mut y, mut height) = (1, 3, 3);
    let mut columns = vec![(x, item_w)];
    let mut rects = vec![];
    for _ in &menu.entries {
        if y + 22 > max_height && y > 3 {
            x += item_w + 2;
            y = 3;
            columns.push((x, item_w));
        }
        rects.push(Rect::new(x, y, item_w - 1, 20));
        y += 20;
        height = height.max(y + 2);
    }
    MenuLayout {
        width: x + item_w + 1,
        height,
        frame: 1,
        columns,
        rects,
        lines: vec![],
        scroll: None,
        shortcut_x: item_w - shortcut - 5,
    }
}

pub(crate) fn paint(f: &mut Framebuffer, fonts: &Fonts, menu: &Menu, layout: &MenuLayout) {
    let outer = Rect::new(0, 0, f.width, f.height);
    f.fill(outer, FACE);
    raised(f, outer, false);
    f.set(0, f.height - 1, WHITE);
    for &(x, _) in layout.columns.iter().skip(1) {
        f.vline(x - 2, 2, f.height - 4, GRAY);
        f.vline(x - 1, 2, f.height - 4, WHITE);
    }
    for (i, (e, &r)) in menu.entries.iter().zip(&layout.rects).enumerate() {
        if e.kind == EntryKind::Separator {
            f.hline(r.x + 3, r.y + 8, r.w - 5, GRAY);
            f.hline(r.x + 3, r.y + 9, r.w - 5, WHITE);
            continue;
        }
        let on = menu.hover == Some(i);
        if on {
            f.fill(r, BLUE);
        }
        let ink = if e.disabled {
            GRAY
        } else if on {
            WHITE
        } else {
            BLACK
        };
        if let Some(icon) = &e.icon {
            f.draw_icon(&icon.square(16), r.x + 1, r.y + 2);
        }
        if e.mark.is_some() {
            for x in 0i32..9 {
                f.vline(r.x + 5 + x, r.y + 11 - (x - 3).abs(), 3, ink);
            }
        }
        let (title, key) = e.label.split_once('\t').unwrap_or((&e.label, ""));
        let font = letters(fonts, menu, e);
        // Allow for the tabular figures' trailing bearing.
        if !std::ptr::eq(font, &*SMALL) {
            font.draw_label(f, (r.x + 24, r.y + (20 - font.height) / 2), title, r.w - 25, ink, menu.show_keys);
        } else {
            let mut x = r.x + 24;
            for word in title.split(' ') {
                x += SMALL.draw_label(f, (x, r.y + 3), word, (r.right() - x).max(0), ink, menu.show_keys);
                x += SMALL.measure(" ") + i32::from(word.ends_with(|c: char| c.is_ascii_digit()));
            }
        }
        if !key.is_empty() {
            font.draw(f, r.x + layout.shortcut_x, r.y + 3, key, ink);
        }
        if e.kind == EntryKind::Submenu {
            for (j, w) in [2, 4, 6, 7, 6, 4, 2].into_iter().enumerate() {
                f.hline(r.right() - 8, r.y + 6 + j as i32, w, ink);
            }
        }
    }
}

/// Popup entries and glyphs are shared between the actual panel and golden scenes.
pub fn pin_list(state: &State) -> Panel {
    let mut panel = Panel::default();
    for (i, pin) in state.pins().iter().enumerate() {
        let name = crate::text::escape_access_keys(pin.label());
        panel.0.push((MenuEntry::item(&name, Some(state.picture(pin))), Command::Tool(Tool::Slot(i))));
    }
    panel
}

pub fn button_options(p: &Preferences) -> Panel {
    use trays::Edit::*;
    let mut panel = Panel::default();
    for (mode, label) in trays::MODES {
        panel.add(label, Command::Edit(Buttons(mode)));
        panel.check(mode == p.buttons);
    }
    panel.sep();
    panel.add("Small icons", Command::Edit(SmallIcons));
    panel.check(p.small_icons);
    let mut widths = Panel::default();
    for (w, label) in [(80, "Narrow"), (130, "Normal"), (200, "Wide")] {
        widths.add(label, Command::Edit(Width(w)));
        widths.check(p.width == w);
    }
    panel.add("Button width", Command::Child(widths));
    panel
}

pub fn configure(state: &State, hit: Option<Tool>) -> Panel {
    use trays::Edit;
    let p = &state.prefs;
    let mut panel = Panel::default();
    if let Some(t) = hit {
        panel.add("&Open", Command::Tool(t));
        match t {
            Tool::Slot(i) => {
                if i > 0 {
                    panel.add("Move left", Command::Edit(Edit::Move(i, i - 1)));
                }
                if i + 1 < state.pins().len() {
                    panel.add("Move right", Command::Edit(Edit::Move(i, i + 1)));
                }
                panel.add("&Remove from tray", Command::Edit(Edit::Remove(i)));
            }
            _ if trays::WIDGETS.iter().any(|w| w.0 == t) => panel.add("&Remove widget", Command::Edit(Edit::Toggle(t))),
            _ => {}
        }
        panel.sep();
    }
    let mut add = Panel::default();
    add.add("&Program or file...", Command::Browse);
    add.sep();
    for &(t, name) in trays::BUILTINS {
        let pin = Pin::Builtin(t);
        let action = if state.pins().contains(&pin) {
            Command::None
        } else {
            Command::Edit(Edit::Add(vec![pin.clone()], usize::MAX))
        };
        add.0.push((
            MenuEntry { disabled: matches!(action, Command::None), ..MenuEntry::item(name, Some(state.picture(&pin))) },
            action,
        ));
    }
    panel.add("&Add to tray", Command::Child(add));
    if !state.pins().is_empty() {
        panel.add("Tray &contents", Command::Child(pin_list(state)));
    }
    panel.add("Restore this tray", Command::Edit(Edit::ResetTray));
    panel.sep();
    let mut widgets = Panel::default();
    for &(t, name) in trays::WIDGETS {
        widgets.add(name, Command::Edit(Edit::Toggle(t)));
        widgets.check(!p.hidden.contains(&t));
    }
    widgets.sep();
    widgets.add("Restore widgets", Command::Edit(Edit::ResetWidgets));
    panel.add("Wi&dgets", Command::Child(widgets));
    panel.add("Window list &buttons", Command::Child(button_options(p)));
    panel
}

/// The Scheme Palette presents each scheme using its own face and title colours.
pub fn schemes(current: (crate::theme::Era, BarStyle)) -> Panel {
    let mut p = Panel::default();
    for (i, &(era, style)) in crate::theme::LOOKS.iter().enumerate() {
        let t = crate::theme::bar_theme(era, crate::theme::Depth::TrueColor, style);
        let mut swatch = Framebuffer::new(16, 16, t.colors.desktop);
        let r = Rect::new(2, 2, 12, 12);
        swatch.fill(r, t.colors.face);
        raised(&mut swatch, r, false);
        swatch.fill(Rect::new(4, 4, 8, 3), t.colors.captions.map_or(t.colors.menu_highlight, |v| v[0][0]));
        if (era, style) == current {
            swatch.frame(Rect::new(0, 0, 16, 16), BLACK, BLACK);
        }
        let label = crate::theme::look_title(era, style);
        let name = if (era, style) == current { format!("{label} (current)") } else { label.to_owned() };
        let icon = Icon { width: 16, height: 16, pixels: swatch.pixels };
        p.0.push((MenuEntry::item(&name, Some(icon)), Command::Theme(i)));
    }
    p
}
