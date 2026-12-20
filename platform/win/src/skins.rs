//! One input-transparent, non-activating layered window immediately above each
//! compatible native frame. No subclassing, hooks or changes to another process.
//! The worker owns every HWND and pumps its own queue. Dropping it removes the
//! pictures, including on an early return or when Bevel leaves the desktop.
use crate::window_list;
use bevel_core::{
    fb::Rect,
    skins::{self, Part, Surface},
    text::Fonts,
    theme::{BarStyle, Theme},
};
use std::{
    collections::HashMap,
    ptr::{null, null_mut},
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_CAPTION_BUTTON_BOUNDS, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::ClientToScreen,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
};

type Look = (BarStyle, Theme);
struct Worker {
    look: Look,
    send: mpsc::Sender<Look>,
    thread: thread::JoinHandle<()>,
}
static WORKER: Mutex<Option<Worker>> = Mutex::new(None);

pub fn set(wanted: Option<Look>) {
    let Ok(mut slot) = WORKER.lock() else { return };
    let Some(look) = wanted else {
        // Disconnect without blocking the bar on another program's UI thread.
        slot.take();
        return;
    };
    if let Some(w) = slot.as_mut().filter(|w| !w.thread.is_finished()) {
        let (s, t) = w.look;
        if (s, t.era, t.depth, t.colors) != (look.0, look.1.era, look.1.depth, look.1.colors) {
            w.look = look;
            let _ = w.send.send(look);
        }
        return;
    }
    let (send, recv) = mpsc::channel();
    if let Ok(thread) = thread::Builder::new().name("Window skins".into()).spawn(move || run(look, recv)) {
        *slot = Some(Worker { look, send, thread });
    }
}

