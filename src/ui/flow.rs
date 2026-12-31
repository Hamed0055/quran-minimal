use super::*;
use crate::render::{advance, words};
impl Reader {
    // In Arabic-only flow mode the end marker and the next verse can occupy
    // the same baseline. Each fragment retains its logical source byte range.
    pub(super) fn flow(&mut self, left: i32, mut y: i32, width: i32, top: i32, bottom: i32) {
        let o = self.state.options.clone();
        let [ink, _, _, tint, _, _, _, _, gold] = THEMES[o.theme as usize];
        let (s, a) = self.state.place;
        let size = o.size as usize;
        let mut row = (o.size as f64 * o.spacing) as i32;
        let mut right = left + width;
        for n in a..=COUNTS[s - 1] {
            let p = (s, n);
            let text = verse(p, 0);
            let font = self.canvas.fonts.verse_font(o.font as usize, text);
            let face = self.canvas.fonts.arabic(font, text);
            row = row.max(ink_height(face, text, o.size));
            let matched = !self.highlight.is_empty() && fold(text).contains(&self.highlight);
            let mut begin = 0;
            while begin < text.len() {
                if y >= bottom && n != a {
                    return;
                }

                let face = self.canvas.fonts.arabic(font, text);
                let gap = advance(" ", Some(face), size, true);
                let mut used = 0.;
                let mut end = begin;
                for word in words(&text[begin..]) {
                    let next = used + advance(word, Some(face), size, true);
                    if next + 6. > (right - left) as f32 && (end != begin || right != left + width)
                    {
                        break;
                    }
                    end = word.as_ptr() as usize - text.as_ptr() as usize + word.len();
                    used = next + gap;
                }
                if end > begin {
                    let w = ((used - gap).ceil() as i32 + 6).min(right - left);
                    if y + row > top && y < bottom {
                        let x = right - w;
                        if matched {
                            self.canvas.rect(x, y, w, row, gold)
                        }
                        if self
                            .selection
                            .is_some_and(|(q, k, i, j)| q == p && k == 0 && i < end && j > begin)
                        {
                            self.canvas.rect(x, y, w, row, tint)
                        }
                        self.canvas
                            .text(x, y, w, row, ink, &text[begin..end], o.size, Some(font));
                        self.hits.push(Hit(x, y, w, row, Select(p, 0, begin, end)));
                    }
                    right -= w;
                    begin = end + 1;
                }
                if begin < text.len() {
                    y += row;
                    right = left + width
                }
            }
            if right - left < 54 {
                y += row;
                right = left + width
            }
            if y + row > top && y < bottom {
                self.button(
                    right - 49,
                    y + (row - 32) / 2,
                    44,
                    n,
                    Save(p),
                    self.state.progress.bookmarks.contains(&key(p)),
                )
            }
            right -= 54;
            if n == a {
                self.extent = y + row - top + self.offset
            }
        }
    }
}
