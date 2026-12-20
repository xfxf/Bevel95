//! Painting for the optional native-window skin. All coordinates are local to
//! the client or caption being painted. Zero alpha leaves the application visible.
use crate::{
    aero_controls as aero, dialog,
    fb::{Framebuffer, Rect},
    luna, properties,
    text::Fonts,
    theme::{self, BarStyle, Theme},
    win31, window,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Caption { title: String, active: bool },
    Push { label: String, default: bool, focused: bool },
    Mark { radio: bool, checked: bool },
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface {
    pub rect: Rect,
    pub part: Part,
    pub pressed: bool,
    pub enabled: bool,
}

pub fn controls(style: BarStyle, t: Theme) -> Theme {
    match style {
        BarStyle::Xp => theme::WINXP_DIALOGS,
        BarStyle::Seven => theme::WIN7_DIALOGS,
        BarStyle::Vista => theme::VISTA_DIALOGS,
        _ => t,
    }
}

/// The actual non-client button cluster remains with Windows. In particular,
/// its bounds, enabled states, hover animation and snap menu need no emulation.
fn caption(style: BarStyle, t: &Theme, fonts: &Fonts, w: i32, title: &str, active: bool) -> Framebuffer {
    let mut f = Framebuffer::new(w, 56, t.colors.face);
    let title = fonts.bold.elide(title, w - 48);
    let h = match style {
        BarStyle::Win31 => {
            use win31::frame::*;
            let buttons = Buttons { minimize: false, maximize: false, maximized: false, pressed: None };
            let frame = Frame { kind: Kind::Sizable, title: &title, active, buttons, menu: false };
            paint(&mut f, Rect::new(0, 0, w, 56), &frame, &win31::DEFAULT, win31::system()).client.y
        }
        BarStyle::Xp => {
            let kind = luna::Kind::Fixed;
            let rec = luna::Record { kind, title, icon: None, active, buttons: vec![], size: (w, 56), menu_bar: None };
            luna::paint(&mut f, &rec, None, fonts.regular);
            kind.caption_h()
        }
        BarStyle::Vista | BarStyle::Seven => {
            let glass = aero::Glass {
                glass: Framebuffer::new(1, 1, 0),
                at: (0, 0),
                screen: (w, 56),
                basic: true,
                active,
                vista: style == BarStyle::Vista,
            };
            aero::frame_plain(&mut f, &glass, &title);
            glass.top()
        }
        _ => {
            window::paint_frame(
                &mut f,
                t,
                fonts,
                &window::Frame { era: t.era, title: &title, icon: None, active, buttons: &[] },
            );
            window::FRAME + window::CAPTION_H + 1
        }
    };
    f.height = h;
    f.pixels.truncate((h * w) as usize);
    f
}

impl Surface {
    fn render(&self, style: BarStyle, t: &Theme, fonts: &Fonts, dpi: i32) -> Framebuffer {
        let logical = |px: i32| (px * 96 + dpi / 2) / dpi;
        let (w, h) = (logical(self.rect.w).max(12), logical(self.rect.h).max(12));
        if let Part::Caption { title, active } = &self.part {
            return caption(style, t, fonts, w.max(96), title, *active);
        }
        let mut f = Framebuffer::new(w, h, 0);
        let r = Rect::new(0, 0, w, h);
        let pressed = self.pressed;
        let enabled = self.enabled;
        let c = &t.colors;
        match &self.part {
            Part::Push { label, default, focused } => {
                let font = if style == BarStyle::Win31 { win31::system() } else { fonts.regular };
                let label = if font.measure_label(label) > w - 6 {
                    font.elide(&crate::text::split_access_key(label).0, w - 6).replace('&', "&&")
                } else {
                    label.clone()
                };
                f.fill(r, c.face);
                if style == BarStyle::Win31 {
                    let st = win31::controls::ButtonState {
                        default: *default,
                        focused: *focused,
                        pressed,
                        disabled: !enabled,
                    };
                    win31::controls::push_button(&mut f, r, &label, st, &win31::DEFAULT, font);
                } else {
                    dialog::push_button(&mut f, t, font, r, &label, *default, pressed, *focused, enabled, false);
                }
            }
            Part::Mark { radio, checked } => {
                let mut mark = Framebuffer::new(13, 13, c.face);
                if style == BarStyle::Win31 {
                    let draw = if *radio { win31::controls::option_button } else { win31::controls::check_box };
                    draw(
                        &mut mark,
                        0,
                        0,
                        "",
                        win31::controls::Mark { checked: *checked, pressed },
                        false,
                        &win31::DEFAULT,
                        win31::system(),
                    );
                } else if *radio {
                    if !dialog::luna_option(&mut mark, c, 1, 0, *checked, pressed, enabled) {
                        for y in -6..=6 {
                            for x in -6..=6 {
                                let d = x * x + y * y;
                                let color = if d > 39 {
                                    c.face
                                } else if d > 24 {
                                    if x + y < 0 { c.shadow } else { c.highlight }
                                } else if *checked && d <= 5 {
                                    if enabled { c.text } else { c.shadow }
                                } else if pressed || !enabled {
                                    c.face
                                } else {
                                    c.window
                                };
                                mark.set(6 + x, 6 + y, color);
                            }
                        }
                    }
                } else {
                    properties::check_box(&mut mark, c, 0, 0, *checked, pressed, enabled);
                }
                return mark;
            }
            Part::Field => {
                let inside = dialog::well(&mut f, r, c);
                f.fill(inside, 0);
            }
            Part::Caption { .. } => unreachable!(),
        }
        f
    }
}

/// A window is composited only when its measured parts change. Map each painter's
/// own pixel grid onto the real native bounds, including on mixed DPI monitors.
pub fn paint(style: BarStyle, t: &Theme, fonts: &Fonts, size: (i32, i32), dpi: i32, parts: &[Surface]) -> Framebuffer {
    let mut dst = Framebuffer::new(size.0, size.1, 0);
    aero::dressed(style == BarStyle::Vista, || {
        for p in parts {
            let r = p.rect;
            if r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 || r.right() > dst.width || r.bottom() > dst.height {
                continue;
            }
            let src = p.render(style, t, fonts, dpi.clamp(96, 480));
            for y in 0..r.h {
                for x in 0..r.w {
                    dst.set(r.x + x, r.y + y, src.get(x * src.width / r.w, y * src.height / r.h));
                }
            }
        }
    });
    dst
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_skin_leaves_the_client_and_edit_text_clear_for_every_look() {
        for (era, style) in theme::ALL_LOOKS {
            let t = controls(style, *theme::bar_theme(era, theme::Depth::TrueColor, style));
            let fonts = Fonts {
                regular: &crate::text::stored(t.font_face, t.font_px, false).unwrap(),
                bold: &crate::text::stored(t.font_face, t.font_px, true).unwrap(),
            };
            let part = |rect, part| Surface { rect, part, enabled: true, pressed: false };
            let mut parts = vec![
                part(Rect::new(0, 0, 330, 36), Part::Caption { title: "Example".into(), active: true }),
                part(Rect::new(12, 55, 225, 30), Part::Field),
                part(Rect::new(12, 105, 90, 30), Part::Push { label: "&Apply".into(), default: true, focused: true }),
                part(Rect::new(120, 106, 16, 16), Part::Mark { radio: false, checked: true }),
                part(Rect::new(150, 106, 16, 16), Part::Mark { radio: true, checked: false }),
            ];
            let draw = |p: &[Surface]| paint(style, &t, &fonts, (400, 150), 120, p);
            let f = draw(&parts);
            assert_eq!(f.get(20, 66), 0);
            assert_eq!(f.get(370, 12), 0);
            assert_eq!(f.get(30, 90), 0);
            assert_ne!(f.get(110, 12), 0);
            assert_ne!(f.get(12, 66), 0);
            parts[2].pressed = true;
            assert_ne!(draw(&parts).pixels, f.pixels);
        }
    }
}
