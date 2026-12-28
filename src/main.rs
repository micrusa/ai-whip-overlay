mod detector;
mod renderer;
mod x11_overlay;

use std::collections::HashMap;
use std::ffi::c_int;
use std::fs::{self, File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use detector::ActivityDetector;
use renderer::WhipSceneRenderer;
use x11_overlay::{get_monitor_geometry, CachedFrame, X11ShapedOverlay};

const LOCK_PATH: &str = "/tmp/ai-whip-overlay.lock";
const PID_PATH: &str = "/tmp/ai-whip-overlay.pid";

const SIGINT: c_int = 2;
const SIGTERM: c_int = 15;
const LOCK_EX: c_int = 2;
const LOCK_NB: c_int = 4;

static RUNNING: AtomicBool = AtomicBool::new(true);

extern "C" {
    fn signal(sig: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn flock(fd: c_int, operation: c_int) -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

extern "C" fn handle_signal(_sig: c_int) {
    RUNNING.store(false, Ordering::SeqCst);
}

#[derive(Copy, Clone, Eq, PartialEq, Hash)]
enum TargetMode {
    Antigravity,
    Codex,
    Both,
}

impl TargetMode {
    fn from_targets(targets: &[&str]) -> Option<Self> {
        let has_agy = targets.contains(&"antigravity");
        let has_codex = targets.contains(&"codex");
        match (has_agy, has_codex) {
            (true, true) => Some(Self::Both),
            (true, false) => Some(Self::Antigravity),
            (false, true) => Some(Self::Codex),
            (false, false) => None,
        }
    }

    fn as_slice(self) -> &'static [&'static str] {
        match self {
            Self::Antigravity => &["antigravity"],
            Self::Codex => &["codex"],
            Self::Both => &["antigravity", "codex"],
        }
    }

    /// Loop duration covering a full seamless cycle (1 whip for single, 2 alternating whips for both).
    fn loop_duration(self) -> f64 {
        match self {
            Self::Both => 0.68 * 2.0,
            Self::Antigravity | Self::Codex => 0.86,
        }
    }
}

#[derive(Debug)]
struct Args {
    demo: Option<String>,
    seconds: f64,
    scale: f64,
    fps: u32,
    margin_x: i32,
    margin_y: i32,
    monitor: Option<String>,
    snooze_minutes: u64,
    stop: bool,
    replace: bool,
    preview_png: Option<String>,
    export_frames: Option<String>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            demo: None,
            seconds: 0.0,
            scale: 1.0,
            fps: 15,
            margin_x: 20,
            margin_y: 20,
            monitor: None,
            snooze_minutes: 30,
            stop: false,
            replace: false,
            preview_png: None,
            export_frames: None,
        }
    }
}

fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--demo" => args.demo = it.next(),
            "--seconds" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.seconds = v;
                }
            }
            "--scale" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.scale = v;
                }
            }
            "--fps" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.fps = v;
                }
            }
            "--margin-x" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.margin_x = v;
                }
            }
            "--margin-y" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.margin_y = v;
                }
            }
            "--monitor" => args.monitor = it.next(),
            "--snooze-minutes" => {
                if let Some(v) = it.next().and_then(|s| s.parse().ok()) {
                    args.snooze_minutes = v;
                }
            }
            "--stop" => args.stop = true,
            "--replace" => args.replace = true,
            "--preview-png" => args.preview_png = it.next(),
            "--export-frames" => args.export_frames = it.next(),
            "-h" | "--help" => {
                println!(
                    "ai-whip-overlay (Rust, pre-rendered X11 Pixmap cache)\n\
                     Uso: ai-whip-overlay [opciones]\n\
                     \n\
                     Interacción con clic sobre el overlay:\n\
                       - Doble clic (2x): oculta el overlay durante 30 minutos (--snooze-minutes)\n\
                       - Triple clic (3x): detiene el servicio hasta el próximo reinicio\n\
                     \n\
                     Opciones:\n\
                       --demo [antigravity|codex|both|cycle]\n\
                       --seconds N\n\
                       --scale F (default 1.0)\n\
                       --fps N (default 15)\n\
                       --margin-x N --margin-y N\n\
                       --monitor NOMBRE\n\
                       --snooze-minutes N (default 30)\n\
                       --replace | --stop | --preview-png PATH"
                );
                process::exit(0);
            }
            _ => {}
        }
    }
    args
}

