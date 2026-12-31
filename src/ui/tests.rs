use super::*;
use crate::canvas::Frame;
use std::{fs::File, os::unix::fs::FileExt, time::Instant};
fn reader() -> Reader {
    Reader::new(State {
        place: (1, 1),
        ..Default::default()
    })
}
fn draw(r: &mut Reader, f: &File, w: i32, h: i32, new: bool) -> Vec<(i32, i32)> {
    r.paint(Frame {
        file: f,
        width: w,
        height: h,
        bpp: 4,
        scale: 1,
        slot: 0,
        new,
    })
    .unwrap()
}
#[test]
fn responsive() {
    let mut r = reader();
    r.state.options.english = true;
    let f = tempfile::tempfile().unwrap();
    for (w, h, p) in [
        (1920, 1080, (1, 1)),
        (1920, 1200, (2, 255)),
        (1024, 768, (2, 282)),
        (550, 750, (95, 1)),
        (360, 640, (97, 1)),
        (1280, 960, (2, 255)),
    ] {
        r.go(p);
        assert!(!draw(&mut r, &f, w, h, true).is_empty());
        assert!(draw(&mut r, &f, w, h, false).is_empty());
        assert!(r.hits.iter().any(|h| matches!(h.4,Select(q,0,..) if q==p)));
        assert!(r.hits.iter().all(|v| v.0 >= 0 && v.0 + v.2 <= w));
        assert_eq!(r.narrow, w < 850);
        if w >= 1024 {
            let first = |layer| {
                r.hits
                    .iter()
                    .find(|hit| matches!(hit.4,Select(q,k,..) if q==p && k==layer))
                    .unwrap()
            };
            let (ar, en) = (first(0), first(1));
            assert!(en.0 + en.2 < ar.0);
            assert!((ar.1 * 2 + ar.3 - en.1 * 2 - en.3).abs() <= 1);
        } else if w == 550 {
            let mut text = r
                .hits
                .iter()
                .filter(|hit| matches!(hit.4,Select(q,..) if q==p));
            let ar = text.next().unwrap();
            let en = text.find(|hit| matches!(hit.4, Select(_, 1, ..))).unwrap();
            assert_eq!(ar.0, en.0);
            assert!(en.1 >= ar.1 + ar.3);
        }
        if let Some(dir) = std::env::var_os("QURAN_PREVIEWS") {
            let mut buf = vec![0; (w * h * 4) as usize];
            f.read_exact_at(&mut buf, 0).unwrap();
            for px in buf.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
                px[3] = 255
            }
            let mut out = png::Encoder::new(
                File::create(std::path::Path::new(&dir).join(format!("gui-{w}-{h}.png"))).unwrap(),
                w as u32,
                h as u32,
            );
            out.set_color(png::ColorType::Rgba);
            out.write_header().unwrap().write_image_data(&buf).unwrap()
        }
    }
}
#[test]
fn navigation() {
    let mut r = reader();
    r.show(Search);
    for c in "۲:٢٥٥".chars() {
        r.key(0, Some(c), false)
    }
    r.key(28, None, false);
    assert_eq!(r.state.place, (2, 255));
    r.act(Special(18));
    r.act(Finish);
    assert_eq!(r.state.place, (36, 1));
    r.act(Finish);
    r.act(Finish);
    assert_eq!(r.state.place, (2, 255));
    assert_eq!(r.state.friday.len(), 3);
    r.act(Day(30));
    assert_eq!(r.state.place, (1, 1));
    r.go((114, COUNTS[113]));
    r.act(Finish);
    assert!(r.state.progress.months[&hijri(0).1].contains(&30));
    r.act(Day(1));
    assert_eq!(r.state.place, (1, 1));
}
#[test]
fn long_verse_and_selection() {
    let mut r = reader();
    let f = tempfile::tempfile().unwrap();
    r.go((2, 282));
    r.act(Setting(0));
    r.act(Setting(1));
    draw(&mut r, &f, 550, 750, true);
    let parts: Vec<_> = r
        .hits
        .iter()
        .filter_map(|h| match h.4 {
            Select(_, 0, i, j) => Some((h.0, h.1, i, j)),
            _ => None,
        })
        .collect();
    let (x, y, i, _) = parts[0];
    let (_, z, _, j) = parts[2];
    r.pointer(x, z, 1);
    r.pointer(x, y, 2);
    r.pointer(x, y, 0);
    assert_eq!(r.copy.take().unwrap(), verse((2, 282), 0)[i..j]);
    r.step(1);
    assert_eq!(r.state.place, (2, 282));
    assert!(r.offset > 0);
    for bpp in [2, 4] {
        r.paint(Frame {
            file: &f,
            width: 550,
            height: 750,
            scale: 2,
            bpp,
            slot: 1,
            new: true,
        })
        .unwrap();
    }
}
#[test]
#[ignore = "release benchmark"]
fn workloads() {
    let mut r = reader();
    let f = tempfile::tempfile().unwrap();
    for scenario in ["scroll", "all", "resize", "jump", "search"] {
        let mut samples = vec![];
        for i in 0..100 {
            let start = Instant::now();
            match scenario {
                "scroll" => r.step(1),
                "all" => {
                    r.state.options.english = true;
                    r.state.options.roman = true;
                    r.step(1)
                }
                "jump" => r.go([(2, 255), (2, 282), (1, 1), (95, 1), (97, 1)][i % 5]),
                "search" => {
                    r.show(Search);
                    r.query = ["mercy", "الله", "bismillah"][i % 3].into();
                    r.results = search(&r.query)
                }
                _ => (),
            }
            let width = if scenario == "resize" {
                1024 + i as i32 * 9
            } else {
                1920
            };
            draw(&mut r, &f, width, 1080, i == 0 || scenario == "resize");
            samples.push(start.elapsed());
        }
        samples.sort();
        println!("{scenario} median {:?} p95 {:?}", samples[50], samples[94]);
    }
}

