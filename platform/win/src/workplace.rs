//! Presentation Manager menus run in the normal popup host. Shell actions reuse the
//! bar's commands, desktop selection tickets and the Programs tree.
use crate::{
    bar::{self, with_app},
    desktop, popup, start_menu, window_list,
};
use bevel_core::warp::trays::{Edit, Pin, Preferences};
use bevel_core::{
    bar_menu::BarCommand as B,
    desktop::DesktopCommand as D,
    paint::MenuEntry,
    theme::{self, Shell},
    warp::{Center, OBJECTS, Tool},
};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

fn schemes() -> Panel {
    menu::schemes(with_app(|a| (a.era, a.bar_style)).unwrap_or((theme::Era::Win2000, theme::BarStyle::Warp4)))
}

pub use bevel_core::warp::menu::{self, Command, Panel, launcher};
pub fn active() -> bool {
    with_app(|a| a.bar_style.shell() == Shell::Workplace).unwrap_or(false)
}

fn trays() -> Panel {
    let tray = with_app(|a| a.center.prefs.selected).unwrap_or_default();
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
    menu::trays(tray, custom)
}

fn settings() -> Panel {
    let mut p = Panel::default();
    p.add("Scheme &Palette", Command::Child(schemes()));
    p.bar("&Settings...", B::Settings);
    p.bar("&About Bevel95...", B::About);
    p.sep();
    p.bar("Switch to &Windows\tCtrl+Win+T", B::SwitchToWindowsTaskbar);
    p.bar("E&xit Bevel95", B::Exit);
    p
}

pub(crate) fn windows() -> Panel {
    let mut p = Panel::default();

    with_app(|a| {
        for w in &a.windows {
            let entry = MenuEntry::item(&bevel_core::text::escape_access_keys(&w.title), a.window_icon(w.id));
            p.0.push((entry, Command::Window(w.id)));
        }
    });
    p.bar("&Desktop", B::ShowDesktop);
    p
}

