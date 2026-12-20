//! CDE host. Switching a workspace parks its visible task windows. Never hide
//! a window or take it out of Alt+Tab. Restore only windows parked by us.
use crate::{
    bar::{self, with_app},
    window_list, workplace,
};
use bevel_core::{
    bar_menu::BarCommand as B,
    cde::{
        self, Control, State,
        menu::{self, Action},
    },
    panel::Tool,
    theme::Shell,
};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::{FILETIME, HWND},
    UI::WindowsAndMessaging::*,
};

pub fn active() -> bool {
    with_app(|a| a.bar_style.shell() == Shell::Cde).unwrap_or(false)
}
fn path() -> std::path::PathBuf {
    crate::log::data_dir().join("front-panel.txt")
}
// The order and installed links are keyed by the original control, so moving
// an icon moves its entire drawer. Only the bar thread writes the file.
thread_local! {
    static LINKS:RefCell<[Vec<String>;10]>=RefCell::new(Default::default());
}
fn links(id: usize) -> Vec<String> {
    LINKS.with(|list| list.borrow()[id].clone())
}
pub fn start() {
    if let Some(text) = bevel_winkit::state_file::load_at_most(&path(), 1024 * 1024).text() {
        let mut lines = text.lines();
        if let Some(order) = lines.next() {
            with_app(|a| a.cde.restore(order));
        }
        for line in lines {
            if let Some((id, file)) = line.split_once(' ')
                && let Ok(id @ 0..10) = id.parse::<usize>()
                && std::path::Path::new(file).is_absolute()
            {
                LINKS.with(|list| list.borrow_mut()[id].push(file.to_owned()));
            }
        }
    }
}
fn save(next: State, changes: Option<(usize, Vec<String>)>) {
    let mut paths = LINKS.with(|list| list.borrow().clone());
    if let Some((id, items)) = changes {
        paths[id] = items;
    }
    let mut data = next.save();
    for (id, files) in paths.iter().enumerate() {
        for file in files {
            data.push_str(&format!("\n{id} {file}"));
        }
    }
    if let Err(e) = bevel_winkit::state_file::save(&path(), &data) {
        crate::log::log(&format!("Could not save Front Panel ({e})"));
        return;
    }
    LINKS.with(|list| list.replace(paths));
    with_app(|a| a.cde.order = next.order);
    bar::repaint();
}
pub fn install(id: usize, file: String) {
    let mut list = links(id);
    if std::path::Path::new(&file).is_absolute() && !list.contains(&file) {
        list.push(file);
        save(state(), Some((id, list)));
    }
}
fn customize(p: &mut bevel_core::panel::Panel, id: usize, remove: bool) {
    use bevel_core::{
        panel::{Command, Panel},
        text::escape_access_keys,
    };
    let mut extra = Panel::default();
    for (index, file) in links(id).into_iter().enumerate() {
        let label =
            escape_access_keys(std::path::Path::new(&file).file_stem().and_then(|s| s.to_str()).unwrap_or(&file));
        let cmd = if remove { Command::Front(Action::Remove(id, index)) } else { Command::Shortcut(file) };
        extra.add(&label, cmd);
    }
    if extra.0.is_empty() {
        return;
    }
    if remove {
        p.add("Remove Icon", Command::Child(extra));
    } else if extra.0.len() + p.0.len() > 8 {
        p.add("More...", Command::Child(extra));
    } else {
        p.0.extend(extra.0);
    }
}
type Identity = (usize, u32);
thread_local! {
 static PARKED:RefCell<[Vec<Identity>;4]>=RefCell::new(Default::default());
 static TIMES:RefCell<(u64,u64)>=const{RefCell::new((0,0))};
}
fn identity(hwnd: HWND) -> Identity {
    let mut pid = 0;
    // SAFETY: Windows checks the handle, pid points to a local value.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    (hwnd as usize, pid)
}
fn restore(ws: usize) {
    let old = PARKED.with(|p| std::mem::take(&mut p.borrow_mut()[ws]));
    for id in old.into_iter().rev() {
        let h = id.0 as HWND;
        if id.1 != 0 && identity(h) == id && window_list::is_minimized(h) {
            // SAFETY: post to a surviving window only. The owning thread changes its state.
            unsafe {
                ShowWindowAsync(h, SW_RESTORE);
            }
        }
    }
}
pub fn leave() {
    for i in 0..4 {
        restore(i);
    }
    with_app(|a| {
        a.cde.space = 0;
        a.cde.pressed = None;
    });
}
fn switch(from: usize, to: usize) {
    if from == to {
        return;
    }
    let windows = window_list::taskbar_windows()
        .into_iter()
        .filter(|&h| !window_list::is_minimized(h))
        .map(identity)
        .collect::<Vec<_>>();
    PARKED.with(|p| {
        let mut p = p.borrow_mut();
        // A window restored manually has moved to the current workspace.
        for group in p.iter_mut() {
            group.retain(|id| !windows.contains(id));
        }
        p[from] = windows.clone();
    });
    for (h, _) in windows {
        window_list::minimize(h as HWND);
    }
    restore(to);
    with_app(|a| a.cde.space = to);
    bar::repaint();
}
fn meters() -> [i32; 2] {
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    // SAFETY: three writable FILETIMEs.
    let cpu = if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
        let now = (ticks(idle), ticks(kernel) + ticks(user));
        let (idle, total) = TIMES.with(|t| t.replace(now));
        let delta = now.1.saturating_sub(total).max(1);
        (37 * delta.saturating_sub(now.0.saturating_sub(idle)) / delta) as i32
    } else {
        0
    };
    let disk = workplace::disk().map_or(0, |d| (37 * d.total_mb.saturating_sub(d.free_mb) / d.total_mb.max(1)) as i32);
    [cpu, disk]
}
pub fn update(app: &mut bar::App, refresh: bool) {
    let t = crate::datetime_window::to_systemtime(bar::clock_now(app.clock_offset));
    let m = app.monitor;
    app.cde.top = app.bar_scale().old_cover(m.bottom - m.top) - cde::HEIGHT;
    let s = &mut app.cde;
    (s.hour, s.minute, s.day, s.month) = (t.wHour, t.wMinute, t.wDay, t.wMonth);
    if refresh {
        s.meters = meters();
    }
}
fn state() -> State {
    with_app(|a| a.cde).unwrap_or_default()
}
fn origin() -> (i32, i32) {
    with_app(|a| (a.monitor.left + 8, a.bar_top_on_screen())).unwrap_or_default()
}
pub fn workspace(hwnd: HWND, x: i32, y: i32, start: bool) {
    workplace::show(hwnd, menu::workspace(workplace::windows(), state().space), x, y, start);
}
pub fn open(hwnd: HWND) {
    let (x, y) = origin();
    workspace(hwnd, x, y, true);
}
pub fn execute(hwnd: HWND, action: Action) {
    let (x, y) = origin();
    run(hwnd, action, x, y);
}
fn run(hwnd: HWND, action: Action, x: i32, y: i32) {
    let show = |p| workplace::show(hwnd, p, x, y, false);
    let tool = |t| workplace::launch(hwnd, t, x, y);
    let cmd = |c: B| bar::run_command(hwnd, c.code(), false);
    let s = state();
    match action {
        Action::Manager => show(menu::manager()),
        Action::Palette | Action::Style(0) => show(menu::palette()),
        Action::Style(i) => {
            let uri = match i {
                1 => "ms-settings:fonts",
                2 => "ms-settings:personalization-background",
                3 => "ms-settings:easeofaccess-keyboard",
                4 => "ms-settings:mousetouchpad",
                5 => "ms-settings:sound",
                6 => "ms-settings:display",
                7 => "ms-settings:multitasking",
                _ => "ms-settings:startupapps",
            };
            window_list::launch(uri);
        }
        Action::Reset | Action::Move(..) => {
            let mut next = s;
            if let Action::Move(a, b) = action {
                next.order.swap(a, b);
            } else {
                next.order = State::default().order;
            }
            save(next, None);
        }
        Action::Install(id) => workplace::browse_drawer(id),
        Action::Remove(id, index) => {
            let mut files = links(id);
            if index < files.len() {
                files.remove(index);
                save(s, Some((id, files)));
            }
        }
        Action::Bookmarks => window_list::launch("shell:Favorites"),
        Action::Search => window_list::launch("https://www.google.com/"),
        Action::Terminal => window_list::launch("cmd.exe"),
        Action::Press(t) => match t {
            Control::Space(i) => switch(s.space, i),
            Control::Lock => crate::dialogs::lock(),
            Control::Exit => crate::dialogs::open(bevel_core::dialog::DialogKind::LogOff),
            Control::Activity => cmd(B::Run),
            Control::Windows => show(workplace::windows()),
            Control::Minimize => {
                with_app(|a| a.cde.collapsed = !a.cde.collapsed);
                bar::repaint();
            }
            Control::Drawer(i) => {
                let mut p = menu::drawer(&s, i);
                customize(&mut p, s.order[i], false);
                show(p);
            }
            Control::Launcher(i) => match s.order[i] {
                0 => tool(Tool::Web),
                1 => cmd(B::AdjustDateTime),
                2 => {
                    if let Some(home) = std::env::var_os("USERPROFILE") {
                        window_list::launch(&home.to_string_lossy());
                    } else {
                        cmd(B::Explorer);
                    }
                }
                3 => tool(Tool::Editor),
                4 => tool(Tool::Mail),
                5 => window_list::launch("ms-settings:printers"),
                6 => show(menu::manager()),
                7 => cmd(B::TaskManager),
                8 => tool(Tool::Help),
                _ => tool(Tool::Shredder),
            },
        },
    }
}
pub fn pointer(hwnd: HWND, msg: u32, x: i32, y: i32) -> bool {
    let Some((s, hit, at)) = with_app(|a| {
        if a.bar_style.shell() != Shell::Cde {
            return None;
        }
        let scale = a.bar_scale();
        let hit = cde::hit(scale.old_cover(a.monitor.right - a.monitor.left), &a.cde, scale.old(x), scale.old(y));
        Some((a.cde, hit, (a.monitor.left + x, a.bar_top_on_screen() + y)))
    })
    .flatten() else {
        return false;
    };
    match msg {
        WM_LBUTTONDOWN => {
            crate::popup::close(false);
            with_app(|a| a.cde.pressed = hit);
            // SAFETY: press and release are both handled on this window's thread.
            if hit.is_some() {
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                }
            }
            bar::repaint();
        }
        WM_CAPTURECHANGED | WM_LBUTTONUP => {
            if s.pressed.is_none() {
                return false;
            }
            with_app(|a| a.cde.pressed = None);
            if msg == WM_LBUTTONUP {
                // SAFETY: release our own press before showing another window.
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
                if let Some(c) = hit.filter(|_| hit == s.pressed) {
                    run(hwnd, Action::Press(c), at.0, at.1);
                }
            }
            bar::repaint();
        }
        WM_RBUTTONUP => {
            let mut p = menu::context(&s, hit, workplace::windows());
            if let Some(Control::Drawer(i) | Control::Launcher(i)) = hit {
                customize(&mut p, s.order[i], true);
            }
            workplace::show(hwnd, p, at.0, at.1, false);
        }
        WM_RBUTTONDOWN => {}
        _ => return false,
    }
    true
}