fn run(mut look: Look, recv: mpsc::Receiver<Look>) {
    let mut visible = HashMap::<usize, Layer>::new();
    loop {
        let (style, theme) = look;
        let t = skins::controls(style, theme);
        let regular = bevel_winkit::font::letters(t.font_face, t.font_px, false);
        let bold = bevel_winkit::font::letters(t.font_face, t.font_px, true);
        let fonts = Fonts { regular: &regular, bold: &bold };
        visible.clear();
        loop {
            // SAFETY: the queue and all layered windows belong to this thread.
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        return;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let mut next = HashMap::new();
            let mut remaining = 12_000_000;
            let started = Instant::now();
            for target in targets() {
                if next.len() >= 12 || started.elapsed() > Duration::from_millis(65) {
                    break;
                }
                let Some(scene) = capture(target, remaining) else {
                    continue;
                };
                let key = target as usize;
                let Some(mut layer) = visible.remove(&key).or_else(Layer::new) else {
                    continue;
                };
                remaining -= scene.width * scene.height;
                if layer.show(target, scene, style, &t, &fonts) {
                    next.insert(key, layer);
                }
            }
            visible = next;
            match recv.recv_timeout(Duration::from_millis(65)) {
                Ok(new) => {
                    look = new;
                    break;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

fn targets() -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: EnumWindows is synchronous. Only query visible external
        // windows. Never ask a window on the bar thread to process a message.
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0
                && pid != std::process::id()
                && IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION
                && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32
                    & (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST)
                    == 0
            {
                let list = &mut *(data as *mut Vec<HWND>);
                list.push(hwnd);
                return i32::from(list.len() < 64);
            }
        }
        1
    }
    let mut list = vec![];
    // SAFETY: the vector stays live through the callback.
    unsafe {
        EnumWindows(Some(collect), (&mut list as *mut Vec<HWND>) as isize);
    }
    list
}

#[derive(PartialEq, Eq)]
struct Scene {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    dpi: i32,
    parts: Vec<Surface>,
}

fn bounds(hwnd: HWND, attr: i32) -> Option<RECT> {
    let mut r = RECT::default();
    // SAFETY: both requested DWM attributes return a RECT.
    let hr =
        unsafe { DwmGetWindowAttribute(hwnd, attr as u32, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32) };
    (hr == 0 && r.right > r.left && r.bottom > r.top).then_some(r)
}

fn capture(hwnd: HWND, remaining: i32) -> Option<Scene> {
    let class = window_list::class_name(hwnd);
    if window_list::is_cloaked(hwnd)
        || class.starts_with("Chrome_")
        || class.starts_with("Bevel")
        || matches!(
            class.as_str(),
            "ApplicationFrameWindow" | "CabinetWClass" | "MozillaWindowClass" | "Progman" | "WorkerW"
        )
    {
        return None;
    }
    let r = bounds(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS)?;
    let buttons = bounds(hwnd, DWMWA_CAPTION_BUTTON_BOUNDS)?;
    let mut outer = RECT::default();
    let mut client = POINT::default();
    let mut affinity = 0;
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: queries only. Every out-buffer is a local of the required size.
    let (active, dpi) = unsafe {
        if GetWindowRect(hwnd, &mut outer) == 0
            || ClientToScreen(hwnd, &mut client) == 0
            || (GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity != 0)
        {
            return None;
        }
        if GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, null_mut()), &mut info) != 0
            && info.flags & GUI_INMOVESIZE != 0
        {
            return None;
        }
        (GetForegroundWindow() == hwnd, (GetDpiForWindow(hwnd) as i32).clamp(96, 480))
    };
    let width = r.right - r.left;
    let cap_w = outer.left + buttons.left - r.left;
    let cap_h = outer.top + buttons.bottom - r.top;
    // Owner-drawn and extended-client frames frequently report a native
    // caption style too. Never cover any part of their client area.
    if width > 8192
        || cap_w < 96
        || cap_w >= width
        || cap_h < 15
        || cap_h > 100 * dpi / 96
        || client.y < r.top + cap_h
        || cap_h >= r.bottom - r.top
    {
        return None;
    }
    let mut title = [0u16; 512];
    // SAFETY: bounded caption buffer. User32 supplies other processes' window titles.
    let len = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
    if len <= 0 {
        return None;
    }
    let part = Part::Caption { title: String::from_utf16_lossy(&title[..len as usize]), active };
    let mut parts = vec![Surface { rect: Rect::new(0, 0, cap_w, cap_h), part, enabled: true, pressed: false }];
    let mut height = cap_h;
    if width * height > remaining {
        return None;
    }
    // A direct child with its own standard class and bounds only. Descending
    // into scrollable panes could paint through the parent's clipping region.
    let started = Instant::now();
    // SAFETY: traversal uses window handles only, no borrowed process memory.
    let mut child = unsafe { GetWindow(hwnd, GW_CHILD) };
    for _ in 0..96 {
        if child.is_null() || started.elapsed() > Duration::from_millis(25) {
            break;
        }
        if let Some(p) = control(child, hwnd, r, client, dpi) {
            let bottom = height.max(p.rect.bottom());
            if bottom <= 4320 && width * bottom <= remaining && width * bottom <= 4_500_000 {
                height = bottom;
                parts.push(p);
            }
        }
        // SAFETY: an invalid or destroyed child ends the traversal.
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
    Some(Scene { left: r.left, top: r.top, width, height, dpi, parts })
}

fn control(hwnd: HWND, parent: HWND, frame: RECT, client: POINT, dpi: i32) -> Option<Surface> {
    let mut bounds = RECT::default();
    // SAFETY: standard HWND queries, valid local RECT for the output.
    let (style, ex, enabled) = unsafe {
        if GetParent(hwnd) != parent || IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut bounds) == 0 {
            return None;
        }
        (GetWindowLongW(hwnd, GWL_STYLE), GetWindowLongW(hwnd, GWL_EXSTYLE) as u32, IsWindowEnabled(hwnd) != 0)
    };
    if bounds.left < client.x
        || bounds.top < client.y
        || bounds.right > frame.right
        || bounds.bottom > frame.bottom
        || ex & (WS_EX_LAYOUTRTL | WS_EX_TRANSPARENT) != 0
    {
        return None;
    }
    let mut rect = Rect::new(
        bounds.left - frame.left,
        bounds.top - frame.top,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
    );
    if rect.w < 12 || rect.h < 12 {
        return None;
    }
    let class = window_list::class_name(hwnd);
    if matches!(class.as_str(), "Edit" | "ListBox") && ex & WS_EX_CLIENTEDGE != 0 {
        return Some(Surface { rect, part: Part::Field, enabled, pressed: false });
    }
    if class != "Button" || style & (BS_BITMAP | BS_ICON | BS_MULTILINE | BS_PUSHLIKE | BS_LEFTTEXT) != 0 {
        return None;
    }
    let kind = style & BS_TYPEMASK;
    let ask = |msg, w, l| {
        let mut out = 0usize;
        // SAFETY: only standard button queries. WM_GETTEXT is given a local
        // UTF-16 buffer and its capacity. User32 marshals it between processes.
        let ok = unsafe { SendMessageTimeoutW(hwnd, msg, w, l, SMTO_ABORTIFHUNG | SMTO_BLOCK, 8, &mut out) };
        (ok != 0).then_some(out as u32)
    };
    let state = ask(BM_GETSTATE, 0, 0)?;
    let part = match kind {
        BS_PUSHBUTTON | BS_DEFPUSHBUTTON if rect.h < 96 * dpi / 96 && rect.w < 640 * dpi / 96 => {
            let mut text = [0u16; 256];
            let len = ask(WM_GETTEXT, text.len(), text.as_mut_ptr() as isize)? as usize;
            if len == 0 || len >= text.len() - 1 {
                return None;
            }
            Part::Push {
                label: String::from_utf16_lossy(&text[..len]),
                default: kind == BS_DEFPUSHBUTTON,
                focused: state & BST_FOCUS != 0,
            }
        }
        BS_CHECKBOX | BS_AUTOCHECKBOX | BS_RADIOBUTTON | BS_AUTORADIOBUTTON => {
            let side = (13 * dpi + 48) / 96;
            if side > rect.h || side > rect.w {
                return None;
            }
            rect = Rect::new(rect.x, rect.y + (rect.h - side) / 2, side, side);
            Part::Mark { radio: matches!(kind, BS_RADIOBUTTON | BS_AUTORADIOBUTTON), checked: state & 1 != 0 }
        }
        _ => return None,
    };
    Some(Surface { rect, part, pressed: state & BST_PUSHED != 0, enabled })
}

