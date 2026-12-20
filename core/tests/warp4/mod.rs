//! Shared reference and regression scenes. All rendering goes through the shell.
use bevel_core::{
    desktop_icons::Desktop,
    fb::{Framebuffer, Rect},
    paint::{self, Bar, Menu, MenuStyle},
    text::Fonts,
    theme::Shell,
    warp::{self, Disk, State, THEME, Tool},
};
pub fn strip(fonts: &Fonts, width: i32, tray: usize, pressed: Option<Tool>, clock: &str) -> Framebuffer {
    let disk = Disk { drive: 'C', filesystem: *b"HPFS\0\0\0\0", free_mb: 304, total_mb: 780 };
    let bar = Bar {
        clock: clock.into(),
        center: State {
            prefs: std::sync::Arc::new(warp::trays::Preferences { selected: tray, ..Default::default() }),
            pressed,
            disk: Some(disk),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut f = Framebuffer::new(width, THEME.bar.height, 0);
    paint::paint_bar(&mut f, &THEME, fonts, &bar);
    f
}
pub fn desktop(fonts: &Fonts, w: i32, h: i32, selected: Option<usize>) -> Framebuffer {
    let area = Rect::new(0, 22, w, h - 22);
    let mut desk = Desktop::new(THEME.era, area);
    desk.set_shell(THEME.era, Shell::Workplace);
    desk.set_background(Some(std::sync::Arc::new(warp::ground(w, h))));
    desk.select_only(selected);
    desk.active = true;
    let mut image = Framebuffer::new(w, h, 0);
    desk.paint(&mut image, &THEME, fonts, area);
    image.blit(&strip(fonts, w, 0, None, "12:06:48 PM"), 0, 0);
    image
}
pub fn popup(fonts: &Fonts, mut menu: Menu, hover: Option<usize>) -> Framebuffer {
    menu.hover = hover;
    let style = MenuStyle::Popup;
    let layout = paint::layout_menu(&THEME, fonts, &menu, style, 460);
    let mut f = Framebuffer::new(layout.width, layout.height, 0);
    paint::paint_menu(&mut f, &THEME, fonts, &menu, style, &layout);
    f
}
pub fn apps(fonts: &Fonts) -> Framebuffer {
    let m = popup(fonts, warp::menu::launcher().menu(), Some(7));
    let mut f = Framebuffer::new(640, 22 + m.height, 0xffffffff);
    f.blit(&strip(fonts, 640, 0, None, "12:06:09 PM"), 0, 0);
    f.blit(&m, 0, 22);
    f
}

pub fn frame(fonts: &Fonts, active: bool, pressed: bool) -> Framebuffer {
    use bevel_core::window::{self, ButtonLook, Frame, TitleButton};
    let mut f = Framebuffer::new(298, 122, 0);
    let button = TitleButton::Close;
    let rect = window::title_button_rect(f.width, button);
    window::paint_frame(
        &mut f,
        &THEME,
        fonts,
        &Frame {
            era: THEME.era,
            title: "OS/2 WarpCenter",
            icon: None,
            active,
            buttons: &[ButtonLook { button, rect, enabled: true, pressed }],
        },
    );
    f
}
