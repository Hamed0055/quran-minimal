use crate::render::{mask, Fonts};
use std::collections::HashMap;
#[cfg(unix)]
use std::{fs::File, os::unix::fs::FileExt};

pub struct Frame<'a> {
    #[cfg(unix)]
    pub file: &'a File,
    #[cfg(windows)]
    pub pixels: &'a mut [u8],
    pub width: i32,
    pub height: i32,
    pub scale: i32,
    pub bpp: i32,
    pub slot: usize,
    pub new: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Label {
    value: String,
    size: i32,
    font: Option<usize>,
    w: i32,
    h: i32,
}
#[derive(Clone, Debug, PartialEq)]
struct Item {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: u32,
    label: Option<Label>,
}
// Keep just the nonempty span on each scanline. A short label may occupy
// only a tiny fraction of a full-width reading column.
struct GlyphMask {
    rows: Vec<(usize, usize)>,
    coverage: Vec<u8>,
    used: u64,
}
impl GlyphMask {
    fn compact(alpha: &[u8], width: usize, used: u64) -> Self {
        let mut rows = Vec::with_capacity(alpha.len() / width + 1);
        let mut coverage = Vec::new();
        for line in alpha.chunks_exact(width) {
            let first = line.iter().position(|&v| v != 0).unwrap_or(width);
            rows.push((first, coverage.len()));
            if first < width {
                let end = line.iter().rposition(|&v| v != 0).unwrap() + 1;
                coverage.extend_from_slice(&line[first..end]);
            }
        }
        rows.push((0, coverage.len()));
        coverage.shrink_to_fit();
        Self {
            rows,
            coverage,
            used,
        }
    }
    fn bytes(&self) -> usize {
        self.coverage.capacity() + self.rows.capacity() * std::mem::size_of::<(usize, usize)>()
    }
    fn span(&self, row: usize) -> (usize, &[u8]) {
        let (x, start) = self.rows[row];
        (x, &self.coverage[start..self.rows[row + 1].1])
    }
}
pub struct Canvas {
    pub fonts: Fonts,
    items: Vec<Item>,
    previous: [Vec<Item>; 2],
    last: usize,
    masks: HashMap<Label, GlyphMask>,
    generation: u64,
    bytes: usize,
    scale: i32,
}
impl Canvas {
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            items: vec![],
            previous: Default::default(),
            last: 0,
            masks: HashMap::new(),
            generation: 0,
            bytes: 0,
            scale: 1,
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.items.push(Item {
            x,
            y,
            w,
            h,
            color,
            label: None,
        })
    }
    #[allow(clippy::too_many_arguments)] // Rectangle, color and text style at the drawing call site.
    pub fn text(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: u32,
        value: impl ToString,
        size: i32,
        font: Option<usize>,
    ) {
        if w < 5 || h < 5 {
            return;
        }
        self.items.push(Item {
            x,
            y,
            w,
            h,
            color,
            label: Some(Label {
                value: value.to_string(),
                size,
                font,
                w,
                h,
            }),
        })
    }
    // Compare ordered paint commands per band, both against the displayed frame
    // and against the possibly older available backing store.
    pub fn flush(&mut self, frame: Frame) -> std::io::Result<Vec<(i32, i32)>> {
        let Frame {
            #[cfg(unix)]
            file,
            #[cfg(windows)]
            pixels,
            width,
            height,
            scale: s,
            bpp: b,
            slot,
            new,
        } = frame;
        if self.scale != s {
            self.masks.clear();
            self.bytes = 0;
            self.scale = s
        }
        self.generation += 1;
        let mut damage = vec![];
        let mut paint = vec![];
        for y in (0..height).step_by(48) {
            let end = (y + 48).min(height);
            let intersects = |v: &&Item| v.y < end && v.y + v.h > y;
            let changed = |n: usize| {
                new || self
                    .items
                    .iter()
                    .filter(intersects)
                    .ne(self.previous[n].iter().filter(intersects))
            };
            if changed(self.last) {
                damage.push((y, end - y))
            }
            if changed(slot) {
                paint.push((y * s, end * s))
            }
        }
        // Write complete dirty bands into wl_shm without mapping an entire HD frame.
        let stride = (width * s * b) as usize;
        let mut data = Vec::new();
        for (a, z) in paint {
            data.resize(stride * (z - a) as usize, 0);
            for item in &self.items {
                let (x, y, w, h) = (item.x * s, item.y * s, item.w * s, item.h * s);
                let left = x.max(0);
                let right = (x + w).min(width * s);
                if left >= right || y >= z || y + h <= a {
                    continue;
                }
                let alpha = if let Some(label) = &item.label {
                    if !self.masks.contains_key(label) {
                        let face = match label.font {
                            Some(n) => self.fonts.arabic(n, &label.value),
                            None => self.fonts.face(3, &label.value),
                        };
                        let m = mask(
                            face,
                            &label.value,
                            label.font.is_some(),
                            (label.size * s) as usize,
                            w as usize,
                            h as usize,
                        );
                        let m = GlyphMask::compact(&m, w as usize, self.generation);
                        let cost = m.bytes();
                        // Drop stale entries before evicting any of this frame's labels.
                        while self.bytes + cost > 1_200_000 || self.masks.len() >= 512 {
                            let Some(oldest) = self.masks.values().map(|v| v.used).min() else {
                                break;
                            };
                            self.masks.retain(|_, v| {
                                if v.used == oldest {
                                    self.bytes -= v.bytes();
                                    false
                                } else {
                                    true
                                }
                            });
                        }
                        self.bytes += cost;
                        self.masks.insert(label.clone(), m);
                    }
                    let cached = self.masks.get_mut(label).unwrap();
                    cached.used = self.generation;
                    Some(cached)
                } else {
                    None
                };
                let color = item.color.to_le_bytes();
                {
                    for row in y.max(a)..(y + h).min(z) {
                        let (left, right, coverage) = if let Some(mask) = alpha.as_ref() {
                            let (dx, pixels) = mask.span((row - y) as usize);
                            let origin = x + dx as i32;
                            let l = left.max(origin);
                            let r = right.min(origin + pixels.len() as i32);
                            if l >= r {
                                continue;
                            }
                            (l, r, Some(&pixels[(l - origin) as usize..]))
                        } else {
                            (left, right, None)
                        };
                        let start = (((row - a) * width * s + left) * b) as usize;
                        let line = &mut data[start..start + ((right - left) * b) as usize];
                        if b == 4 && coverage.is_none() {
                            line.as_chunks_mut::<4>().0.fill(color);
                            continue;
                        }
                        for (i, px) in line.chunks_exact_mut(b as usize).enumerate() {
                            let k = coverage.map_or(255, |m| m[i] as u32);
                            if k == 0 {
                                continue;
                            }
                            let mut c = color;
                            if k < 255 {
                                let bg = if b == 2 {
                                    let v = u16::from_le_bytes([px[0], px[1]]);
                                    [
                                        (v << 3) as u8 & 248,
                                        (v >> 3) as u8 & 252,
                                        (v >> 8) as u8 & 248,
                                    ]
                                } else {
                                    [px[0], px[1], px[2]]
                                };
                                for j in 0..3 {
                                    c[j] = ((bg[j] as u32 * (255 - k) + color[j] as u32 * k) / 255)
                                        as u8
                                }
                            }
                            if b == 4 {
                                px.copy_from_slice(&c)
                            } else {
                                px.copy_from_slice(
                                    &(((c[2] as u16 & 248) << 8)
                                        | ((c[1] as u16 & 252) << 3)
                                        | (c[0] as u16 >> 3))
                                        .to_le_bytes(),
                                )
                            }
                        }
                    }
                }
            }
            let start = stride * a as usize;
            #[cfg(unix)]
            file.write_all_at(&data, start as u64)?;
            #[cfg(windows)]
            pixels[start..start + data.len()].copy_from_slice(&data);
        }
        self.previous[slot] = std::mem::take(&mut self.items);
        self.last = slot;
        Ok(damage)
    }
}
