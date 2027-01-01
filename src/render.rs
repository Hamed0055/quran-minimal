// Render the exact UTF-8 line with OpenType shaping before sending any pixels.
use ab_glyph_rasterizer::{point, Point, Rasterizer};
use rustybuzz::{
    ttf_parser::{GlyphId, OutlineBuilder},
    Direction, Face, UnicodeBuffer,
};
use unicode_width::UnicodeWidthStr;

pub const FONTS: [&str; 8] = [
    "Noto Kufi Arabic",
    "Kawkab Mono",
    "Noto Sans Arabic",
    "Cascadia Mono",
    "Noto Naskh Arabic",
    "IBM Plex Sans Arabic",
    "DejaVu Sans",
    "System Arabic",
];
// Optional local choices. Every line has an embedded fallback, even on a bare system.
static EXTRA: [std::sync::OnceLock<Option<Vec<u8>>>; 5] = [const { std::sync::OnceLock::new() }; 5];
fn local(n: usize) -> Option<Face<'static>> {
    let bytes = EXTRA[n].get_or_init(|| {
        let path = [
            "TTF/CascadiaMono.ttf",
            "noto/NotoNaskhArabic-Regular.ttf",
            "TTF/IBMPlexSansArabic-Regular.ttf",
            "TTF/DejaVuSans.ttf",
            "TTF/DejaVuSans.ttf",
        ][n];
        #[cfg(unix)]
        let file = std::path::Path::new("/usr/share/fonts").join(path);
        #[cfg(windows)]
        let file = std::path::PathBuf::from(std::env::var_os("WINDIR")?)
            .join("Fonts")
            .join(if n == 4 {
                "arial.ttf"
            } else {
                path.split('/').next_back()?
            });
        let file = if n == 4 {
            std::env::var_os("QURAN_ARABIC_FONT")
                .map(std::path::PathBuf::from)
                .unwrap_or(file)
        } else {
            file
        };
        if file.is_file() && file.metadata().ok()?.len() < 16_000_000 {
            std::fs::read(file).ok()
        } else {
            None
        }
    });
    Face::from_slice(bytes.as_ref()?, 0)
}
pub struct Fonts {
    faces: [Face<'static>; 4],
    extras: [std::cell::OnceCell<Option<Face<'static>>>; 5],
}
impl Fonts {
    pub fn new() -> Self {
        let data: [&[u8]; 4] = [
            include_bytes!("../assets/kufi.ttf"),
            include_bytes!("../assets/kawkab.ttf"),
            include_bytes!("../assets/arabic.ttf"),
            include_bytes!("../assets/jetbrains.ttf"),
        ];
        Self {
            extras: Default::default(),
            faces: data.map(|d| Face::from_slice(d, 0).unwrap()),
        }
    }
    // Resolve fallback once for a complete verse, before wrapping it.
    pub fn verse_font(&self, n: usize, text: &str) -> usize {
        if std::ptr::eq(self.arabic(n, text), &self.faces[0]) {
            0
        } else {
            n
        }
    }
    pub fn arabic(&self, n: usize, s: &str) -> &Face<'static> {
        if n < 3 {
            return self.face(n, s);
        }
        let f = self.extras[n - 3].get_or_init(|| local(n - 3));
        if let Some(face) = f {
            if s.chars().all(|c| face.glyph_index(c).is_some()) {
                return face;
            }
        }
        &self.faces[0]
    }
    pub fn face(&self, n: usize, s: &str) -> &Face<'static> {
        let f = &self.faces[n];
        if s.chars().all(|c| f.glyph_index(c).is_some()) {
            f
        } else if n == 3 {
            &self.faces[1]
        } else {
            &self.faces[0]
        }
    }
}
struct Pen<'a> {
    r: &'a mut Rasterizer,
    x: f32,
    y: f32,
    k: f32,
    last: Point,
    start: Point,
}
impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point {
        point(self.x + x * self.k, self.y - y * self.k)
    }
}
impl OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.last = self.at(x, y);
        self.start = self.last
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.r.draw_line(self.last, p);
        self.last = p
    }
    fn quad_to(&mut self, x: f32, y: f32, a: f32, b: f32) {
        let p = self.at(a, b);
        self.r.draw_quad(self.last, self.at(x, y), p);
        self.last = p
    }
    fn curve_to(&mut self, x: f32, y: f32, a: f32, b: f32, c: f32, d: f32) {
        let p = self.at(c, d);
        self.r
            .draw_cubic(self.last, self.at(x, y), self.at(a, b), p);
        self.last = p
    }
    fn close(&mut self) {
        self.r.draw_line(self.last, self.start);
        self.last = self.start
    }
}
fn shape(f: &Face, s: &str, rtl: bool) -> rustybuzz::GlyphBuffer {
    let mut b = UnicodeBuffer::new();
    b.push_str(s);
    b.set_direction(if rtl {
        Direction::RightToLeft
    } else {
        Direction::LeftToRight
    });
    b.guess_segment_properties();
    rustybuzz::shape(f, &[], b)
}
// Bind pause signs to the preceding word without changing any source bytes.
pub fn words(s: &str) -> impl Iterator<Item = &str> {
    let mut starts = s
        .match_indices(' ')
        .filter(|(i, _)| !s[i + 1..].starts_with(['ۖ', 'ۗ', 'ۘ', 'ۙ', 'ۚ', 'ۛ', 'ۜ']))
        .map(|(i, _)| i)
        .chain(std::iter::once(s.len()));
    let mut start = 0;
    std::iter::from_fn(move || {
        let end = starts.next()?;
        let w = &s[start..end];
        start = end + 1;
        Some(w)
    })
}
pub fn advance(s: &str, font: Option<&Face>, size: usize, rtl: bool) -> f32 {
    match font {
        Some(f) => {
            shape(f, s, rtl)
                .glyph_positions()
                .iter()
                .map(|p| p.x_advance)
                .sum::<i32>() as f32
                * size as f32
                / f.units_per_em() as f32
        }
        None => s.width() as f32,
    }
}
pub fn lines<'a>(
    s: &'a str,
    font: Option<&Face>,
    size: usize,
    width: usize,
    rtl: bool,
) -> Vec<&'a str> {
    let mut lines = vec![];
    let mut used = 0.;
    let mut start = 0;
    let gap = advance(" ", font, size, rtl);
    for part in words(s) {
        let advance = advance(part, font, size, rtl);
        let i = part.as_ptr() as usize - s.as_ptr() as usize;
        if i > start && used + advance > width as f32 {
            lines.push(s[start..i].trim_end());
            start = i;
            used = 0.
        }
        used += advance + gap;
    }
    if start < s.len() {
        lines.push(s[start..].trim_end())
    }
    lines
}
fn bounds(f: &Face, g: &rustybuzz::GlyphBuffer) -> (i32, i32, i32, i32) {
    let mut pen = 0;
    let (mut left, mut right, mut top, mut bottom) = (0, 0, 0, 0);
    for (info, pos) in g.glyph_infos().iter().zip(g.glyph_positions()) {
        if let Some(b) = f.glyph_bounding_box(GlyphId(info.glyph_id as u16)) {
            let x = pen + pos.x_offset;
            left = left.min(x + b.x_min as i32);
            right = right.max(x + b.x_max as i32);
            top = top.max(pos.y_offset + b.y_max as i32);
            bottom = bottom.min(pos.y_offset + b.y_min as i32);
        }
        pen += pos.x_advance;
    }
    (left, right, top, bottom)
}

