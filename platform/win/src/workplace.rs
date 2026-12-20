//! Presentation Manager menus run in the normal popup host. Shell actions reuse the
//! bar's commands, desktop selection tickets and the Programs tree.
use crate::{
    bar::{self, with_app},
    desktop, popup, start_menu, window_list,
};
use bevel_core::{
    bar_menu::BarCommand as B,
    desktop::DesktopCommand as D,
    desktop_icons::Arrange,
    paint::{Mark, Menu, MenuEntry},
    theme::{self, Shell},
    warp::{Center, OBJECTS, TRAYS, Tool},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

#[derive(Clone, Debug)]
pub enum Command {
    Bar(B),
    Desktop(D, u32),
    Tool(Tool),
    Theme(usize),
    Tray(usize),
    Window(u64),
    Shortcut(String),
    Child(Panel),
    Programs,
    None,
}

#[derive(Default, Clone, Debug)]
pub struct Panel(Vec<(MenuEntry, Command)>);

impl Panel {
    pub fn menu(&self) -> Menu {
        Menu::new(self.0.iter().map(|(e, _)| e.clone()).collect())
    }
    pub fn command(&self, i: usize) -> Option<&Command> {
        self.0.get(i).map(|row| &row.1)
    }

    fn add(&mut self, label: &str, command: Command) {
        let mut entry = if matches!(command, Command::Child(_) | Command::Programs) {
            MenuEntry::submenu(label, None)
        } else {
            MenuEntry::item(label, None)
        };
        entry.disabled = matches!(command, Command::None);
        self.0.push((entry, command));
    }
    fn check(&mut self, yes: bool) {
        if yes && let Some((entry, _)) = self.0.last_mut() {
            entry.mark = Some(Mark::Check);
        }
    }
    fn sep(&mut self) {
        self.0.push((MenuEntry::separator(), Command::None));
    }
    fn bar(&mut self, name: &str, c: B) {
        self.add(name, Command::Bar(c));
    }
    fn desk(&mut self, name: &str, c: D) {
        self.add(name, Command::Desktop(c, 0));
    }
}

pub fn active() -> bool {
    with_app(|a| a.bar_style.shell() == Shell::Workplace).unwrap_or(false)
}

fn trays() -> Panel {
    let mut p = Panel::default();
    let tray = with_app(|a| a.center.tray).unwrap_or_default();
    for (i, (name, _)) in TRAYS.iter().enumerate() {
        p.add(name, Command::Tray(i));
        p.check(i == tray);
    }
    let mut custom = Panel::default();
    with_app(|a| {
        for link in &a.ql.shortcuts {
            let item = MenuEntry::item(&bevel_core::text::escape_access_keys(&link.name), link.icon.clone());
            custom.0.push((item, Command::Shortcut(link.path.display().to_string())));
        }
    });
    if !custom.0.is_empty() {
        custom.sep();
    }
    custom.bar("Open shortcuts folder...", B::QuickLaunchOpen);
    p.sep();
    p.add("My shortcuts", Command::Child(custom));
    p
}

fn settings() -> Panel {
    let mut p = Panel::default();
    let mut themes = Panel::default();
    let current = with_app(|a| (a.era, a.bar_style));
    for (i, &(era, style)) in theme::LOOKS.iter().enumerate() {
        themes.add(theme::look_title(era, style), Command::Theme(i));
        themes.check(current == Some((era, style)));
    }
    p.add("&Theme", Command::Child(themes));
    p.bar("&Settings...", B::Settings);
    p.bar("&About Bevel95...", B::About);
    p.sep();
    p.bar("Switch to &Windows\tCtrl+Win+T", B::SwitchToWindowsTaskbar);
    p.bar("E&xit Bevel95", B::Exit);
    p
}

fn windows() -> Panel {
    let mut p = Panel::default();
    p.bar("&Desktop", B::ShowDesktop);
    p.sep();
    with_app(|a| {
        for w in &a.windows {
            let entry = MenuEntry::item(&bevel_core::text::escape_access_keys(&w.title), a.window_icon(w.id));
            p.0.push((entry, Command::Window(w.id)));
        }
    });
    p
}

fn system() -> Panel {
    let mut p = Panel::default();
    p.bar("&Drives", B::MyComputer);
    p.bar("&Command prompts...", B::Run);
    p.bar("&System Setup...", B::Settings);
    p.bar("&Task Manager", B::TaskManager);
    p.bar("Date and &Time...", B::AdjustDateTime);
    p
}

fn launcher() -> Panel {
    let mut p = Panel::default();
    for &(s, label, t) in OBJECTS {
        let cmd = match t {
            Tool::Menu => Command::Child(system()),
            Tool::Programs => Command::Programs,
            _ => Command::Tool(t),
        };
        p.add(label, cmd);
        p.0.last_mut().unwrap().0.icon = Some(bevel_core::warp::object(s, false).square(16));
    }
    p.sep();
    p.add("&Window List", Command::Child(windows()));
    p.bar("&Find...", B::Find);
    p.bar("&Run...", B::Run);
    p.sep();
    p.add("&Bevel95", Command::Child(settings()));
    p.add("&Lockup now", Command::Tool(Tool::Lock));
    p.bar("Shut &down...", B::ShutDown);
    p
}

fn desktop_menu() -> Panel {
    let mut p = Panel::default();
    let mut as_menu = Panel::default();
    as_menu.add("Icon view", Command::Tool(Tool::OpenFolder));
    as_menu.bar("Tree view", B::Explorer);
    p.add("&Open as", Command::Child(as_menu));
    p.desk("&Properties...", D::Settings);
    p.add("&Help", Command::Tool(Tool::Help));
    p.sep();
    let clipboard = crate::file_ops::clipboard_has_files();
    for (label, c) in [("Paste...", D::Paste), ("Create shadow...", D::PasteShortcut)] {
        p.add(label, if clipboard { Command::Desktop(c, 0) } else { Command::None });
    }
    let mut create = Panel::default();
    create.desk("Folder", D::NewFolder);
    create.desk("Program...", D::NewShortcut);
    create.desk("Text file", D::NewTextDocument);
    p.add("Create &another", Command::Child(create));
    if bevel_winkit::undo::last().is_some() {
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
    arrange.check(desktop::auto_arrange());
    p.add("&Arrange", Command::Child(arrange));
    p.sep();
    p.add("&Lockup now", Command::Tool(Tool::Lock));
    p.bar("Shut &down...", B::ShutDown);
    p.add("System setup", Command::Child(system()));
    p.add("Pro&grams", Command::Programs);
    p.add("&Bevel95", Command::Child(settings()));
    p
}

pub fn context(hwnd: HWND, x: i32, y: i32, ticket: Option<u32>) {
    let mut p = Panel::default();
    if let Some(id) = ticket {
        let targets = desktop::targets_of(id);
        let kinds = targets.iter().map(|t| t.kind).collect::<Vec<_>>();
        if !targets.is_empty() && targets.iter().all(|t| OBJECTS.iter().any(|(s, _, _)| s.id() == t.id)) {
            p.add("&Open", Command::Desktop(D::Open, id));
            if targets.len() == 1 && targets[0].id == "::recycle-bin" && desktop::recycle_full() {
                p.add("Empty Shredder...", Command::Desktop(D::EmptyRecycleBin, id));
            }
            p.desk("&Properties...", D::Settings);
            p.add("&Help", Command::Tool(Tool::Help));
            return show(hwnd, p, x, y, false);
        }
        if kinds.is_empty() {
            return;
        }
        let offered = bevel_core::desktop::desktop_item_entries(&kinds);
        for (label, action) in [
            ("&Open", D::Open),
            ("Open as tree", D::Explore),
            ("&Properties...", D::ItemProperties),
            ("&Copy", D::Copy),
            ("Cu&t", D::Cut),
            ("Create &shadow", D::CreateShortcut),
            ("&Rename", D::Rename),
            ("&Delete...", D::Delete),
            ("Empty Shredder...", D::EmptyRecycleBin),
        ] {
            if offered.contains(&Some(action)) && (action != D::EmptyRecycleBin || desktop::recycle_full()) {
                p.add(label, Command::Desktop(action, id));
            }
        }
    } else {
        p = desktop_menu();
    }
    show(hwnd, p, x, y, false);
}

fn show(hwnd: HWND, p: Panel, x: i32, y: i32, start: bool) {
    if p.0.iter().any(|(_, c)| matches!(c, Command::Programs)) {
        let Some(shown) = with_app(|a| a.programs_shown) else { return };
        let mut programs = start_menu::programs(shown);
        programs.localize_start(start_menu::built_in_name);
        with_app(|a| a.start_programs = programs);
        crate::apps::refresh();
    }
    popup::panel(hwnd, p, x, y, start);
}

pub fn open(hwnd: HWND, t: Tool) {
    let (x, y) = with_app(|a| a.start_button_on_screen()).flatten().map_or((0, 32), |r| (r.x, r.bottom() + 3));
    launch(hwnd, t, x, y);
}

fn launch(hwnd: HWND, t: Tool, x: i32, y: i32) {
    use Tool::*;
    let command = match t {
        Menu => return show(hwnd, launcher(), x, y, true),
        Windows => return show(hwnd, windows(), x, y, false),
        Tray => return show(hwnd, trays(), x, y, false),
        Programs => {
            let Some(shown) = with_app(|a| a.programs_shown) else { return };
            let mut folder = start_menu::programs(shown);
            folder.localize_start(start_menu::built_in_name);
            let menu = folder.menu(Some(&bevel_core::icons::program_group(theme::Era::Win2000)), |i| {
                start_menu::file_icon(theme::Era::Win2000, &i.target)
            });
            with_app(|a| a.start_programs = folder);
            crate::apps::refresh();
            return popup::programs(hwnd, menu, x, y);
        }
        Lock => return crate::dialogs::lock(),
        Drives => B::MyComputer,
        Documents => B::MyDocuments,
        Clock => B::AdjustDateTime,
        Desktop => B::ShowDesktop,
        Shredder => return desktop::open_item("::recycle-bin".into()),
        Monitor => B::TaskManager,
        Settings => B::Settings,
        Find => B::Find,
        Shutdown => B::ShutDown,
        Network => return desktop::open_item("::my-network-places".into()),
        OpenFolder => {
            if let Some(dir) = crate::desktop_items::desktop_folder() {
                desktop::open_item(dir.display().to_string());
            }
            return;
        }
        _ => {
            let file = match t {
                Editor => "notepad.exe",
                Calculator => "calculator.exe",
                Web => "explorer-web.exe",
                Paint => "paint.exe",
                Mail => "mail.exe",
                Help => "help.exe",
                _ => return,
            };
            if let Some(path) = start_menu::own_program_target(file) {
                return window_list::launch(&path);
            }
            if t == Help {
                return bar::run_command(hwnd, B::About.code(), false);
            }
            B::Find
        }
    };
    bar::run_command(hwnd, command.code(), false);
}

pub fn object(hwnd: HWND, id: &str) -> bool {
    let Some((_, _, tool)) = OBJECTS.iter().find(|(s, _, _)| s.id() == id) else { return false };
    if !active() {
        return false;
    }
    open(hwnd, *tool);
    true
}

pub fn select(i: usize) {
    if i < TRAYS.len() {
        with_app(|a| a.center.tray = i);
        bar::repaint();
    }
}

pub fn pointer(hwnd: HWND, msg: u32, x: i32, y: i32) -> bool {
    let Some((hit, at, pressed, inside)) = with_app(|a| {
        if a.bar_style.shell() != Shell::Workplace {
            return None;
        }
        let s = a.bar_scale();
        let width = s.old_cover(a.monitor.right - a.monitor.left);
        let center = Center::new(width, a.tray_keys.len(), a.center.tray);
        let (x, y) = (s.old(x), s.old(y));
        let hit = center.hit(x, y);
        let at = a.on_screen(bevel_core::fb::Rect::new(x, 0, 1, 32));
        let inside = center.layout.tray.iter().any(|r| r.contains(x, y));
        Some((hit, at, a.center.pressed, inside))
    })
    .flatten() else {
        return false;
    };
    if inside && pressed.is_none() {
        return false;
    }
    match msg {
        WM_LBUTTONDOWN => {
            popup::close(false);
            with_app(|a| a.center.pressed = hit);
            // SAFETY: the bar owns the press until release or cancellation.
            if hit.is_some() {
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                }
            }
            bar::repaint();
        }
        WM_CAPTURECHANGED | WM_LBUTTONUP => {
            if pressed.is_none() {
                return false;
            }
            with_app(|a| a.center.pressed = None);
            if msg == WM_LBUTTONUP {
                // SAFETY: only our own mouse capture is released.
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
                if let Some(t) = hit.filter(|_| hit == pressed) {
                    launch(hwnd, t, at.x, at.bottom());
                }
            }
            bar::repaint();
        }
        WM_RBUTTONUP => {
            let mut p = Panel::default();
            if let Some(t) = hit {
                p.add("&Open", Command::Tool(t));
                p.sep();
            }
            p.add("&Trays", Command::Child(trays()));
            p.add("&Window List", Command::Child(windows()));
            p.bar("&Properties...", B::Properties);
            p.add("&Bevel95", Command::Child(settings()));
            show(hwnd, p, at.x, at.bottom(), false);
        }
        WM_RBUTTONDOWN => {}
        _ => return false,
    }
    true
}

pub fn state(mut state: bevel_core::warp::State) -> bevel_core::warp::State {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut info = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: initialized size and writable local structure.
    if unsafe { GlobalMemoryStatusEx(&mut info) } != 0 {
        state.memory_load = info.dwMemoryLoad;
    }
    state
}