#[test]
fn flow_and_panels() {
    let mut r = reader();
    let f = tempfile::tempfile().unwrap();
    r.act(Setting(2));
    draw(&mut r, &f, 1920, 1080, true);
    let lines: Vec<_> = r
        .hits
        .iter()
        .filter(|h| matches!(h.4, Select(..)))
        .collect();
    assert!(lines.len() >= 7);
    assert_eq!(lines[0].1, lines[1].1);
    for panel in [
        Settings,
        Guide,
        Help,
        Search,
        Library,
        Marks,
        Days,
        Friday,
        Notices,
        Export,
        Import,
        History,
        Stats,
        ConfirmUndo(1),
        Recovered,
    ] {
        r.show(panel);
        draw(&mut r, &f, 360, 640, true);
        assert!(r.hits.iter().all(|v| v.0 >= 0 && v.0 + v.2 <= 360));
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("progress.json").display().to_string();
    r.state.progress.format = "quran-reader-progress-v1".into();
    r.act(Save((2, 255)));
    r.show(Export);
    r.query = path.clone();
    r.transfer().unwrap();
    assert!(r.transfer().is_err());
    r.act(Save((2, 255)));
    r.show(Import);
    r.query = path;
    r.transfer().unwrap();
    assert!(r.state.progress.bookmarks.contains("2:255"));
}

#[test]
#[ignore = "paced reading benchmark"]
fn paced_reading() {
    let mut r = reader();
    let f = tempfile::tempfile().unwrap();
    r.go((2, 255));
    let start = Instant::now();
    for i in 0..10 {
        draw(&mut r, &f, 1920, 1080, i == 0);
        r.step(1);
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    println!("Ten reading frames in {:?}", start.elapsed())
}

#[test]
fn compact_arabic_keeps_the_requested_scale() {
    use crate::render::mask;
    let mut r = reader();
    r.go((30, 28));
    r.state.options.english = true;
    r.state.options.size = 21;
    r.state.options.spacing = 1.5;
    let f = tempfile::tempfile().unwrap();
    let (width, height) = (1710, 900);
    draw(&mut r, &f, width, height, true);
    let text = verse((30, 28), 0);
    let face = r.canvas.fonts.arabic(0, text);
    let mut count = 0;
    for hit in &r.hits {
        let Select((30, 28), 0, i, j) = hit.4 else {
            continue;
        };
        count += 1;
        let w = hit.2 as usize;
        let h = hit.3 as usize;
        let line = &text[i..j];
        let pixels = mask(face, line, true, 21, w, h);
        // Extra space above and below should only translate ink, never rescale it.
        let reference = mask(face, line, true, 21, w, h + 40);
        let trim = |v: Vec<u8>| {
            let first = v.iter().position(|&a| a > 0).unwrap();
            let last = v.iter().rposition(|&a| a > 0).unwrap();
            v[first..=last].to_vec()
        };
        let a = trim(pixels);
        let b = trim(reference);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1));
    }
    assert!(count >= 3);
    if let Some(dir) = std::env::var_os("QURAN_PREVIEWS") {
        let mut buf = vec![0; (width * height * 4) as usize];
        f.read_exact_at(&mut buf, 0).unwrap();
        for px in buf.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255
        }
        let mut out = png::Encoder::new(
            File::create(std::path::Path::new(&dir).join("verse-30-28.png")).unwrap(),
            width as u32,
            height as u32,
        );
        out.set_color(png::ColorType::Rgba);
        out.write_header().unwrap().write_image_data(&buf).unwrap();
    }
}

