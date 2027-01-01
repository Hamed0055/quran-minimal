# Full HD validation

Measured on the local x86-64 machine with isolated profiles, KWin virtual output at 1920x1080, 60 Hz, scale 1. Reading tests started at 2:255. The compositor advertised XRGB8888 for this path. Times are observations on this machine.

- GTK 4270fca on the same virtual Full HD output, using a temporary build with only a maximize request added, measured 93512 KiB RSS, 52548 KiB PSS, 45668 KiB private and 99668 KiB peak RSS at three seconds. Server decorations left the GTK client 1920x1052 pixels. The minimal client drew its own header at 1920x1080.
- First frame callback from process creation took 31.68 to 33.93 ms over six warm launches. An executable copy with file-cache eviction requested via posix_fadvise took 146.87 ms. This approximates a cold start without flushing system caches.
- The five-minute run on the Full HD renderer before the final UI additions used 6 CPU ticks at 100 Hz over 300 seconds, or 0.02% of one core. RSS and high-water RSS were 7844 KiB, PSS 7836 KiB, private clean and dirty memory 4312 and 3524 KiB at the final sample. The final installed executable measured 8348 KiB RSS and peak RSS after 600 ms.
- Ten software-rendered reading frames at three-second intervals took 0.116 CPU seconds in 30.119 seconds, about 0.39% of one core. This isolates layout, rendering and writes. It excludes the compositor and input dispatch.
- A 48-row strip at scale 1 costs up to 360 KiB. The client writes dirty strips into an unmapped shared backing file. This avoids counting the full graphics storage in process RSS. Each Full HD shared buffer still costs 7.91 MiB, up to two in flight. Total memory including graphics exceeds 10 MB. At 2560x1440 and 3840x2160 one 32-bit buffer costs 14.06 and 31.64 MiB. RGB565 halves the allocation when offered. Only the software RGB565 path was exercised in tests.
- The viewport tests cover 1920x1080, 1920x1200, 1280x960, 1024x768, 550x750 and 360x640. The 2x scale test uses a 550x750 logical viewport. Visual checks covered 1:1, 2:255, 2:282, 95:1 and 97:1.

## Rendering benchmarks

100 frames per scenario with the release renderer and a temporary backing file. These measurements include layout, rasterization and writes, excluding compositor latency. The resize workload ranges from 1024 to 1915 pixels wide. The jump and search cases keep both secondary layers enabled.

| Scenario | Median ms | p95 ms |
| --- | ---: | ---: |
| Scroll | 5.05 | 9.40 |
| Both secondary layers | 10.61 | 13.23 |
| Repeated resize | 13.62 | 16.57 |
| Repeated jumps | 7.09 | 14.50 |
| Multilingual search | 12.94 | 15.89 |

Run the two opt-in benchmarks with `cargo test --release --locked -- --ignored --nocapture --test-threads=1`. Set QURAN_TIMING=1 to log first buffer and callback times. No measurements here establish a hard memory cap, physical display latency, or performance across other compositors.

## Profile saves after 1.1.0

The reader keeps one serialized copy of the last successfully saved state in memory. This allows repeated save requests on the same day to skip storage access. SQLite can also use that copy for the next daily snapshot without querying the previous revision. Changed saves still write complete revisions.

Median save time in microseconds on local NVMe storage, measured with four alternating release-mode runs per build and 80 calls per case. The large profile contains 1,000 bookmarks and 720 completed portions. Measurements exclude rendering and the 350 ms debounce.

| Profile | JSON 1.1.0 | JSON optimized | SQLite 1.1.0 | SQLite optimized |
|---|---:|---:|---:|---:|
| Small, unchanged | 8.14 | 0.84 | 19.93 | 0.82 |
| Large, unchanged | 25.09 | 16.82 | 498.22 | 17.02 |
| Small, changed | 705.61 | 694.66 | 679.31 | 607.50 |
| Large, changed | 1040.67 | 1053.61 | 4550.61 | 4015.69 |

The small changes in JSON write time were within a few percent in either direction. These measurements describe save calls, not overall reading speed.
