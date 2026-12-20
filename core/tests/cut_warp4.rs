//! Rebuild the indexed sprites and small lettering from the 640×480 English captures.
//! Run with cargo test -p bevel-core --test cut_warp4 -- --ignored
use bevel_core::{
    fb::{Framebuffer, Rect},
    theme::rgb,
};
use std::{fs::File, io::BufReader};
include!("read_png.inc");
use bevel_core::text::{Font, Glyph};
use std::{collections::BTreeMap, fs, path::Path};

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
#[ignore = "requires GUIdebook Warp 4 captures"]
fn extract() {
    let get = |name: &str| {
        read_png(
            &std::env::var_os("BEVEL95_REFS")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../private/reference/refs"))
                .join(format!("warp4/{name}.png")),
        )
    };
    let (d, a, s, setup) = (get("desktop"), get("apps"), get("shutdown"), get("setup"));
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../art/assets/warp4");
    fs::create_dir_all(&out).unwrap();
    let mut paper = d.clone();
    let mut sprites = vec![];
    // A strip of neighbouring paper replaces only the pixels hidden by an object.
    for y in 0..22 {
        for x in 0..640 {
            paper.set(x, y, d.get(x, y + 22));
        }
    }
    for y in 245..264 {
        for x in 311..322 {
            if matches!(d.get(x, y) & 0xffffff, 0 | 0xffffff) {
                paper.set(x, y, d.get(x + 1, y - 13));
            }
        }
    }
    for (i, (x, y, l, t, w, h)) in [
        (51, 153, 26, 190, 82, 14),
        (51, 229, 39, 266, 55, 14),
        (51, 66, 35, 103, 63, 14),
        (51, 306, 44, 343, 46, 14),
        (51, 383, 37, 420, 60, 14),
        (115, 383, 101, 420, 60, 28),
        (563, 421, 557, 458, 44, 14),
    ]
    .into_iter()
    .enumerate()
    {
        let mut icon = cut(&d, Rect::new(x, y, 32, 32));
        let bin = i == 6;
        if bin {
            for j in -4..36 {
                for k in -4..36 {
                    if (-2..34).contains(&k) && (-2..34).contains(&j) || d.get(x + k, y + j) == rgb(0x828282) {
                        paper.set(x + k, y + j, d.get(x + k - 48, y + j));
                    }
                }
            }
        }
        for j in 0..32 {
            for k in 0..32 {
                let v = icon.get(k, j) & 0xffffff;
                let transparent = if bin {
                    v == if (k + j) % 2 == 0 { 0x7d7d7d } else { 0x828282 }
                } else {
                    matches!(v, 0x55 | 0xaa | 0x5500aa | 0x5500ff | 0x080808 | 0x141414 | 0x004955)
                };
                if transparent {
                    icon.set(k, j, 0);
                } else if !bin {
                    paper.set(x + k, y + j, d.get(x + k - if x == 115 { 100 } else { 38 }, y + j));
                }
            }
        }
        sprites.push(icon);
        let mut label = cut(&d, Rect::new(l, t, w, h));
        for j in 0..h {
            for k in 0..w {
                if label.get(k, j) != rgb(0xffffff) {
                    label.set(k, j, 0);
                }
                paper.set(
                    l + k,
                    t + j,
                    d.get(
                        l + k,
                        t + j
                            + if bin {
                                -80
                            } else if t == 190 {
                                -67
                            } else if t == 266 {
                                -140
                            } else if t == 420 {
                                30
                            } else {
                                19
                            },
                    ),
                );
            }
        }
        sprites.push(label);
        let mut small = cut(&a, Rect::new(2, [27, 47, 67, 87, 107, 147, 167][i], 16, 16));
        for p in &mut small.pixels {
            if *p == rgb(if bin { 0xaa } else { 0xcfcfcf }) {
                *p = 0;
            }
        }
        sprites.push(small);
    }
    // The WarpCenter logo, actions, meter, selector, object tray and help.
    for (x, y, w, h) in [
        (2, 4, 36, 16),
        (44, 4, 16, 16),
        (67, 4, 16, 16),
        (90, 4, 16, 16),
        (113, 4, 16, 16),
        (135, 2, 16, 16),
        (314, 4, 16, 16),
        (338, 3, 16, 16),
        (361, 3, 16, 16),
        (384, 3, 16, 16),
        (407, 3, 16, 16),
        (430, 3, 16, 16),
        (453, 3, 16, 16),
        (528, 4, 16, 16),
    ] {
        sprites.push(cut(&d, Rect::new(x, y, w, h)));
    }
    for (src, x, y) in [(&s, 5, 5), (&s, 279, 6), (&setup, 456, 7), (&setup, 474, 7), (&setup, 492, 7)] {
        sprites.push(cut(src, Rect::new(x, y, 14, 14)));
    }
    sprites.insert(0, paper);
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
    fs::write(out.join("workplace.idx"), data).unwrap();

    // The small menu and meter type. Cell starts include side bearings.
    let mut glyphs = BTreeMap::new();
    let mut sample = |src: &Framebuffer, y, ink, text: &str, xs: &[i32]| {
        assert_eq!(text.len() + 1, xs.len(), "{text}");
        for (ch, p) in text.chars().zip(xs.windows(2)) {
            let advance = p[1] - p[0];
            let bits = (0..14).flat_map(|j| (p[0]..p[1]).map(move |x| src.get(x, y + j) == rgb(ink))).collect();
            glyphs.entry(ch).or_insert(Glyph { ch, advance, ink_x: 0, ink_w: advance, ink: bits });
        }
    };
    sample(
        &a,
        28,
        0,
        "Assistance Center",
        &[25, 33, 38, 43, 45, 50, 53, 59, 65, 71, 77, 79, 87, 93, 99, 102, 108, 111],
    );
    sample(&a, 48, 0, "Connections", &[25, 33, 39, 45, 51, 57, 63, 66, 68, 74, 80, 85]);
    sample(&a, 68, 0, "OS/2 System", &[25, 33, 40, 43, 49, 52, 59, 65, 70, 73, 79, 87]);
    sample(&a, 88, 0, "Programs", &[25, 33, 36, 42, 48, 51, 57, 65, 70]);
    sample(&a, 108, 0, "WebExplorer", &[25, 37, 43, 48, 55, 61, 67, 69, 75, 78, 84, 87]);
    sample(
        &a,
        148,
        0,
        "Get Netscape Navigator",
        &[25, 34, 40, 43, 45, 54, 60, 63, 68, 74, 80, 86, 92, 94, 103, 109, 115, 117, 123, 129, 132, 138, 141],
    );
    sample(&a, 168, 0xffffff, "Shredder", &[25, 33, 39, 42, 48, 54, 60, 66, 69]);
    sample(&d, 4, 0, "12:06:48 PM", &[565, 571, 577, 580, 586, 592, 595, 601, 607, 610, 617, 626]);
    sample(&a, 4, 0, "9", &[601, 607]);
    sample(&d, 4, 0xffffff, "304 MB", &[205, 211, 217, 223, 226, 235, 242]);
    sample(&d, 4, 0, "C:(HPFS)", &[155, 162, 165, 168, 176, 183, 189, 196, 200]);
    sample(&d, 4, 0, "Free", &[245, 252, 255, 261, 267]);
    for (ch, rows) in [
        ('?', [14, 17, 17, 1, 2, 4, 4, 0, 4]),
        ('5', [31, 16, 16, 30, 17, 1, 1, 17, 14]),
        ('7', [31, 1, 2, 2, 4, 4, 8, 8, 8]),
    ] {
        let mut ink = vec![false; 14 * 6];
        for (y, row) in rows.into_iter().enumerate() {
            for x in 0..5 {
                ink[(y + 2) * 6 + x + 1] = row & (16 >> x) != 0;
            }
        }
        glyphs.insert(ch, Glyph { ch, advance: 6, ink_x: 0, ink_w: 6, ink });
    }
    let font = Font::new("WarpCenter".to_owned(), false, 14, 11, glyphs.into_values().collect()).unwrap();
    fs::write(out.join("warp.font"), font.to_text()).unwrap();
}