#[test]
fn daily_completion() {
    let mut r = reader();
    let f = tempfile::tempfile().unwrap();
    r.act(Day(30));
    r.go((114, COUNTS[113]));
    r.step(1);
    assert_eq!(
        r.panel,
        Completed {
            day: 30,
            count: 1,
            repeated: false
        }
    );
    for (w, h) in [(360, 360), (1024, 768), (1920, 1200), (1920, 1080)] {
        draw(&mut r, &f, w, h, true);
        assert_eq!(r.hits.len(), 3);
        assert!(r
            .hits
            .iter()
            .all(|v| v.0 >= 0 && v.0 + v.2 <= w && v.1 + v.3 <= h));
    }
    let hit = r.hits.iter().find(|v| v.4 == Show(Days)).unwrap();
    r.pointer(hit.0 + 2, hit.1 + 2, 1);
    assert_eq!(r.panel, Days);
    r.act(Day(30));
    r.go((114, COUNTS[113]));
    r.act(Finish);
    assert_eq!(
        r.panel,
        Completed {
            day: 30,
            count: 1,
            repeated: true
        }
    );
    r.key(28, None, false);
    assert_eq!(r.panel, Read);
    for day in 1..30 {
        r.act(Day(day));
        let last = PORTIONS[day - 1][1];
        r.go((last, COUNTS[last - 1]));
        r.act(Finish);
    }
    assert_eq!(
        r.panel,
        Completed {
            day: 29,
            count: 30,
            repeated: false
        }
    );
    draw(&mut r, &f, 360, 360, true);
    r.key(1, None, false);
    assert_eq!(r.panel, Read);
}