pub fn context(hwnd: HWND, x: i32, y: i32, ticket: Option<u32>) {
    let mut p = Panel::default();
    if let Some(id) = ticket {
        let targets = desktop::targets_of(id);
        let kinds = targets.iter().map(|t| t.kind).collect::<Vec<_>>();
        if !targets.is_empty() && targets.iter().all(|t| OBJECTS.iter().any(|(s, _, _)| s.id() == t.id)) {
            p = menu::object(id, targets.len() == 1 && targets[0].id == "::recycle-bin" && desktop::recycle_full());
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
        p = menu::desktop_menu(
            crate::file_ops::clipboard_has_files(),
            bevel_winkit::undo::last().is_some(),
            desktop::auto_arrange(),
            settings(),
        );
    }
    if ticket.is_none() {
        p.add("Scheme &Palette", Command::Child(schemes()));
    } else if let Some(ticket) = ticket {
        let pins = desktop::targets_of(ticket).into_iter().filter_map(|t| Pin::file(t.id)).collect::<Vec<_>>();
        if !pins.is_empty() {
            p.add("Add to WarpCenter", Command::Edit(Edit::Add(pins, usize::MAX)));
        }
    }
    show(hwnd, p, x, y, false);
}

pub(crate) fn show(hwnd: HWND, p: Panel, x: i32, y: i32, start: bool) {
    fn needs_programs(p: &Panel) -> bool {
        p.0.iter().any(|(_, c)| match c {
            Command::Programs => true,
            Command::Child(child) => needs_programs(child),
            _ => false,
        })
    }
    if needs_programs(&p) {
        let Some(shown) = with_app(|a| a.programs_shown) else { return };
        let mut programs = start_menu::programs(shown);
        programs.localize_start(start_menu::built_in_name);
        with_app(|a| a.start_programs = programs);
        crate::apps::refresh();
    }
    popup::panel(hwnd, p, x, y, start);
}

pub fn open(hwnd: HWND, t: Tool) {
    let (x, y) = with_app(|a| a.start_button_on_screen()).flatten().map_or((0, 22), |r| (r.x, r.bottom()));
    launch(hwnd, t, x, y);
}

pub(crate) fn launch(hwnd: HWND, t: Tool, x: i32, y: i32) {
    use Tool::*;
    let command = match t {
        Slot(i) => {
            let Some(pin) = with_app(|a| a.center.pins().get(i).cloned()).flatten() else { return };
            return match pin {
                Pin::Builtin(t) => launch(hwnd, t, x, y),
                Pin::File(path) => window_list::launch(&path),
            };
        }
        More => {
            if let Some(p) = with_app(|a| menu::pin_list(&a.center)) {
                show(hwnd, p, x, y, false);
            }
            return;
        }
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
                Web | Navigator => "explorer-web.exe",
                Paint => "paint.exe",
                Mail => "mail.exe",
                Help | Information => "bevel-help.exe",
                _ => return,
            };
            if let Some(path) = start_menu::own_program_target(file) {
                return window_list::launch(&path);
            }
            if matches!(t, Help | Information) {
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
    change(Edit::Select(i));
}

pub fn pointer(hwnd: HWND, msg: u32, x: i32, y: i32) -> bool {
    let Some((hit, at, pressed, inside)) = with_app(|a| {
        if a.bar_style.shell() != Shell::Workplace {
            return None;
        }
        let s = a.bar_scale();
        let width = s.old_cover(a.monitor.right - a.monitor.left);
        let center = Center::new(width, a.tray_keys.len(), a.groups.len(), &a.center.prefs);
        let (x, y) = (s.old(x), s.old(y));
        let hit = center.hit(x, y);
        let at = a.on_screen(bevel_core::fb::Rect::new(
            center.tools.iter().find(|(_, r)| r.contains(x, y)).map_or(x, |(_, r)| r.x - 1),
            0,
            1,
            22,
        ));
        let inside = a.layout.as_ref().is_some_and(|l| l.tray.iter().chain(&l.tasks).any(|r| r.contains(x, y)))
            || a.task_pressed();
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
                if let (Some(Tool::Slot(from)), Some(Tool::Slot(to))) = (pressed, hit)
                    && from != to
                {
                    change(Edit::Move(from, to));
                } else if let Some(t) = hit.filter(|_| hit == pressed) {
                    launch(hwnd, t, at.x, at.bottom());
                }
            }
            bar::repaint();
        }
        WM_RBUTTONUP => {
            let Some(mut p) = with_app(|a| menu::configure(&a.center, hit)) else {
                return false;
            };
            p.add("&Trays", Command::Child(trays()));
            p.add("&Window List", Command::Child(windows()));
            p.add("Scheme &Palette", Command::Child(schemes()));
            p.bar("&Properties...", B::Settings);
            p.add("&Bevel95", Command::Child(settings()));
            show(hwnd, p, at.x, at.bottom(), false);
        }
        WM_RBUTTONDOWN => {}
        _ => return false,
    }
    true
}

pub fn disk() -> Option<bevel_core::warp::Disk> {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeInformationW};
    let drive = std::env::var("SystemDrive").ok()?.chars().next()?;
    if !drive.is_ascii_alphabetic() {
        return None;
    }
    let root = [drive as u16, 58, 92, 0];
    let (mut free, mut total, mut fs) = (0, 0, [0u16; 32]);
    // SAFETY: local root is nul terminated, output sizes match the buffers.
    unsafe {
        if GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) == 0 {
            return None;
        }
        GetVolumeInformationW(
            root.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        );
    }
    Some(bevel_core::warp::Disk {
        drive,
        filesystem: std::array::from_fn(|i| fs[i] as u8),
        free_mb: free >> 20,
        total_mb: total >> 20,
    })
}

fn path() -> std::path::PathBuf {
    crate::log::data_dir().join("warpcenter.txt")
}

// The bar owns the configuration. File dialogs and shell icon resolution run
// away from that thread and never hold its application borrow.
enum Ready {
    File(usize, String),
    Drawer(usize, String),
    Pictures(Vec<(String, bevel_core::fb::Icon)>),
}
static READY: Mutex<Vec<Ready>> = Mutex::new(Vec::new());

