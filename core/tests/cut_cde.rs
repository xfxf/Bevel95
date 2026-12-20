//! Rebuild the indexed sprites and small lettering from the CDE captures.
//! Run with cargo test -p bevel-core --test cut_cde -- --ignored
use bevel_core::{
    fb::{Framebuffer, Rect},
    theme::rgb,
};
use std::{fs::File, io::BufReader};
include!("read_png.inc");

use std::{fs, path::Path};

fn cut(src: &Framebuffer, r: Rect) -> Framebuffer {
    let mut dst = Framebuffer::new(r.w, r.h, 0);
    for y in 0..r.h {
        for x in 0..r.w {
            dst.set(x, y, src.get(x + r.x, y + r.y));
        }
    }
    dst
}

#[test]
#[ignore = "requires GUIdebook Solaris 9 captures"]
fn extract() {
    let get = |name: &str| {
        read_png(
            &std::env::var_os("BEVEL95_REFS")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../private/reference/refs"))
                .join(format!("cde/{name}.png")),
        )
    };
    let desktop = get("desktop");
    let p = cut(&desktop, Rect::new(40, 682, 953, 86));
    let alt = get("apps");
    let style = get("menu");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../art/assets/cde");
    fs::create_dir_all(&out).unwrap();
    let mut sprites = vec![cut(&desktop, Rect::new(0, 0, 113, 88))];
    // Isolate the hands. Use the second clock to reveal the surface underneath.
    let mut globe = cut(&p, Rect::new(31, 26, 48, 48));
    let mut hands = [Framebuffer::new(48, 48, 0), Framebuffer::new(48, 48, 0)];
    for y in 0..48 {
        for x in 0..48 {
            let color = globe.get(x, y);
            if color == rgb(0xff0000) || color == rgb(0xffffff) {
                hands[usize::from(y >= 24)].set(x, y, color);
                let under = alt.get(x + 31, y + 26);
                globe.set(x, y, if under == rgb(0xff0000) || under == rgb(0xffffff) { rgb(0x0013ff) } else { under });
            }
        }
    }
    sprites.push(globe);
    sprites.extend(hands);
    let mut page = cut(&p, Rect::new(95, 27, 36, 45));
    page.fill(Rect::new(8, 9, 20, 26), rgb(0xbdbdbd));
    sprites.push(page);
    for (x, y, w, h) in [
        (104, 36, 16, 13),
        (105, 52, 7, 10), // calendar lettering
        (150, 26, 43, 47),
        (206, 27, 46, 46),
        (263, 38, 48, 31),
        (646, 40, 42, 28),
        (699, 26, 48, 48),
        (758, 64, 48, 11),
        (821, 35, 40, 35),
        (888, 35, 23, 34),
        (323, 13, 15, 18),
        (611, 10, 24, 24),
        (611, 54, 24, 17),
        (360, 21, 26, 11),
        (489, 21, 28, 11),
        (360, 54, 39, 12),
        (490, 55, 30, 11),
        (49, 9, 12, 6),
    ] {
        sprites.push(cut(&p, Rect::new(x, y, w, h)));
    }
    // The nine Style Manager tools, with their original legends.
    for (x, w) in [(11, 52), (73, 54), (135, 72), (217, 74), (297, 54), (355, 62), (421, 56), (487, 59), (551, 69)] {
        sprites.push(cut(&style, Rect::new(x, 63, w, 65)));
    }
    sprites.push(cut(&style, Rect::new(265, 9, 99, 13)));
    for (x, w) in [(22, 26), (581, 33)] {
        sprites.push(cut(&style, Rect::new(x, 33, w, 14)));
    }
    let full = get("full");
    for (x, y) in [
        (73, 502),
        (74, 554),
        (74, 599),
        (74, 644),
        (192, 333),
        (192, 377),
        (192, 421),
        (740, 271),
        (448, 273),
        (594, 273),
        (594, 210),
        (742, 208),
        (306, 158),
    ] {
        sprites.push(cut(&full, Rect::new(x, y, 32, 32)));
    }
    use bevel_core::text::{Font, Glyph};
    use std::collections::BTreeMap;
    let mut glyphs = BTreeMap::new();
    // Connected column spans of the foreground, ignoring the one-pixel relief.
    // Bearings and advances measured from repeated pairs across the samples.
    for (name, x, y, right, ink, label) in [
        ("full", 109, 512, 200, 0xffffff, "Install Icon"),
        ("full", 142, 478, 204, 0xffffff, "Links"),
        ("full", 110, 564, 212, 0xffffff, "Web Browser"),
        ("full", 110, 609, 258, 0xffffff, "Personal Bookmarks"),
        ("full", 110, 654, 229, 0xffffff, "Find Web Page"),
        ("full", 229, 343, 322, 0xffffff, "Home Folder"),
        ("open", 18, 39, 205, 0, "Enter path or folder name:"),
        ("logout", 41, 82, 417, 0, "Application updates you have not saved may be lost."),
        ("logout", 43, 127, 402, 0, "upon your next login. For more detail, select Help."),
        ("menu", 265, 9, 364, 0xffffff, "Style Manager"),
        ("backdrop", 85, 9, 260, 0xffffff, "Style Manager - Color"),
        ("open", 223, 9, 404, 0xffffff, "Text Editor - Open a File"),
        ("editor", 202, 9, 381, 0xffffff, "Text Editor - (UNTITLED)"),
    ] {
        let source = get(name);
        let mut cursor = x;
        let inked = |u| (0..13).any(|v| source.get(u, y + v) == rgb(ink));
        for ch in label.chars().filter(|&c| c != ' ') {
            while cursor < right && !inked(cursor) {
                cursor += 1;
            }
            let start = cursor;
            while cursor < right && inked(cursor) {
                cursor += 1;
            }
            assert!(cursor > start, "{label}: {ch}");
            let ink_w = cursor - start;
            let advance = match ch {
                ' ' | ',' | '.' | ':' => 4,
                'I' | 'i' | 'l' => 5,
                's' | 'f' => 6,
                't' | 'r' | '(' | ')' => 7,
                'D' | 'P' | 'T' | 'o' | 'a' | 'k' | '-' => 9,
                'C' | 'A' | 'U' | 'N' => 10,
                'O' | 'H' | 'w' => 11,
                'M' => 12,
                'm' | 'W' => 13,
                _ => 8,
            };
            let ink_x = if "BDEFHILPikl r".contains(ch) {
                2
            } else if "f,".contains(ch) {
                0
            } else {
                1
            };
            let mut bits = vec![];
            for j in 0..13 {
                for i in start..cursor {
                    bits.push(source.get(i, y + j) == rgb(ink));
                }
            }
            glyphs.entry(ch).or_insert(Glyph { ch, advance, ink_x, ink_w, ink: bits });
        }
    }
    glyphs.insert(' ', Glyph { ch: ' ', advance: 4, ink_x: 0, ink_w: 0, ink: vec![] });
    for g in bevel_core::text::stored("MS Sans Serif", 11, false).unwrap().glyphs().iter().filter(|g| g.ch.is_ascii()) {
        let mut g = g.clone();
        g.ink.resize((13 * g.ink_w) as usize, false);
        glyphs.entry(g.ch).or_insert(g);
    }
    let font = Font::new("CDE".into(), false, 13, 11, glyphs.into_values().collect()).unwrap();
    fs::write(out.join("cde.font"), font.to_text()).unwrap();
    let mut palette = vec![0u32];
    let mut data = vec![0u8; 1024];
    for sprite in sprites {
        data.extend((sprite.width as u16).to_le_bytes());
        data.extend((sprite.height as u16).to_le_bytes());
        for p in sprite.pixels {
            if !palette.contains(&p) {
                palette.push(p);
            }
            data.push(u8::try_from(palette.iter().position(|&v| v == p).unwrap()).unwrap());
        }
    }
    for (i, v) in palette.into_iter().enumerate() {
        data[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
    fs::write(out.join("front.idx"), data).unwrap();
}
