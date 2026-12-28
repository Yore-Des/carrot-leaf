//! Benchmarks and frame dumps for the real `App`, drawn into a buffer with made-up data.
//! Ignored by default, since they write a fixture folder. Counts come first because they
//! repeat exactly: heap allocations everywhere, and instructions retired on macOS.
//!
//! ```sh
//! BENCH_DIR=$(mktemp -d) COLORTERM=truecolor cargo test --release bench::run -- --ignored --nocapture
//! ```
//! Leave out COLORTERM for the 256-colour path. `bench::frames` writes every cell of a set
//! of screens to `$BENCH_OUT`, to compare two builds.

use super::*;
use crate::engine::probe::Entry;
use crate::library::Followed;
use crate::transcripts::{Cue, Transcript};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver};

// ---------- counters ----------

struct Counting;
static CALLS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grew(n: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(n as u64, Relaxed) + n as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        grew(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        grew(n);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[cfg(target_os = "macos")]
fn instructions() -> u64 {
    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buf: *mut u64) -> i32;
    }
    // rusage_info_v4: a 16-byte uuid, then u64s; ri_instructions is the 30th.
    let mut buf = [0u64; 64];
    unsafe { proc_pid_rusage(std::process::id() as i32, 4, buf.as_mut_ptr()) };
    buf[2 + 29]
}
#[cfg(not(target_os = "macos"))]
fn instructions() -> u64 {
    0
}