// Measure vowels and pause signs after shaping. Increase the line box instead
// of shrinking all letters on a line that happens to have higher marks.
pub fn ink_height(f: &Face, text: &str, size: i32) -> i32 {
    let (_, _, top, bottom) = bounds(f, &shape(f, text, true));
    ((top - bottom) as f32 * size as f32 / f.units_per_em() as f32).ceil() as i32 + 4
}
pub fn mask(f: &Face, s: &str, rtl: bool, size: usize, w: usize, h: usize) -> Vec<u8> {
    let g = shape(f, s, rtl);
    let (left, right, top, bottom) = bounds(f, &g);
    let k = (size as f32 / f.units_per_em() as f32)
        .min((w - 4) as f32 / (right - left).max(1) as f32)
        .min((h - 4) as f32 / (top - bottom).max(1) as f32);
    let mut x = if rtl {
        w as f32 - 2. - right as f32 * k
    } else {
        2. - left as f32 * k
    };
    let y = if rtl {
        // Keep the baseline at a whole pixel to avoid inconsistent stem darkness.
        let center = (h as f32 + (f.ascender() as f32 + f.descender() as f32) * k) / 2.;
        center
            .clamp(
                1. + top as f32 * k,
                (h as f32 - 1. + bottom as f32 * k).max(1. + top as f32 * k),
            )
            .round()
    } else {
        (h as f32 + (top + bottom) as f32 * k) / 2.
    };
    let mut r = Rasterizer::new(w, h);
    for (info, pos) in g.glyph_infos().iter().zip(g.glyph_positions()) {
        let mut p = Pen {
            r: &mut r,
            x: x + pos.x_offset as f32 * k,
            y: y - pos.y_offset as f32 * k,
            k,
            last: point(0., 0.),
            start: point(0., 0.),
        };
        f.outline_glyph(GlyphId(info.glyph_id as u16), &mut p);
        x += pos.x_advance as f32 * k;
    }
    let mut data = vec![0; w * h];
    r.for_each_pixel(|i, v| data[i] = (v * 255.) as u8);
    data
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::*, reference::*};
    #[test]
    fn scripture_coverage() {
        let fonts = Fonts::new();
        for (i, &count) in COUNTS.iter().enumerate() {
            for a in 1..=count {
                for k in 1..=2 {
                    let text = verse((i + 1, a), k);
                    let latin = fonts.face(3, text);
                    assert!(
                        text.chars().all(|c| latin.glyph_index(c).is_some()),
                        "Missing Latin glyph {}:{a} layer {k}",
                        i + 1
                    );
                }
                let s = verse((i + 1, a), 0);
                assert_eq!(words(s).collect::<Vec<_>>().join(" "), s);
                assert!(lines(s, None, 1, 32, true)
                    .iter()
                    .all(|v| !v.starts_with(['ۖ', 'ۗ', 'ۘ', 'ۙ', 'ۚ', 'ۛ', 'ۜ'])));
                let f = fonts.face(0, s);
                let g = shape(f, s, true);
                assert!(
                    g.glyph_infos().iter().all(|p| p.glyph_id != 0),
                    "Missing glyph {}:{a}",
                    i + 1
                );
                assert!(g
                    .glyph_infos()
                    .windows(2)
                    .all(|p| p[0].cluster >= p[1].cluster));
            }
        }
        let s = verse((1, 1), 0);
        for i in 0..3 {
            let m = mask(fonts.face(i, s), s, true, 36, 900, 90);
            assert!(m.iter().filter(|v| **v > 0).count() > 500);
            assert!(m[..900].iter().chain(&m[m.len() - 900..]).all(|v| *v == 0));
        }
    }
}