fn request_icons(state: &bevel_core::warp::State) {
    let paths = state
        .pins()
        .iter()
        .filter_map(|pin| match pin {
            Pin::File(path) if !state.pictures.contains_key(path) => Some(path.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    if paths.is_empty() {
        return;
    }
    let _ = bevel_winkit::worker::spawn("WarpCenter icons", move || {
        let icons = paths
            .into_iter()
            .filter_map(|p| start_menu::file_icon(theme::Era::Win2000, &p).map(|icon| (p, icon)))
            .collect();
        if let Ok(mut q) = READY.lock() {
            q.push(Ready::Pictures(icons));
        }
    });
}

pub fn start(bar: HWND) {
    bevel_winkit::dragdrop::init();
    bevel_winkit::dragdrop::register(bar, drop_on_bar);
    let loaded = bevel_winkit::state_file::load_at_most(&path(), 16 * 1024 * 1024);
    if let Some(p) = loaded.text().as_deref().and_then(Preferences::decode) {
        with_app(|a| {
            a.center.prefs = Arc::new(p);
            request_icons(&a.center);
        });
        bar::repaint();
    }
}

pub fn browse() {
    browse_file(None);
}
pub fn browse_drawer(id: usize) {
    browse_file(Some(id));
}
fn browse_file(drawer: Option<usize>) {
    let Some((tray, over)) = with_app(|a| (a.center.prefs.selected, a.monitor)) else {
        return;
    };
    let _ = bevel_winkit::worker::spawn("WarpCenter file", move || {
        let ask = bevel_winkit::file_window::Ask {
            title: if drawer.is_some() { "Install Icon" } else { "Add to WarpCenter" }.into(),
            kinds: vec![("Programs and shortcuts".into(), "*.exe;*.lnk".into()), ("All files".into(), "*.*".into())],
            name: String::new(),
            extension: None,
            folder: None,
            over,
        };
        if let Some(path) = bevel_winkit::file_window::open(&ask)
            && let Ok(mut q) = READY.lock()
        {
            q.push(match drawer {
                Some(id) => Ready::Drawer(id, path),
                None => Ready::File(tray, path),
            });
        }
    });
}

pub fn poll() {
    let batch = READY.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for msg in batch {
        match msg {
            Ready::Drawer(id, path) => crate::front_panel::install(id, path),
            Ready::File(i, path) => {
                if let Some(pin) = Pin::file(path) {
                    update(|p| {
                        let old = p.selected;
                        p.selected = i;
                        let changed = p.apply(Edit::Add(vec![pin], usize::MAX));
                        p.selected = old;
                        changed
                    });
                }
            }
            Ready::Pictures(icons) => {
                with_app(|a| {
                    let pics = Arc::make_mut(&mut a.center.pictures);
                    pics.extend(icons);
                });
                bar::repaint();
            }
        }
    }
}

pub fn change(edit: Edit) -> bool {
    update(|p| p.apply(edit))
}

fn update(f: impl FnOnce(&mut Preferences) -> bool) -> bool {
    let Some(mut p) = with_app(|a| a.center.prefs.as_ref().clone()) else {
        return false;
    };
    if !f(&mut p) {
        return false;
    }
    if let Err(e) = bevel_winkit::state_file::save(&path(), &p.encode()) {
        crate::log::log(&format!("WarpCenter could not save tray settings ({e})"));
        return false;
    }
    with_app(|a| {
        a.center.prefs = Arc::new(p);
        a.center.pressed = None;
        let pins = &a.center.prefs.pins;
        Arc::make_mut(&mut a.center.pictures)
            .retain(|path, _| pins.iter().flatten().any(|pin| matches!(pin,Pin::File(s) if s==path)));
        request_icons(&a.center);
    });
    bar::repaint();
    true
}

fn drop_on_bar(
    _: HWND,
    phase: bevel_winkit::dragdrop::Phase,
    over: &bevel_winkit::dragdrop::Over,
) -> Option<bevel_core::drag::Effect> {
    use bevel_core::drag::Effect;
    use bevel_winkit::dragdrop::Phase;
    if !active() || phase == Phase::Leave || !over.offers().link {
        return None;
    }
    let slot = with_app(|a| {
        let scale = a.bar_scale();
        let layout = a.layout.as_ref()?;
        let (x, y) = (scale.old(over.x), scale.old(over.y));
        if !layout.well.contains(x, y) || layout.tray.iter().chain(&layout.tasks).any(|r| r.contains(x, y)) {
            return None;
        }
        let mut pos = 0;
        for (tool, r) in Center::new(
            scale.old_cover(a.monitor.right - a.monitor.left),
            a.tray_keys.len(),
            a.groups.len(),
            &a.center.prefs,
        )
        .tools
        {
            if matches!(tool, Tool::Slot(_)) && x >= r.x + r.w / 2 {
                pos += 1;
            }
        }
        Some(pos)
    })
    .flatten()?;
    if phase == Phase::Drop {
        let pins = over.files.iter().cloned().filter_map(Pin::file).collect();
        if !change(Edit::Add(pins, slot)) {
            return None;
        }
    }
    Some(Effect::Link)
}