/// Run `f` `n` times and print one tab-separated row of per-run figures.
fn measure(name: &str, n: u64, mut f: impl FnMut()) {
    f(); // warm caches and lazy statics
    let (calls, instr, live) = (CALLS.load(Relaxed), instructions(), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    let start = Instant::now();
    for _ in 0..n {
        f();
    }
    let us = start.elapsed().as_secs_f64() * 1e6 / n as f64;
    let kinstr = (instructions() - instr) as f64 / 1e3 / n as f64;
    let calls = (CALLS.load(Relaxed) - calls) as f64 / n as f64;
    let peak = PEAK.load(Relaxed).saturating_sub(live) as f64 / 1024.0;
    println!("BENCH\t{name}\t{kinstr:.1}\t{calls:.0}\t{peak:.0}\t{us:.1}");
}

fn memory(name: &str, bytes: u64) {
    println!("MEM\t{name}\t{:.1}", bytes as f64 / 1024.0);
}

// ---------- fixtures ----------

/// Long enough for the start-up logo to settle, so every frame is at rest.
const LOGO: Duration = Duration::from_millis(2000);
const AREA: Rect = Rect { x: 0, y: 0, width: 160, height: 50 };

fn app(theme: &str) -> (App, Receiver<Msg>) {
    let (tx, rx) = mpsc::channel();
    let s = Settings { theme: theme.into(), download_dir: "/tmp/carrot-bench".into(), ..Default::default() };
    let mut a = App::new(s, tx, (AREA.width, AREA.height));
    a.paused = true;
    (a, rx)
}

fn fixtures() -> PathBuf {
    let dir = PathBuf::from(std::env::var("BENCH_DIR").expect("set BENCH_DIR to a scratch folder"));
    let conf = dir.join("config");
    // Safe: the bench runs alone, before any thread that reads the environment.
    unsafe {
        std::env::set_var("CARROT_CONFIG_DIR", &conf);
        std::env::set_var("CARROT_NO_ANIMATION", "1");
        std::env::set_var("PATH", "/usr/bin:/bin");
        std::env::set_var("UV_TOOL_DIR", &dir);
    }
    if conf.exists() {
        return dir;
    }
    let real = dir.join("saved clip.mp4");
    std::fs::create_dir_all(&conf).unwrap();
    std::fs::write(&real, "x").unwrap();
    let history: Vec<HistoryEntry> = (0..1000)
        .map(|i| {
            let path = if i % 3 == 0 { dir.join(format!("gone {i}.mp4")) } else { real.clone() };
            let mut e = HistoryEntry::new(&format!("Crossing the headland, part {i} · 岬"), &path.to_string_lossy(), "MP4 · best", &format!("https://youtu.be/v{i}"), if i % 5 == 0 { "convert" } else { "download" });
            e.when = 1_700_000_000.0 + i as f64 * 3600.0;
            e
        })
        .collect();
    library::history_save(&history).unwrap();
    let follow: Vec<Followed> = (0..40)
        .map(|i| Followed { url: format!("https://example.invalid/c{i}"), title: format!("Channel {i}"), kind: "video".into(), fmt: "mp4".into(), quality: "best".into(), extras: Default::default(), seen: vec![], new: vec![], checked: 0.0, error: String::new() })
        .collect();
    library::following_save(&follow);
    for i in 0..300 {
        let cues = (0..400).map(|c| Cue { start: c as f64 * 5.0, text: format!("So at Low Tide number {c} you walk around the headland and café {i} is on the left before the second marker") }).collect();
        crate::transcripts::save(&Transcript { id: format!("t{i}"), title: format!("Coast walk {i}"), path: real.to_string_lossy().into(), url: "https://youtu.be/x".into(), lang: "en".into(), cues });
    }
    let many = dir.join("many");
    std::fs::create_dir_all(&many).unwrap();
    for i in 0..3000 {
        std::fs::write(many.join(format!("Photo {i:04}.jpg")), "").unwrap();
    }
    dir
}

fn playlist(n: usize) -> Box<PlaylistInfo> {
    let entries = (0..n).map(|i| Entry { url: format!("https://www.youtube.com/watch?v=vid{i}"), id: format!("vid{i}"), title: format!("Pacific coast hike number {i}: tide pools, sea stacks and 灯台 at dawn"), duration: Some(300 + i as i64) }).collect();
    Box::new(PlaylistInfo { url: "https://www.youtube.com/playlist?list=PL1".into(), title: "Pacific coast hikes".into(), channel: "Coast".into(), entries, thumbnail: None, extractor: "YoutubeTab".into(), total: None })
}

/// A lookup shaped like YouTube's: 60 formats and captions in 150 languages.
fn video(n: usize) -> Box<VideoInfo> {
    let link = "https://example.invalid/videoplayback?".to_string() + &"key=0123456789abcdef&".repeat(35);
    let formats: Vec<_> = (0..60)
        .map(|i| {
            let audio = i % 6 == 0;
            serde_json::json!({"format_id": i.to_string(), "url": link, "vcodec": if audio { "none" } else if i % 2 == 0 { "avc1.64" } else { "vp9" }, "acodec": if audio { "mp4a.40.2" } else { "none" },
                "width": 256 * (1 + i % 8), "height": 144 * (1 + i % 8), "fps": 30 + 30 * (i % 2), "tbr": 100 * i, "abr": 128, "filesize": 1_000_000 * (i + 1), "ext": "mp4", "protocol": "https", "http_headers": {"User-Agent": "x", "Accept": "*/*"}})
        })
        .collect();
    let captions: serde_json::Map<String, serde_json::Value> = (0..150)
        .map(|l| (format!("l{l}"), ["json3", "srv1", "srv2", "srv3", "ttml", "vtt"].map(|e| serde_json::json!({"ext": e, "url": link, "name": "Language"})).to_vec().into()))
        .collect();
    let raw = serde_json::json!({"title": format!("Crossing the headland {n}"), "channel": "Coast", "duration": 1800.0, "upload_date": "20250301", "webpage_url": format!("https://www.youtube.com/watch?v=v{n}"),
        "channel_url": "https://www.youtube.com/@coast", "extractor_key": "Youtube", "formats": formats, "automatic_captions": captions});
    Box::new(probe::video_info(raw, "https://www.youtube.com/watch?v=v"))
}

fn jobs(a: &mut App) {
    for i in 0..30 {
        let mut j = Job::new(&format!("https://youtu.be/j{i}"), &format!("Pacific coast hike number {i}"), Choice::new("video", "mp4", "best"));
        (j.state, j.fraction) = match i % 5 {
            0 => (State::Downloading, Some(0.37)),
            1 => (State::Queued, Some(0.0)),
            2 => (State::Done, Some(1.0)),
            3 => (State::Failed, Some(0.2)),
            _ => (State::Converting, None),
        };
        j.status = "Downloading".into();
        j.speed = Some(5_100_000.0);
        j.eta = Some(64.0);
        if j.state == State::Done {
            j.filepath = Some(format!("/tmp/carrot-bench/hike {i}.mp4"));
        }
        if j.state == State::Failed {
            j.error = Some("ERROR: [youtube] abc: Unable to download webpage: timed out".into());
        }
        a.jobs.push(j);
    }
}

fn picture() -> image::RgbImage {
    image::RgbImage::from_fn(640, 360, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8]))
}