struct Layer {
    hwnd: HWND,
    last: Option<Scene>,
}
impl Layer {
    fn new() -> Option<Self> {
        let ex = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
        // SAFETY: built-in static class, top-level popup, initially hidden,
        // no owner or child ID. This thread destroys the window on Drop.
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                windows_sys::w!("Static"),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        (!hwnd.is_null()).then_some(Self { hwnd, last: None })
    }
    fn show(&mut self, target: HWND, scene: Scene, style: BarStyle, t: &Theme, fonts: &Fonts) -> bool {
        if self.last.as_ref() != Some(&scene) {
            let size = (scene.width, scene.height);
            let fb = skins::paint(style, t, fonts, size, scene.dpi, &scene.parts);
            if !crate::layered::present_pixels(
                self.hwnd,
                Rect::new(scene.left, scene.top, scene.width, scene.height),
                &fb.pixels,
                255,
            ) {
                return false;
            }
            self.last = Some(scene);
        }
        // SAFETY: move only our window. If the target went away or was
        // minimized while we painted, discard this layer. Never go topmost.
        unsafe {
            if IsWindowVisible(target) == 0 || IsIconic(target) != 0 {
                return false;
            }
            let prev = GetWindow(target, GW_HWNDPREV);
            if prev == self.hwnd && IsWindowVisible(self.hwnd) != 0 {
                return true;
            }
            let after =
                if prev.is_null() || prev == self.hwnd || GetWindowLongW(prev, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
                {
                    HWND_TOP
                } else {
                    prev
                };
            SetWindowPos(
                self.hwnd,
                after,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            ) != 0
        }
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: this is the thread that created this window.
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // The child process owns a real, non-activating offscreen Win32 window.
    // No third-party windows need to be skinned during this test.
    #[test]
    #[ignore = "requires a desktop session with DWM"]
    fn native_fixture() {
        if std::env::var_os("BEVEL_SKIN_FIXTURE").is_none() {
            return;
        }
        // SAFETY: test-owned windows with a standard procedure, local class
        // registration and a bounded message pump on their creating thread.
        unsafe {
            let class = windows_sys::w!("SkinFixture");
            let h = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                lpszClassName: class,
                hInstance: h,
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let root = CreateWindowExW(
                0,
                class,
                windows_sys::w!("Skin fixture"),
                WS_OVERLAPPEDWINDOW,
                -12000,
                -12000,
                520,
                280,
                null_mut(),
                null_mut(),
                h,
                null(),
            );
            assert!(!root.is_null());
            for (i, kind) in [BS_PUSHBUTTON, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON].into_iter().enumerate() {
                let child = CreateWindowExW(
                    0,
                    windows_sys::w!("Button"),
                    windows_sys::w!("Apply"),
                    WS_VISIBLE | WS_CHILD | kind as u32,
                    20,
                    12 + i as i32 * 36,
                    105,
                    25,
                    root,
                    null_mut(),
                    h,
                    null(),
                );
                assert!(!child.is_null());
            }
            let field = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                windows_sys::w!("Edit"),
                null(),
                WS_VISIBLE | WS_CHILD,
                20,
                140,
                185,
                25,
                root,
                null_mut(),
                h,
                null(),
            );
            assert!(!field.is_null());
            ShowWindow(root, SW_SHOWNOACTIVATE);
            let start = Instant::now();
            while IsWindow(root) != 0 && start.elapsed() < Duration::from_secs(8) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                thread::sleep(Duration::from_millis(1));
            }
            DestroyWindow(root);
        }
    }