#[test]
fn daily_routes() {
    let mut r = reader();
    let month = hijri(0).1;
    for (index, &[first, last]) in PORTIONS.iter().enumerate() {
        let day = index + 1;
        r.act(Day(day));
        let route: Vec<_> = std::iter::once(1)
            .chain(first..=last)
            .flat_map(|s| (1..=COUNTS[s - 1]).map(move |v| (s, v)))
            .collect();
        for (i, &place) in route.iter().enumerate() {
            assert_eq!(r.state.place, place);
            assert_eq!(daily_count(day, place), Some((i + 1, route.len())));
            assert_eq!(
                r.state
                    .progress
                    .months
                    .get(&month)
                    .is_some_and(|days| days.contains(&day)),
                i + 1 == route.len()
            );
            if i == 7 {
                r.step(-1);
                assert_eq!(r.state.place, (1, 7));
                r.step(1);
            }
            if i + 1 < route.len() {
                r.step(1);
            }
        }
        assert_eq!(r.panel, Read);
        assert!(r.state.resume(day, &month).is_none());
        r.act(Finish);
    }
}
#[test]
fn daily_resume() {
    let mut r = reader();
    r.act(Day(30));
    r.go((100, 3));
    let bytes = serde_json::to_vec(&r.state).unwrap();
    let mut r = Reader::new(serde_json::from_slice(&bytes).unwrap());
    r.step(1);
    assert_eq!(r.state.place, (100, 4));
    r.act(Return);
    r.act(Day(1));
    r.step(1);
    r.act(Day(30));
    assert_eq!(r.state.place, (100, 4));
    r.act(Finish);
    assert!(r.state.progress.months.is_empty());
    r.act(Day(1));
    assert_eq!(r.state.place, (1, 2));
    assert_eq!(daily_count(1, r.state.place), Some((2, 293)));
}

#[test]
fn jump_history_survives_reload_and_branches() {
    let mut r = reader();
    r.act(Day(7));
    r.step(1);
    r.act(Go((2, 255)));
    r.step(1);
    let mut r =
        Reader::new(serde_json::from_slice(&serde_json::to_vec(&r.state).unwrap()).unwrap());
    r.key(105, None, true);
    assert_eq!(r.state.place, (1, 2));
    assert_eq!(r.state.daily.as_ref().unwrap().day, 7);
    r.key(106, None, true);
    assert_eq!(r.state.place, (2, 256));
    assert!(r.state.daily.is_none());
    r.key(105, None, true);
    r.act(Go((3, 1)));
    assert!(r.state.forward.is_empty());
    for i in 1..=60 {
        r.act(Go((2, i)));
    }
    assert_eq!(r.state.back.len(), 50);
    r.act(ClearHistory);
    assert!(r.state.back.is_empty());
}

#[test]
fn undo_and_stats_are_month_scoped() {
    let mut r = reader();
    let month = hijri(0).1;
    r.act(Day(1));
    assert_eq!(r.state.stats(&month), (0, 1, 1));
    r.go((2, 286));
    r.act(Finish);
    assert_eq!(r.state.stats(&month), (1, 293, 1));
    r.key(22, None, false);
    assert_eq!(r.state.place, (2, 285));
    assert_eq!(r.state.stats(&month), (0, 292, 1));
    r.step(1);
    r.act(Finish);
    r.act(Day(1));
    assert_eq!(r.state.stats(&month), (1, 293, 1));
    r.show(Stats);
    let file = tempfile::tempfile().unwrap();
    for action in [Show(ConfirmUndo(1)), Undo(1)] {
        draw(&mut r, &file, 360, 640, true);
        let hit = r.hits.iter().find(|h| h.4 == action).unwrap();
        r.pointer(hit.0 + 2, hit.1 + 2, 1);
    }
    assert_eq!(r.state.stats(&month), (0, 292, 1));
    assert_eq!(r.state.stats("1400-01"), (0, 0, 0));
}

#[test]
fn time_tracks_remaining_arabic_words() {
    let mut r = reader();
    for (i, &[first, last]) in PORTIONS.iter().enumerate() {
        let count = std::iter::once(1)
            .chain(first..=last)
            .flat_map(|s| (1..=COUNTS[s - 1]).map(move |a| verse((s, a), 0)))
            .map(|text| text.split_whitespace().count())
            .sum::<usize>();
        let total = daily_count(i + 1, (1, 1)).unwrap().1;
        assert_eq!(r.minutes(i + 1, 1), count.div_ceil(90));
        assert_eq!(
            r.minutes(i + 1, total),
            verse((last, COUNTS[last - 1]), 0)
                .split_whitespace()
                .count()
                .div_ceil(90)
        );
    }
    let before = r.minutes(1, 1);
    r.act(Pace);
    assert!(r.minutes(1, 1) < before);
}