fn stop_existing() -> bool {
    let pid: c_int = match fs::read_to_string(PID_PATH)
        .ok()
        .and_then(|s| s.trim().parse().ok())
    {
        Some(p) if p > 0 => p,
        _ => return false,
    };
    unsafe {
        if kill(pid, SIGTERM) != 0 {
            return false;
        }
        for _ in 0..25 {
            thread::sleep(Duration::from_millis(40));
            if kill(pid, 0) != 0 {
                break;
            }
        }
    }
    true
}

fn acquire_single_instance(replace: bool) -> File {
    if replace {
        stop_existing();
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(LOCK_PATH)
        .expect("No se pudo abrir el lockfile");
    let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) };
    if rc != 0 {
        eprintln!("ai-whip-overlay ya está ejecutándose. Usa --replace o --stop.");
        process::exit(1);
    }
    let _ = fs::write(PID_PATH, process::id().to_string());
    file
}

fn demo_mode(mode: &str, elapsed: f64) -> TargetMode {
    match mode {
        "antigravity" => TargetMode::Antigravity,
        "codex" => TargetMode::Codex,
        "both" => TargetMode::Both,
        _ => match ((elapsed / 3.0) as usize) % 3 {
            0 => TargetMode::Antigravity,
            1 => TargetMode::Codex,
            _ => TargetMode::Both,
        },
    }
}

fn build_mode_frames(
    mode: TargetMode,
    fps: u32,
    renderer: &WhipSceneRenderer,
    overlay: &mut X11ShapedOverlay,
) -> Vec<CachedFrame> {
    let loop_dur = mode.loop_duration();
    let frame_count = ((loop_dur * (fps as f64)).round() as usize).max(8);
    let targets = mode.as_slice();
    let mut frames = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let t = (i as f64) * (loop_dur / (frame_count as f64));
        let (bgra, w, h) = renderer.render_bgra(t, targets);
        frames.push(overlay.upload_frame(&bgra, w, h));
    }
    frames
}

