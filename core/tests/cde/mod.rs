use bevel_core::{
    cde::{self, State, THEME},
    fb::Framebuffer,
    paint::{self, Bar, MenuStyle},
    panel::Panel,
    text::Fonts,
};
pub fn strip(fonts: &Fonts, width: i32, s: State) -> Framebuffer {
    let mut f = Framebuffer::new(width, cde::HEIGHT, 0);
    paint::paint_bar(&mut f, &THEME, fonts, &Bar { front: s, ..Default::default() });
    f
}
pub fn sample() -> State {
    State { top: 682, hour: 11, minute: 23, month: 7, day: 22, meters: [37, 27], ..Default::default() }
}
pub fn desktop(fonts: &Fonts) -> Framebuffer {
    let mut f = cde::ground(1024, 768, 0);
    f.blit(&strip(fonts, 1024, sample()), 0, 682);
    f
}
pub fn popup(fonts: &Fonts, p: &Panel, hover: Option<usize>) -> Framebuffer {
    let mut m = p.menu();
    m.hover = hover;
    let l = paint::layout_menu(&THEME, fonts, &m, MenuStyle::Popup, 680);
    let mut f = Framebuffer::new(l.width, l.height, 0);
    paint::paint_menu(&mut f, &THEME, fonts, &m, MenuStyle::Popup, &l);
    f
}