    #[test]
    #[ignore = "requires a desktop session with DWM"]
    fn external_skin_tracks_real_widgets_without_taking_input() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "skins::tests::native_fixture"])
            .env("BEVEL_SKIN_FIXTURE", "1")
            .spawn()
            .unwrap();
        let start = Instant::now();
        let (target, scene) = loop {
            let fixture = targets().into_iter().find(|&h| {
                let mut pid = 0;
                // SAFETY: a local process id and a window from enumeration.
                unsafe {
                    GetWindowThreadProcessId(h, &mut pid);
                }
                pid == child.id() && window_list::class_name(h) == "SkinFixture"
            });
            if let Some(target) = fixture
                && let Some(scene) = capture(target, 2_000_000)
                && scene.parts.len() == 5
            {
                break (target, scene);
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "external fixture {fixture:?}, expected caption and four controls"
            );
            thread::sleep(Duration::from_millis(40));
        };
        let t = bevel_core::warp::THEME;
        let fonts = Fonts {
            regular: &bevel_winkit::font::letters(t.font_face, t.font_px, false),
            bold: &bevel_winkit::font::letters(t.font_face, t.font_px, true),
        };
        let mut layer = Layer::new().unwrap();
        let hwnd = layer.hwnd;
        let push = scene.parts.iter().find(|p| matches!(p.part, Part::Push { .. })).unwrap().rect;
        let point = POINT { x: scene.left + push.x + 10, y: scene.top + push.y + 10 };
        assert!(layer.show(target, scene, t.bar_style, &t, &fonts));
        // SAFETY: read-only checks of the fixture and a close message to the
        // specific test window started by this test.
        unsafe {
            assert_eq!(GetWindow(target, GW_HWNDPREV), hwnd);
            assert_ne!(IsWindowVisible(hwnd), 0);
            assert_eq!(window_list::class_name(WindowFromPoint(point)), "Button");
            drop(layer);
            assert_eq!(IsWindow(hwnd), 0);
            assert_ne!(IsWindow(target), 0);
            PostMessageW(target, WM_CLOSE, 0, 0);
        }
        assert!(child.wait().unwrap().success());
    }
}
