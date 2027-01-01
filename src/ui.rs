mod flow;
mod reading;
use crate::{
    canvas::Canvas,
    model::*,
    reference::*,
    render::{ink_height, lines, FONTS},
};
use unicode_segmentation::UnicodeSegmentation;
const THEMES: [[u32; 9]; 3] = [
    [
        0, 0x595959, 0x0031a9, 0xe6efff, 0xd7dfea, 0xf4f7fc, 0xffffff, 0x193668, 0xf8f0d0,
    ],
    [
        0x151e19, 0x525f56, 0x215640, 0xeaf1eb, 0xdce2dc, 0xf4f7f3, 0xfffefa, 0x23523d, 0xf4f0e4,
    ],
    [
        0xecf1fa, 0xacbcd2, 0x9ec9ff, 0x223956, 0x2a3c53, 0x152131, 0x0e1724, 0xadddcc, 0x342e23,
    ],
];
#[derive(Clone, Copy, PartialEq, Debug)]
enum Panel {
    Read,
    Search,
    Library,
    Marks,
    Days,
    Completed {
        day: usize,
        count: usize,
        repeated: bool,
    },
    Friday,
    Settings,
    History,
    Stats,
    ConfirmUndo(usize),
    Recovered,
    Help,
    Guide,
    Notices,
    Export,
    Import,
}
use Panel::*;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Show(Panel),
    Navigate(bool),
    Undo(usize),
    Pace,
    ClearHistory,
    Go(Place),
    Save(Place),
    Day(usize),
    Special(usize),
    Setting(usize),
    Next(i32),
    Menu,
    Focus,
    Quit,
    Return,
    Finish,
    Transfer,
    Copy,
    Select(Place, usize, usize, usize),
    Maximize,
}
use Action::*;
type LayoutCache =
    std::collections::HashMap<(Place, usize, i32, i32, u32), (Vec<&'static str>, i32)>;
struct Hit(i32, i32, i32, i32, Action);
pub struct Reader {
    pub state: State,
    pub copy: Option<String>,
    pub quit: bool,
    canvas: Canvas,
    layout: LayoutCache,
    hits: Vec<Hit>,
    panel: Panel,
    query: String,
    highlight: String,
    results: Vec<(Place, usize)>,
    focus: bool,
    narrow: bool,
    side: i32,
    list: i32,
    offset: i32,
    extent: i32,
    viewport: (i32, i32),
    page_height: i32,
    regular: Option<Place>,
    word_counts: (usize, Vec<usize>),
    completion_month: String,
    message: String,
    selection: Option<(Place, usize, usize, usize)>,
    drag: Option<(Place, usize, usize, usize)>,
}
impl Reader {
    pub fn new(mut state: State) -> Self {
        if state.daily.as_ref().is_some_and(|d| {
            daily_count(d.day, state.place).is_none() || d.month != hijri(state.options.offset).1
        }) {
            state.daily = None;
        }
        let recovered = state.recovered;
        let side = (state.place.0 as i32 - 3).max(0);
        Self {
            state,
            copy: None,
            quit: false,
            canvas: Canvas::new(),
            layout: Default::default(),
            hits: vec![],
            panel: if recovered { Recovered } else { Read },
            query: String::new(),
            highlight: String::new(),
            results: vec![],
            focus: false,
            narrow: false,
            side,
            list: 0,
            offset: 0,
            extent: 0,
            viewport: (0, 0),
            page_height: 250,
            regular: None,
            word_counts: Default::default(),
            completion_month: String::new(),
            message: String::new(),
            selection: None,
            drag: None,
        }
    }
    fn show(&mut self, p: Panel) {
        self.panel = p;
        self.message.clear();
        self.query.clear();
        self.results.clear();
        self.list = 0
    }
    fn display(&mut self, p: Place) {
        if !valid(p) {
            return;
        }
        if self.state.place.0 != p.0 {
            self.side = (p.0 as i32 - 3).max(0)
        }
        self.state.place = p;
        self.offset = 0;
        self.extent = 0;
        self.selection = None;
        self.show(Read)
    }
    fn go(&mut self, p: Place) {
        if !valid(p) {
            return;
        }
        self.display(p);
        let (date, month, _) = hijri(self.state.options.offset);
        self.state.activity.entry(month).or_default().insert(date);
        if let Some(d) = &self.state.daily {
            if let Some((current, total)) = daily_count(d.day, p) {
                let days = &mut self.state.progress.months;
                if current == total {
                    days.entry(d.month.clone()).or_default().insert(d.day);
                    self.state.positions.remove(&d.day);
                } else if !days.get(&d.month).is_some_and(|set| set.contains(&d.day)) {
                    self.state.positions.insert(d.day, (d.month.clone(), p));
                }
            }
        }
    }
    pub fn save(&mut self) -> anyhow::Result<()> {
        let p = self.state.place;
        self.state.place = self.regular.unwrap_or(p);
        let r = self.state.save();
        self.state.place = p;
        r
    }
    fn leave(&mut self) {
        self.state.daily = None;
        if let Some(p) = self.regular.take() {
            self.go(p)
        }
    }
    fn step(&mut self, d: i32) {
        let (s, a) = self.state.place;
        if d > 0 && self.offset + self.page() < self.extent {
            self.offset += self.page();
            return;
        }
        if d < 0 && self.offset > 0 {
            self.offset = (self.offset - self.page()).max(0);
            return;
        }
        let range = self.state.daily.as_ref().map(|day| PORTIONS[day.day - 1]);
        if a == COUNTS[s - 1] && d > 0 {
            if self.regular.is_some() || range.is_some_and(|[_, last]| last == s) {
                self.act(Finish)
            } else if let Some([first, _]) = range.filter(|_| s == 1) {
                self.go((first, 1))
            } else if s < 114 {
                self.go((s + 1, 1))
            }
        } else if a == 1 && d < 0 {
            if s > 1 && self.regular.is_none() {
                let prev = if range.is_some_and(|[first, _]| first == s) {
                    1
                } else {
                    s - 1
                };
                self.go((prev, COUNTS[prev - 1]))
            }
        } else {
            self.go((s, (a as i32 + d) as usize))
        }
    }
    fn page(&self) -> i32 {
        self.page_height
    }
    fn transfer(&mut self) -> anyhow::Result<String> {
        let path = std::path::Path::new(&self.query);
        anyhow::ensure!(path.is_absolute(), "Enter an absolute path");
        if self.panel == Export {
            let f = std::fs::File::create_new(path)?;
            serde_json::to_writer_pretty(f, &self.state.progress)?;
            Ok("Progress exported".into())
        } else {
            let (b, d) = self.state.import(path)?;
            Ok(format!("Added {b} bookmarks and {d} days"))
        }
    }
    fn act(&mut self, a: Action) {
        self.message.clear();
        match a {
            Show(p) => self.show(p),
            Navigate(forward) => self.navigate(forward),
            ClearHistory => {
                self.state.back.clear();
                self.state.forward.clear();
                self.show(Settings)
            }
            Undo(day) => {
                let month = if matches!(self.panel, Completed { .. }) {
                    self.completion_month.clone()
                } else {
                    hijri(self.state.options.offset).1
                };
                self.undo(day, month)
            }
            Pace => {
                self.state.wpm = if self.state.pace() == 180 {
                    60
                } else {
                    self.state.pace() + 30
                };
            }

            Transfer => match self.transfer() {
                Ok(msg) => {
                    self.show(Read);
                    self.message = msg
                }
                Err(e) => self.message = e.to_string(),
            },
            Menu => {
                self.offset = 0;
                if self.narrow || self.focus {
                    self.show(Library)
                } else {
                    self.state.options.collapsed ^= true
                }
            }
            Focus => {
                self.focus ^= true;
                self.offset = 0
            }
            Quit => self.quit = true,
            Go(p) => {
                if self.state.place != p {
                    self.remember();
                }
                if self.panel == Search {
                    if let Some((_, layer)) = self.results.iter().find(|(place, _)| *place == p) {
                        match layer {
                            1 => self.state.options.english = true,
                            2 => self.state.options.roman = true,
                            _ => (),
                        }
                    }
                }
                self.highlight =
                    if self.panel == Search && jump(&self.query, self.state.place.0).is_none() {
                        fold(&self.query)
                    } else {
                        String::new()
                    };
                self.leave();
                self.go(p)
            }
            Save(p) => {
                let set = &mut self.state.progress.bookmarks;
                if !set.remove(&key(p)) {
                    set.insert(key(p));
                }
            }
            Day(d) => {
                self.remember();
                self.leave();
                let month = hijri(self.state.options.offset).1;
                let repeated = self
                    .state
                    .progress
                    .months
                    .get(&month)
                    .is_some_and(|days| days.contains(&d));
                let start = if repeated {
                    (1, 1)
                } else {
                    self.state.resume(d, &month).unwrap_or((1, 1))
                };
                self.state.daily = Some(Daily {
                    day: d,
                    month,
                    repeated,
                });
                self.go(start)
            }
            Special(s) => {
                self.state.daily = None;
                self.regular.get_or_insert(self.state.place);
                self.go((s, 1))
            }
            Return => self.leave(),
            Finish => {
                if self.regular.is_some() {
                    self.state.friday.insert(self.state.place.0);
                    if let Some(s) = FRIDAY.into_iter().find(|v| !self.state.friday.contains(v)) {
                        self.go((s, 1))
                    } else {
                        self.leave();
                        self.message = "Friday complete".into()
                    }
                } else if self
                    .state
                    .daily
                    .as_ref()
                    .and_then(|d| daily_count(d.day, self.state.place))
                    .is_some_and(|(x, y)| x == y)
                {
                    let Daily {
                        day,
                        month,
                        repeated,
                    } = self.state.daily.take().unwrap();
                    let count = self
                        .state
                        .progress
                        .months
                        .get(&month)
                        .map_or(0, |days| days.len());
                    self.completion_month = month;
                    self.hits.clear();
                    self.show(Completed {
                        day,
                        count,
                        repeated,
                    })
                }
            }
            Next(d) => self.step(d),
            Setting(n) => {
                let o = &mut self.state.options;
                match n {
                    0 => o.english ^= true,
                    1 => o.roman ^= true,
                    2 => o.flow ^= true,
                    3 => o.theme = (o.theme + 1) % 3,
                    4 => o.font = (o.font + 1) % 8,
                    5 => o.size = (o.size - 2).max(19),
                    6 => o.size = (o.size + 2).min(46),
                    7 => o.en_size = (o.en_size - 1).max(12),
                    8 => o.en_size = (o.en_size + 1).min(22),
                    9 => o.spacing = (o.spacing - 0.1).max(1.5),
                    10 => o.spacing = (o.spacing + 0.1).min(2.8),
                    11 => o.auto_width = Some(!o.adaptive()),
                    12 | 13 => {
                        o.auto_width = Some(false);
                        o.width = (o.width + if n == 12 { -80 } else { 80 }).clamp(560, 1400)
                    }
                    14 => o.offset = if o.offset == 2 { -2 } else { o.offset + 1 },
                    _ => (),
                };
                self.offset = 0
            }
            Copy => {
                self.copy = Some(if let Some((p, k, i, j)) = self.selection {
                    verse(p, k)[i..j].into()
                } else {
                    verse(self.state.place, 0).into()
                });
                self.message = "Copied".into()
            }
            Select(..) | Maximize => (),
        }
    }
    pub fn key(&mut self, code: u32, ch: Option<char>, ctrl: bool) {
        if matches!(self.panel, Completed { .. }) {
            match code {
                1 | 28 | 96 => self.show(Read),
                25 => self.show(Days),
                22 => {
                    if let Completed {
                        day,
                        repeated: false,
                        ..
                    } = self.panel
                    {
                        self.act(Undo(day))
                    }
                }
                _ => (),
            }
            return;
        }
        if code == 1 {
            if self.panel != Read {
                self.show(Read)
            } else if self.focus {
                self.focus = false
            } else {
                self.highlight.clear();
                self.selection = None;
                self.message.clear()
            }
            return;
        }
        if ctrl && matches!(code, 105 | 106) && matches!(self.panel, Read | History) {
            self.act(Navigate(code == 106));
            return;
        }
        if ctrl && code == 46 {
            self.act(Copy);
            return;
        }
        if ctrl && code == 33 {
            self.show(Search);
            return;
        }
        if matches!(self.panel, Search | Library | Export | Import) {
            match code {
                28 | 96 => {
                    if matches!(self.panel, Export | Import) {
                        self.act(Transfer);
                        return;
                    }
                    if self.panel == Search {
                        if let Some(&(p, _)) = self.results.get(self.list as usize) {
                            self.act(Go(p))
                        }
                        return;
                    }
                    if let Some(a) = self.hits.iter().find_map(|h| {
                        if matches!(h.4, Go(_)) {
                            Some(h.4)
                        } else {
                            None
                        }
                    }) {
                        self.act(a)
                    }
                    return;
                }
                14 => {
                    self.query.pop();
                }
                103 | 108 => {
                    self.list = (self.list + if code == 103 { -1 } else { 1 }).max(0);
                    return;
                }
                _ => {
                    if let Some(c) = ch.filter(|c| !c.is_control()) {
                        if self.query.len() < 160 {
                            self.query.push(c)
                        }
                    } else {
                        return;
                    }
                }
            }
            self.list = 0;
            if self.panel == Search {
                self.results = if let Some(p) = jump(&self.query, self.state.place.0) {
                    vec![(p, 0)]
                } else {
                    search(&self.query)
                }
            }
            return;
        }
        if self.panel != Read {
            if matches!(code, 103 | 108 | 104 | 109) {
                self.list = (self.list + if matches!(code, 103 | 104) { -1 } else { 1 }).max(0)
            }
            return;
        }
        let action = match code {
            103..=105 => Next(-1),
            108 | 106 | 109 | 57 => Next(1),
            18 => Setting(0),
            19 => Setting(1),
            33 => Focus,
            48 => Save(self.state.place),
            50 => Show(Marks),
            35 => Show(Help),
            31 => Show(Settings),
            38 => Show(Library),
            25 => Show(Days),
            12 => Setting(5),
            13 => Setting(6),
            53 => Show(Library),
            34 => Show(Search),
            16 => Quit,
            46 => Copy,
            102 => Go((self.state.place.0, 1)),
            _ => return,
        };
        self.act(action)
    }
    pub fn pointer(&mut self, x: i32, y: i32, event: i32) {
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|h| x >= h.0 && y >= h.1 && x < h.0 + h.2 && y < h.1 + h.3)
            .map(|h| h.4);
        if event.abs() == 4 {
            let d = event.signum();
            if self.panel != Read {
                self.list = (self.list + d * 3).max(0)
            } else if !self.narrow && !self.focus && !self.state.options.collapsed && x < 260 {
                self.side = (self.side + d * 3).clamp(0, 113)
            } else {
                self.step(d)
            }
            return;
        }
        if event == 0 {
            if self.drag.take().is_some() {
                self.act(Copy)
            }
            return;
        }
        if let Some(Select(p, k, i, j)) = hit {
            if event == 1 {
                self.drag = Some((p, k, i, j));
                self.selection = self.drag
            } else if let Some((q, l, a, b)) = self.drag {
                if (q, l) == (p, k) {
                    self.selection = Some((p, k, i.min(a), j.max(b)))
                }
            }
        } else if event == 1 {
            self.selection = None;
            if let Some(a) = hit {
                self.act(a)
            }
        }
    }
    fn button(&mut self, x: i32, y: i32, w: i32, label: impl ToString, action: Action, on: bool) {
        let [ink, _, accent, tint, line, _, paper, ..] = THEMES[self.state.options.theme as usize];
        let label = label.to_string();
        let size = 13;
        self.canvas
            .rect(x, y, w, 32, if on { accent } else { line });
        self.canvas
            .rect(x + 1, y + 1, w - 2, 30, if on { tint } else { paper });
        let pad = ((w - label.chars().count() as i32 * 8) / 2).max(3);
        self.canvas.text(
            x + pad,
            y,
            w - pad - 2,
            32,
            if on { accent } else { ink },
            label,
            size,
            None,
        );
        self.hits.push(Hit(x, y, w, 32, action))
    }
    pub fn paint(&mut self, frame: crate::canvas::Frame) -> std::io::Result<Vec<(i32, i32)>> {
        let (w, h) = (frame.width, frame.height);
        self.hits.clear();
        if self.viewport != (w, h) {
            self.offset = 0;
            self.viewport = (w, h)
        }
        self.narrow = w < 850;
        let o = self.state.options.clone();
        let [ink, muted, accent, tint, line, pale, paper, roman, gold] = THEMES[o.theme as usize];
        let (s, a) = self.state.place;
        let (day, month, date) = hijri(o.offset);
        let side = if !self.narrow && !self.focus && !o.collapsed {
            260
        } else {
            0
        };
        let top = if self.focus { 48 } else { 96 };
        let bottom = h - 48;
        let width = if o.adaptive() {
            ((w - side) * 4 / 5).clamp(820, 1440).min(w - side - 40)
        } else {
            o.width.min(w - side - 40)
        };
        let left = side + (w - side - width) / 2;
        self.canvas.rect(0, 0, w, h, paper);
        if self.panel != Read {
            if let Completed {
                day,
                count,
                repeated,
            } = self.panel
            {
                let width = (w - 32).min(480);
                let x = (w - width) / 2;
                let y = (h - 256) / 2;
                let inner = width - 48;
                self.canvas.rect(0, 0, w, h, pale);
                self.canvas.rect(x, y, width, 256, paper);
                let x = x + 24;
                let title = if repeated {
                    format!("Day {day} revisited")
                } else {
                    format!("Day {day} complete")
                };
                self.canvas
                    .text(x, y + 18, inner, 40, accent, title, 23, None);
                self.canvas
                    .text(x, y + 60, inner, 32, ink, portion(day), 16, None);
                let status = if count == 30 {
                    "All 30 portions complete".into()
                } else {
                    format!("{count} of 30 portions complete")
                };
                self.canvas
                    .text(x, y + 109, inner, 30, muted, status, 14, None);
                self.canvas.rect(x, y + 148, inner, 7, tint);
                self.canvas
                    .rect(x, y + 148, inner * count.min(30) as i32 / 30, 7, accent);
                if !repeated {
                    self.button(x + inner - 80, y + 158, 80, "Undo", Undo(day), false);
                }
                let bw = (inner - 12) / 2;
                self.button(x, y + 198, bw, "View plan", Show(Days), false);
                self.button(
                    x + bw + 12,
                    y + 198,
                    bw,
                    "Back to reading",
                    Show(Read),
                    true,
                );
                return self.canvas.flush(frame);
            }
            self.header(w, side, &date, ink);
            self.overlay(w, h);
            return self.canvas.flush(frame);
        }
        let small = w < 560;
        self.page_height =
            (bottom - top - ((o.size as f64 * o.spacing) as i32).max(o.size * 2 + 4)).max(64);
        let mut y = top - self.offset;
        for v in a..=COUNTS[s - 1] {
            if y >= bottom {
                break;
            }
            let p = (s, v);
            let start = y;
            if v == 1 {
                self.canvas.text(
                    left,
                    y + 15,
                    width,
                    24,
                    accent,
                    format!("SURAH {s:03} / 114"),
                    13,
                    None,
                );
                self.canvas
                    .text(left, y + 40, width / 2, 46, ink, NAMES[s - 1], 31, None);
                self.canvas.text(
                    left + width / 2,
                    y + 32,
                    width / 2,
                    60,
                    accent,
                    arabic(s),
                    27,
                    Some(0),
                );
                self.canvas.text(
                    left,
                    y + 86,
                    width,
                    26,
                    muted,
                    format!("{} verses", COUNTS[s - 1]),
                    13,
                    None,
                );
                y += 124;
                if !opening(s).is_empty() {
                    let opening_height = 68.max(ink_height(
                        self.canvas.fonts.arabic(o.font as usize, opening(s)),
                        opening(s),
                        o.size,
                    ));
                    self.canvas.text(
                        left + width / 8,
                        y,
                        width * 3 / 4,
                        opening_height,
                        accent,
                        opening(s),
                        o.size,
                        Some(o.font as usize),
                    );
                    y += opening_height + 10
                }
            }
            if o.flow && !o.english && !o.roman {
                self.flow(left, y, width, top, bottom);
                break;
            }
            let mark = self.state.progress.bookmarks.contains(&key(p));
            if !o.flow {
                self.canvas.rect(left, y, width, 1, line)
            }
            y += if o.flow { 4 } else { 15 };
            self.button(
                left,
                y,
                44,
                if mark { format!("*{v}") } else { v.to_string() },
                Save(p),
                mark,
            );
            let available = width - 54;
            let parallel = o.english && available >= 640;
            let space = if parallel {
                (available - 32) / 2
            } else {
                available
            };
            let mut layers = Vec::with_capacity(3);
            // Align the first line centers even when one language wraps much sooner.
            let mut heights = [0; 2];
            if self.layout.len() + 3 > 96 {
                self.layout.clear()
            }
            for k in 0..3 {
                if (k == 1 && !o.english) || (k == 2 && !o.roman) {
                    continue;
                }
                let text = verse(p, k);
                let rtl = k == 0;
                let font = rtl.then(|| self.canvas.fonts.verse_font(o.font as usize, text));
                let face = if rtl {
                    self.canvas.fonts.arabic(o.font as usize, text)
                } else {
                    self.canvas.fonts.face(3, text)
                };
                let size = if rtl { o.size } else { o.en_size };
                let row = if rtl {
                    (size as f64 * o.spacing) as i32
                } else {
                    size * 17 / 10
                };

                let (parts, required) = self
                    .layout
                    .entry((p, k, size, space, o.font))
                    .or_insert_with(|| {
                        let parts =
                            lines(text, Some(face), size as usize, (space - 8) as usize, rtl);
                        let required = if rtl { ink_height(face, text, size) } else { 0 };
                        (parts, required)
                    });
                let row = row.max(*required);
                if parallel && rtl {
                    let english = o.en_size * 17 / 10;
                    heights = [(row - english).max(0) / 2, (english - row).max(0) / 2];
                }
                let col = usize::from(parallel && rtl);
                let offset = heights[col];
                heights[col] += row * parts.len() as i32 + 6;
                layers.push((k, col, offset, size, row, font));
            }
            let height = heights[0].max(heights[1]);
            let row_top = y;
            for (k, col, offset, size, row, font) in layers {
                let x = if col == 0 {
                    left + 54
                } else {
                    left + width - space
                };
                let mut y = row_top + offset;
                let parts = &self.layout[&(p, k, size, space, o.font)].0;
                let text = verse(p, k);
                let matched = !self.highlight.is_empty() && fold(text).contains(&self.highlight);
                for &part in parts {
                    if y >= bottom && v > a {
                        break;
                    }
                    if y + row > top && y < bottom {
                        let i = part.as_ptr() as usize - text.as_ptr() as usize;
                        let j = i + part.len();
                        if matched {
                            self.canvas.rect(x, y, space, row, gold)
                        }
                        if self
                            .selection
                            .is_some_and(|(q, l, b, e)| p == q && k == l && b < j && e > i)
                        {
                            self.canvas.rect(x, y, space, row, tint)
                        }
                        self.canvas.text(
                            x,
                            y,
                            space,
                            row,
                            [ink, muted, roman][k],
                            part,
                            size,
                            font,
                        );
                        self.hits.push(Hit(x, y, space, row, Select(p, k, i, j)));
                    }
                    y += row;
                }
            }
            y += height;
            y += if o.flow { 0 } else { 16 };
            if v == a {
                self.extent = y - start
            }
        }
        self.hits
            .retain(|hit| hit.1 + hit.3 > top && hit.1 < bottom);
        self.canvas.rect(0, 0, w, top, paper);
        self.canvas.rect(0, top - 1, w, 1, line);
        self.header(w, side, &date, ink);
        if !self.focus {
            let mut x = side + 9;
            for (label, len, action, on) in [
                (
                    if small { "Roman" } else { "Pronunciation" },
                    if small { 55 } else { 120 },
                    Setting(1),
                    o.roman,
                ),
                ("English", 70, Setting(0), o.english),
                (
                    "Save",
                    54,
                    Save((s, a)),
                    self.state.progress.bookmarks.contains(&key((s, a))),
                ),
                ("Marks", 55, Show(Marks), false),
            ] {
                self.button(x, 56, len, label, action, on);
                x += len + 6
            }
            self.button(w - 93, 56, 84, "Go to...", Show(Search), false)
        }
        if side > 0 {
            self.canvas.rect(0, 48, side, bottom - 48, pale);
            self.button(12, 58, 236, "Find a surah     /", Show(Library), false);
            let rows = ((bottom - 225) / 34).max(1);
            self.side = self.side.min(114 - rows.min(114));
            for i in 0..rows.min(114) {
                let n = (self.side + i + 1) as usize;
                let y = 103 + 34 * i;
                if n == s {
                    self.canvas.rect(10, y, 240, 33, tint)
                }
                self.canvas.text(
                    16,
                    y,
                    198,
                    33,
                    if n == s { accent } else { ink },
                    format!("{n:03} {}", NAMES[n - 1]),
                    13,
                    None,
                );
                self.canvas
                    .text(215, y, 36, 33, muted, COUNTS[n - 1], 12, None);
                self.hits.push(Hit(8, y, 244, 33, Go((n, 1))))
            }
            let done = self
                .state
                .progress
                .months
                .get(&month)
                .is_some_and(|days| days.contains(&day));
            self.canvas.rect(0, bottom - 114, 260, 114, pale);
            self.canvas.text(
                14,
                bottom - 109,
                230,
                28,
                accent,
                if done {
                    format!("Day {day} complete")
                } else {
                    format!("DAILY READING   Day {day}")
                },
                13,
                None,
            );
            self.canvas
                .text(14, bottom - 81, 230, 28, ink, portion(day), 13, None);
            self.button(
                12,
                bottom - 43,
                116,
                if done {
                    "Read again"
                } else if self.state.resume(day, &month).is_some() {
                    "Resume"
                } else {
                    "Read portion"
                },
                Day(day),
                true,
            );
            self.button(136, bottom - 43, 111, "All 30 days", Show(Days), false)
        }
        self.canvas.rect(0, bottom, w, 48, paper);
        self.canvas.rect(0, bottom, w, 1, line);
        self.button(9, h - 41, 63, "< Prev", Next(-1), false);
        self.button(w - 72, h - 41, 63, "Next >", Next(1), false);
        if let Some(d) = &self.state.daily {
            let day = d.day;
            let (x, y) = daily_count(day, (s, a)).unwrap();
            let eta = if x == y {
                String::new()
            } else {
                format!("   ~{} min", self.minutes(day, x))
            };
            let label = if w >= 730 {
                format!(
                    "Day {day}    {x}-{y}{eta}    {}    |    {}   {a}/{}",
                    portion(day),
                    NAMES[s - 1],
                    COUNTS[s - 1]
                )
            } else {
                format!("{x}-{y}{eta}")
            };
            let bw = if x == y { 68 } else { 76 };
            self.canvas.text(
                84,
                bottom,
                w - 168 - bw,
                46,
                accent,
                label,
                if w < 500 { 13 } else { 15 },
                None,
            );
            self.canvas
                .rect(0, bottom, w * x as i32 / y as i32, 3, accent);
            if x == y {
                self.button(w - 82 - bw, h - 41, bw, "Done", Finish, true)
            } else {
                self.button(w - 82 - bw, h - 41, bw, "Return", Return, false)
            }
        } else if self.regular.is_some() {
            if w >= 730 {
                let info = format!("Friday   {} / 3", self.state.friday.len());
                self.canvas
                    .text(95, bottom, w / 2 - 205, 46, accent, info, 14, None);
                self.canvas.text(
                    w / 2 + 115,
                    bottom,
                    w / 2 - 205,
                    46,
                    ink,
                    format!("{}   {a} / {}", NAMES[s - 1], COUNTS[s - 1]),
                    14,
                    None,
                );
            }
            self.button(w / 2 - 92, h - 41, 77, "Return", Return, false);
            self.button(w / 2 - 9, h - 41, 104, "Complete", Finish, true)
        } else {
            let msg = if self.message.is_empty() {
                format!("{}   {a} / {}", NAMES[s - 1], COUNTS[s - 1])
            } else {
                self.message.clone()
            };
            let span = (msg.len() as i32 * 8 + 10).min(w - 155);
            self.canvas
                .text((w - span) / 2, bottom, span, 46, ink, msg, 13, None)
        }
        self.canvas
            .rect(0, h - 3, w * a as i32 / COUNTS[s - 1] as i32, 3, accent);
        self.canvas.flush(frame)
    }
    fn header(&mut self, w: i32, side: i32, date: &str, ink: u32) {
        self.button(9, 8, 36, "=", Menu, side > 0);
        if w >= 745 {
            self.canvas
                .text(58, 0, w - 545, 48, ink, "Quran Reader", 17, None)
        }
        let small = w < 560;
        let mut x = if small { 50 } else { w - 476 };
        for (title, len, act) in [
            ("Search", if small { 53 } else { 75 }, Show(Search)),
            ("Friday", 56, Show(Friday)),
            (
                if small { "Plan" } else { date },
                if small { 40 } else { 148 },
                Show(Days),
            ),
            ("F", 31, Focus),
            ("Aa", 34, Show(Settings)),
        ] {
            self.button(x, 8, len, title, act, act == Focus && self.focus);
            x += 4 + len
        }
        if cfg!(unix) {
            self.button(w - 72, 8, 31, "[]", Maximize, false);
            self.button(w - 37, 8, 30, "x", Quit, false);
        }
    }
    fn overlay(&mut self, w: i32, h: i32) {
        self.hits.retain(|hit| hit.1 == 8);
        let o = &self.state.options;
        let [ink, _, accent, _, line, pale, paper, ..] = THEMES[o.theme as usize];
        let (today, month, date) = hijri(o.offset);
        let mut rows: Vec<(String, Action, bool)> = vec![];
        let title = match self.panel {
            Export | Import => {
                rows.push((
                    if self.panel == Export {
                        "Create new file"
                    } else {
                        "Merge bookmarks and history"
                    }
                    .into(),
                    Transfer,
                    true,
                ));
                if !self.message.is_empty() {
                    rows.push((self.message.clone(), Show(Settings), false))
                }
                "Type an absolute file path".into()
            }
            Search => {
                self.list = self.list.min(self.results.len().saturating_sub(1) as i32);
                for &(p, _) in self
                    .results
                    .iter()
                    .skip(self.list as usize)
                    .take(h as usize / 38)
                {
                    rows.push((String::new(), Go(p), false));
                }
                format!("Search or jump (2:255)  {}", self.results.len())
            }
            Library => {
                let q = fold(&self.query);
                for (i, n) in NAMES.iter().enumerate() {
                    let s = i + 1;
                    if fold(n).contains(&q)
                        || fold(arabic(s)).contains(&q)
                        || s.to_string().starts_with(&q)
                    {
                        rows.push((format!("{s:03}  {n}"), Go((s, 1)), s == self.state.place.0))
                    }
                }
                "Find a surah".into()
            }
            Marks => {
                for p in self
                    .state
                    .progress
                    .bookmarks
                    .iter()
                    .filter_map(|k| parse_key(k))
                {
                    rows.push((format!("{}  {}", key(p), NAMES[p.0 - 1]), Go(p), false))
                }
                "Bookmarks".into()
            }
            Recovered => {
                rows.push((
                    "A backup restored your reading progress.".into(),
                    Show(Read),
                    false,
                ));
                rows.push(("Continue reading".into(), Show(Read), true));
                "Profile restored".into()
            }
            History => {
                if let Some(v) = self.state.back.last() {
                    rows.push((format!("Back    {}", key(v.place)), Navigate(false), true));
                }
                if let Some(v) = self.state.forward.last() {
                    rows.push((format!("Forward    {}", key(v.place)), Navigate(true), true));
                }
                for visit in self.state.back.iter().rev() {
                    let p = visit.place;
                    rows.push((format!("{}    {}", key(p), NAMES[p.0 - 1]), Go(p), false));
                }
                if rows.is_empty() {
                    rows.push(("No recent jumps".into(), Show(Settings), false));
                } else {
                    rows.push(("Clear history".into(), ClearHistory, false));
                }
                "Reading history".into()
            }
            Stats => {
                let (done, verses, days) = self.state.stats(&month);
                rows.push((format!("{done} of 30 portions complete"), Show(Days), true));
                rows.push((format!("{verses} plan verses reached"), Show(Days), false));
                rows.push((format!("{days} active reading days"), Show(Days), false));
                rows.push((
                    format!("Reading pace   {} Arabic words/min", self.state.pace()),
                    Pace,
                    false,
                ));
                if let Some(set) = self.state.progress.months.get(&month) {
                    for &day in set.iter().rev() {
                        rows.push((
                            format!("Undo completion   Day {day}"),
                            Show(ConfirmUndo(day)),
                            false,
                        ));
                    }
                }
                format!("Monthly statistics    {month}")
            }
            ConfirmUndo(day) => {
                rows.push(("Resume one verse before the end".into(), Undo(day), true));
                rows.push(("Cancel".into(), Show(Stats), false));
                format!("Undo Day {day} completion?")
            }
            Days => {
                rows.push(("Monthly statistics and undo".into(), Show(Stats), false));
                for d in 1..=30 {
                    let done = self
                        .state
                        .progress
                        .months
                        .get(&month)
                        .is_some_and(|ds| ds.contains(&d));
                    let saved = self.state.resume(d, &month);
                    let p = saved.unwrap_or((1, 1));
                    let (x, y) = daily_count(d, p).unwrap();
                    let x = if done {
                        y
                    } else if saved.is_some() {
                        x
                    } else {
                        0
                    };
                    let mark = if done { "[x]" } else { "[ ]" };
                    rows.push((
                        format!("{mark} Day {d:02}    {x}-{y}    {}", portion(d)),
                        Day(d),
                        d == today,
                    ))
                }
                let count = self
                    .state
                    .progress
                    .months
                    .get(&month)
                    .map_or(0, |days| days.len());
                format!("{date}    {count}/30 complete")
            }
            Friday => {
                for s in FRIDAY {
                    rows.push((
                        format!(
                            "{} {s}  {}",
                            if self.state.friday.contains(&s) {
                                "[x]"
                            } else {
                                "[ ]"
                            },
                            NAMES[s - 1]
                        ),
                        Special(s),
                        false,
                    ))
                }
                "Friday reading".into()
            }
            Notices => {
                for line in include_str!("../assets/NOTICE.txt")
                    .lines()
                    .filter(|v| !v.trim().is_empty())
                {
                    rows.push((line.into(), Show(Settings), false))
                }
                "Source notices and licenses".into()
            }
            Settings => {
                for (i, label) in [
                    format!("English   {}", o.english),
                    format!("Pronunciation   {}", o.roman),
                    format!("Layout   {}", if o.flow { "Continuous" } else { "Verse" }),
                    format!(
                        "Theme   {}",
                        ["Modus Operandi", "Calm light", "Night"][o.theme as usize]
                    ),
                    format!("Typeface   {}", FONTS[o.font as usize]),
                    format!("Arabic smaller   {}", o.size),
                    "Arabic larger".into(),
                    format!("English smaller   {}", o.en_size),
                    "English larger".into(),
                    format!("Tighter lines   {:.1}", o.spacing),
                    "Looser lines".into(),
                    format!("Automatic width   {}", o.adaptive()),
                    format!("Narrower   {}", o.width),
                    "Wider".into(),
                    format!("Hijri adjustment   {:+}", o.offset),
                ]
                .into_iter()
                .enumerate()
                {
                    rows.push((label, Setting(i), false))
                }
                rows.insert(0, ("Reading history".into(), Show(History), false));
                rows.insert(
                    1,
                    ("Monthly statistics and undo".into(), Show(Stats), false),
                );
                rows.insert(0, ("Help and shortcuts".into(), Show(Help), false));
                rows.insert(1, ("Pronunciation guide".into(), Show(Guide), false));
                rows.insert(2, ("Export progress".into(), Show(Export), false));
                rows.insert(3, ("Import progress".into(), Show(Import), false));
                rows.push(("Source notices and licenses".into(), Show(Notices), false));
                "Reading tools".into()
            }
            Help | Guide => {
                let items = if self.panel == Help {
                    &[
                        "Arrows / Space   Move through verses",
                        "Ctrl+Left / Right   Back / forward",
                        "U   Undo on completion screen",
                        "Plan   Statistics and reading pace",
                        "G or Ctrl+F   Search or jump to 2:255",
                        "L   Library    P   Daily plan",
                        "E   English    R   Pronunciation",
                        "B   Save verse    M   Bookmarks",
                        "Click a number to toggle its bookmark",
                        "Drag lines to copy   C copies Arabic",
                        "F   Focus    S   Settings    +/-   Size",
                        "Esc   Back    Q   Quit",
                        "Backup with quran-minimal --export FILE",
                        "Merge with quran-minimal --import FILE",
                    ][..]
                } else {
                    &[
                        "Roman text is a pronunciation aid.",
                        "aa, ee, oo   Hold the vowel longer",
                        "sh   ship      th   thin      dh   this",
                        "kh   as in loch     gh   voiced kh",
                        "q   pronounced deeper than k",
                        "Use a teacher for tajwid and recitation.",
                    ][..]
                };
                for t in items {
                    rows.push((t.to_string(), Show(Settings), false))
                }
                "Reader guide".into()
            }
            Read | Completed { .. } => return,
        };
        let width = (w - 24).min(620);
        let x = (w - width) / 2;
        self.canvas.rect(0, 48, w, h - 48, pale);
        self.canvas.rect(x, 58, width, h - 70, paper);
        self.canvas
            .text(x + 12, 63, width - 70, 40, accent, title, 17, None);
        self.button(x + width - 46, 66, 34, "x", Show(Read), false);
        let mut y = 112;
        if matches!(self.panel, Library | Search | Import | Export) {
            self.canvas.rect(x + 10, y, width - 20, 38, line);
            let rtl = self
                .query
                .chars()
                .any(|c| ('\u{600}'..='\u{6ff}').contains(&c));
            self.canvas.text(
                x + 16,
                y,
                width - 32,
                38,
                ink,
                format!("{}|", self.query),
                16,
                rtl.then_some(0),
            );
            y += 48
        }
        let count = ((h - y - 16) / 38).max(1) as usize;
        let skip = if self.panel == Search {
            self.list = self.list.min(self.results.len().saturating_sub(1) as i32);
            0
        } else {
            self.list = self.list.min(rows.len().saturating_sub(1) as i32);
            self.list as usize
        };
        if rows.is_empty() {
            self.canvas.text(
                x + 14,
                y,
                width - 25,
                36,
                ink,
                if self.panel == Marks {
                    "No bookmarks yet"
                } else if self.query.is_empty() {
                    "Type to search"
                } else {
                    "No matches"
                },
                14,
                None,
            )
        }
        for (i, (label, action, on)) in rows.into_iter().skip(skip).take(count).enumerate() {
            if self.panel == Search {
                let (p, k) = self.results[self.list as usize + i];
                self.button(x + 10, y, 82, key(p), action, false);
                self.canvas.text(
                    x + 100,
                    y,
                    width - 114,
                    32,
                    ink,
                    verse(p, k)
                        .graphemes(true)
                        .take(((width - 110) / 9) as usize)
                        .collect::<String>(),
                    14,
                    (k == 0).then_some(0),
                );
                self.hits.push(Hit(x + 10, y, width - 20, 32, action));
            } else {
                self.button(x + 10, y, width - 20, label, action, on)
            }
            y += 38
        }
    }
}
#[cfg(all(test, unix))]
mod tests;