fn files(n: usize) -> Vec<FileInfo> {
    let video = local::Stream { codec: "hevc".into(), width: Some(3840), height: Some(2160), fps: Some(30.0), channels: None };
    (0..n)
        .map(|i| FileInfo { path: format!("/tmp/carrot-bench/IMG_{i:04}.mov").into(), media: Media::Video, container: "mov".into(), size: 40_000_000 + i as u64, duration: Some(61.0), video: Some(video.clone()), audio: None, sample_rate: None, reader: "ffmpeg".into() })
        .collect()
}

fn sites() -> Msg {
    Msg::Sites((0..1800).map(|i| (format!("{}{}site{i}", (b'a' + (i % 26) as u8) as char, if i % 2 == 0 { "" } else { "Z" }), i % 40 != 0)).collect())
}

/// Every screen worth looking at, by name, ready to draw.
fn screens(dir: &Path, theme: &str) -> Vec<(&'static str, App, Receiver<Msg>)> {
    let mut out = vec![];
    let mut add = |name, set: &dyn Fn(&mut App)| {
        let (mut a, rx) = app(theme);
        set(&mut a);
        out.push((name, a, rx));
    };
    add("empty", &|_| {});
    add("downloads", &jobs);
    add("video card", &|a| {
        a.card = Card::Video(video(1), String::new());
        a.thumb.set(Some(picture()));
        a.url.set("https://www.youtube.com/watch?v=v1");
        jobs(a);
    });
    add("history (1,000)", &|a| a.action("history"));
    add("following (40)", &|a| a.action("following"));
    add("playlist picker (500)", &|a| {
        let pl = playlist(500);
        a.picked = (0..250).collect();
        a.card = Card::Playlist(pl);
        a.action("pick");
    });
    add("sites (1,800)", &|a| {
        a.action("sites");
        a.handle(sites());
    });
    add("file picker (3,000)", &|a| a.push(Box::new(dialogs::FilePicker::new(dir.join("many"), false)), Purpose::Browse));
    add("caption search (200 hits)", &|a| {
        a.push(Box::new(dialogs::Search::new(&a.tx.clone())), Purpose::Search);
        a.handle(Msg::Transcripts(crate::transcripts::load_all().into_iter().take(20).collect()));
        a.on_paste("low tide");
    });
    add("convert dialog", &|a| {
        a.card = Card::Video(video(1), String::new());
        a.action("convert");
    });
    add("files (400)", &|a| {
        a.show_tab(Tab::Files);
        a.files.files = files(400);
    });
    add("settings", &|a| a.action("settings"));
    add("themes", &|a| a.action("themes"));
    out
}