fn main() {
    let args = parse_args();

    if args.stop {
        if stop_existing() {
            println!("Overlay detenido.");
        } else {
            println!("No había ninguna instancia activa.");
        }
        return;
    }

    let renderer = WhipSceneRenderer::new(args.scale);

    if let Some(ref png_path) = args.preview_png {
        let targets: Vec<&str> = match args.demo.as_deref() {
            Some("antigravity") => vec!["antigravity"],
            Some("codex") => vec!["codex"],
            _ => vec!["antigravity", "codex"],
        };
        let cycle_dur = if targets.len() >= 2 { 0.68 } else { 0.86 };
        if let Err(e) = renderer.render_png(cycle_dur * 0.60, &targets, png_path) {
            eprintln!("{e}");
            process::exit(1);
        }
        println!("Saved preview to {png_path}");
        return;
    }

    if let Some(ref frames_dir) = args.export_frames {
        let mode = match args.demo.as_deref() {
            Some("antigravity") => TargetMode::Antigravity,
            Some("codex") => TargetMode::Codex,
            _ => TargetMode::Both,
        };
        let targets = mode.as_slice();
        let dur = mode.loop_duration();
        let fps = args.fps.clamp(8, 30);
        let count = ((dur * (fps as f64)).round() as usize).max(1);
        if let Err(e) = fs::create_dir_all(frames_dir) {
            eprintln!("{e}");
            process::exit(1);
        }
        for i in 0..count {
            let t = (i as f64 / count as f64) * dur;
            let path = format!("{frames_dir}/frame_{i:03}.png");
            if let Err(e) = renderer.render_png(t, targets, &path) {
                eprintln!("{e}");
                process::exit(1);
            }
        }
        println!("Exported {count} frames to {frames_dir}");
        return;
    }

    let _lock_file = if args.demo.is_none() {
        Some(acquire_single_instance(args.replace))
    } else {
        None
    };

    unsafe {
        signal(SIGINT, handle_signal);
        signal(SIGTERM, handle_signal);
    }

    let fps = args.fps.clamp(8, 30);
    let (mut mon_x, mut mon_y, mut mon_w, mut mon_h) =
        get_monitor_geometry(args.monitor.as_deref());
    let (init_w, init_h) = renderer.canvas_size(&["antigravity"]);
    let init_x = mon_x + (mon_w as i32) - (init_w as i32) - args.margin_x;
    let init_y = mon_y + (mon_h as i32) - (init_h as i32) - args.margin_y;

    let mut overlay = match X11ShapedOverlay::new(init_w, init_h, init_x, init_y) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            process::exit(1);
        }
    };

    let mut detector = ActivityDetector::new(1.2);
    let frame_dt = Duration::from_secs_f64(1.0 / (fps as f64));
    let click_window = Duration::from_millis(450);
    let snooze_duration = Duration::from_secs(args.snooze_minutes.saturating_mul(60));

    let mut frame_cache: HashMap<TargetMode, Vec<CachedFrame>> = HashMap::new();
    let mut frame_idx: usize = 0;
    let mut last_mode: Option<TargetMode> = None;

    let start_t = Instant::now();
    let mut last_poll_t = start_t - Duration::from_secs(2);
    let mut last_mon_check_t = start_t;
    let mut active_mode: Option<TargetMode> = None;

    let mut click_count: u32 = 0;
    let mut last_click: Option<Instant> = None;
    let mut snooze_until: Option<Instant> = None;

    while RUNNING.load(Ordering::SeqCst) {
        let now = Instant::now();
        let elapsed = now.duration_since(start_t).as_secs_f64();
        if args.seconds > 0.0 && elapsed >= args.seconds {
            break;
        }

        // Process X11 left clicks on the drawn overlay
        let new_clicks = overlay.poll_left_clicks();
        if new_clicks > 0 {
            click_count = click_count.saturating_add(new_clicks);
            last_click = Some(now);
            if click_count >= 3 {
                // Triple click: stop service cleanly until next reboot
                overlay.hide();
                break;
            }
        }

        if let Some(lc) = last_click {
            if now.duration_since(lc) >= click_window {
                if click_count == 2 {
                    // Double click: snooze for 30 minutes
                    snooze_until = Some(now + snooze_duration);
                    overlay.hide();
                }
                click_count = 0;
                last_click = None;
            }
        }

        if let Some(until) = snooze_until {
            if now < until {
                overlay.hide();
                thread::sleep(Duration::from_millis(500));
                continue;
            } else {
                snooze_until = None;
            }
        }

        // Refresh monitor geometry every 30s
        if now.duration_since(last_mon_check_t) >= Duration::from_secs(30) {
            let (mx, my, mw, mh) = get_monitor_geometry(args.monitor.as_deref());
            mon_x = mx;
            mon_y = my;
            mon_w = mw;
            mon_h = mh;
            last_mon_check_t = now;
        }

        let current_mode = if let Some(ref mode) = args.demo {
            Some(demo_mode(mode, elapsed))
        } else {
            if now.duration_since(last_poll_t) >= Duration::from_millis(800) {
                let targets = detector.poll();
                active_mode = TargetMode::from_targets(&targets);
                last_poll_t = now;
            }
            active_mode
        };

        if let Some(mode) = current_mode {
            if last_mode != Some(mode) {
                frame_idx = 0;
                last_mode = Some(mode);
            }

            let frames = frame_cache
                .entry(mode)
                .or_insert_with(|| build_mode_frames(mode, fps, &renderer, &mut overlay));
            let frame = frames[frame_idx % frames.len()];
            frame_idx = frame_idx.wrapping_add(1);

            let win_x = mon_x + (mon_w as i32) - (frame.width as i32) - args.margin_x;
            let win_y = mon_y + (mon_h as i32) - (frame.height as i32) - args.margin_y;
            overlay.move_resize(win_x, win_y, frame.width, frame.height);
            overlay.present_cached(&frame);
            overlay.show();

            let spent = Instant::now().duration_since(now);
            if spent + Duration::from_millis(2) < frame_dt {
                thread::sleep(frame_dt - spent);
            }
        } else {
            last_mode = None;
            overlay.hide();
            thread::sleep(Duration::from_millis(500));
        }
    }

    overlay.hide();
    if _lock_file.is_some() && Path::new(PID_PATH).exists() {
        let _ = fs::remove_file(PID_PATH);
    }
}