fn key(code: KeyCode) -> Msg {
    Msg::Term(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

// ---------- entry points ----------

#[test]
#[ignore = "benchmark"]
fn run() {
    let dir = fixtures();
    let mut buf = Buffer::empty(AREA);
    let all = screens(&dir, "carrot");
    std::thread::sleep(LOGO);
    for (name, mut a, _rx) in all {
        measure(&format!("draw: {name}"), 60, || {
            buf.reset();
            a.render(&mut buf, AREA);
            std::hint::black_box(a.native_image());
        });
    }

    let (mut a, _rx) = app("carrot");
    a.push(Box::new(dialogs::Search::new(&a.tx.clone())), Purpose::Search);
    let before = LIVE.load(Relaxed);
    let lib = crate::transcripts::load_all();
    memory("300 transcripts loaded", LIVE.load(Relaxed) - before);
    PEAK.store(LIVE.load(Relaxed), Relaxed);
    a.handle(Msg::Transcripts(lib));
    memory("300 transcripts, peak once open", PEAK.load(Relaxed) - before);
    a.on_paste("nothing says thi");
    measure("key: caption search, 120,000 lines", 10, || {
        a.handle(key(KeyCode::Char('s')));
        a.handle(key(KeyCode::Backspace));
    });

    let (mut a, _rx) = app("carrot");
    a.action("sites");
    a.handle(sites());
    measure("key: sites list", 60, || {
        a.handle(key(KeyCode::Down));
    });

    measure("open: file picker (3,000)", 5, || {
        std::hint::black_box(dialogs::FilePicker::new(dir.join("many"), false));
    });

    let pl = playlist(500);
    measure("queue: 500-video playlist", 2, || {
        let (mut a, _rx) = app("carrot");
        a.picked = (0..500).collect();
        a.enqueue_playlist(&pl, Choice::new("video", "mp4", "best"));
        assert_eq!(a.jobs.len(), 500);
    });

    let (mut a, _rx) = app("carrot");
    let before = LIVE.load(Relaxed);
    let v = video(0);
    memory("one video lookup", LIVE.load(Relaxed) - before);
    drop(v);
    let before = LIVE.load(Relaxed);
    for i in 0..10 {
        a.card = Card::Video(video(i), String::new());
        a.action("download");
    }
    memory("10 videos queued", LIVE.load(Relaxed) - before);
    a.action("convert");
    memory("10 videos queued + convert open", LIVE.load(Relaxed) - before);
    a.modals.clear();
    for id in a.jobs.iter().map(|j| j.id).collect::<Vec<_>>() {
        a.job_finished(id, Ok("/tmp/carrot-bench/x.mp4".into()));
    }
    memory("10 videos finished", LIVE.load(Relaxed) - before);

    // A child that prints 40,000 progress lines, then one that exits at once.
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sh = |script: &str| {
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", script]);
        c
    };
    measure("child: 40,000 output lines", 3, || {
        let mut n = 0;
        let r = crate::engine::proc::run_lines(sh("/usr/bin/jot -b '[carrot] downloading|123456|999999|NA|51234.5|12|137' 40000"), &cancel, |_| n += 1);
        assert!(r.is_ok() && n == 40000);
    });
    measure("child: start to finish", 30, || {
        assert!(crate::engine::proc::run_lines(sh("echo hi"), &cancel, |_| {}).is_ok());
    });

    // The update check, against a saved copy of PyPI's answer on this machine.
    if let Ok(body) = std::env::var("BENCH_PYPI").map(|p| std::fs::read(p).unwrap()) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for s in server.incoming() {
                let mut s = s.unwrap();
                let _ = s.read(&mut [0; 2048]);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        measure("startup: read latest version from PyPI", 5, || {
            assert!(update::latest_from(&url).is_some());
        });
    }
}

#[test]
#[ignore = "writes frames for comparing builds"]
fn frames() {
    use std::fmt::Write;
    let dir = fixtures();
    let mut out = String::new();
    let all: Vec<_> = theme::themes().iter().map(|t| (t, screens(&dir, t.name))).collect();
    std::thread::sleep(LOGO);
    for (theme, screens) in all {
        for (name, mut a, _rx) in screens {
            // As drawn, further down the list, at the end, then in a small window.
            for (step, area) in [(None, AREA), (Some(KeyCode::PageDown), AREA), (Some(KeyCode::End), AREA), (None, Rect::new(0, 0, 70, 24))] {
                if let (Some(code), false) = (step, a.modals.is_empty()) {
                    a.handle(key(KeyCode::Tab));
                    a.handle(key(code));
                    a.handle(key(KeyCode::BackTab));
                }
                let mut buf = Buffer::empty(area);
                a.render(&mut buf, area);
                let _ = writeln!(out, "== {} {name} {step:?} {area:?}", theme.name);
                for (i, c) in buf.content.iter().enumerate() {
                    let _ = write!(out, "{}|{:?}|{:?}|{:?};", c.symbol(), c.fg, c.bg, c.modifier);
                    if i % area.width as usize == area.width as usize - 1 {
                        out.push('\n');
                    }
                }
                // Job ids count up across apps, the same in every build.
                let _ = writeln!(out, "{:?}", a.clicks);
            }
        }
    }
    std::fs::write(std::env::var("BENCH_OUT").expect("set BENCH_OUT to a file"), out).unwrap();
}
