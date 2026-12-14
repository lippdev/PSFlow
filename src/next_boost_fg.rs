use crate::i18n::{msg, tr};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub const CAPTURE_FIELDS: [&str; 6] = [
    "nextBoostHud",
    "nextBoostLowDelay",
    "sr",
    "videoSrQuality",
    "srTarget",
    "srMotion",
];
pub const FIRST_EXTERNAL: u32 = 9;
const REVIEWED_ENGINE: &str = "966998205b6e90e298badf6610b64f8eb345652d588a0b7fbcd3a2a779484375";
const HUD_REPORT_WAIT: Duration = Duration::from_secs(25);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub hud: bool,
    pub low_delay: bool,
    share_gpu: bool,
}

impl Options {
    pub fn from_settings(backend: u32, values: [f32; 6]) -> Self {
        let [hud, delay, sr, algorithm, target, motion] = values;
        // At 8K let DLSS feed Next Boost without real-time preemption from the interpolator.
        let automatic_dlss_8k = sr != 0. && algorithm == 0. && target == 2. && motion == 2.;
        Self {
            hud: hud != 0.,
            low_delay: delay != 0.,
            share_gpu: backend == 9 && automatic_dlss_8k && delay == 0.,
        }
    }
}

fn reviewed_engine(path: &Path) -> bool {
    fs::read(path).is_ok_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == REVIEWED_ENGINE)
}

fn capture_options(reviewed: bool, hud_installed: bool, options: Options) -> String {
    let queue = u8::from(!reviewed || !options.low_delay);
    let mut result = format!("queue={queue}\n");
    if reviewed {
        result.push_str(&format!(
            "link=0\nmulti_display=1\nhud_ai={}\n",
            u8::from(hud_installed && options.hud)
        ));
        if options.share_gpu {
            result.push_str("gpu_class=0\n");
        }
    }
    result
}

fn write_capture_config(
    path: &Path,
    hwnd: isize,
    multiplier: u32,
    generator: u32,
    capture: &str,
) -> std::io::Result<()> {
    let common = concat!(
        "mfg=1\nratio=0\nadaptive=0\nstill=1\n",
        "msm_ai=0\nmsm_search=1\ngpu=-1\nsync=2\n",
        "upscaler=0\ncapture_api=1\nwindow_mode=2\nsource=0\ndelay=0\n"
    );
    let owner = std::process::id();
    let triangles = u32::from(generator == 2);
    fs::write(
        path,
        format!(
            "counter=0\nhwnd={hwnd}\nowner={owner}\nmultiplier={multiplier}\ngenerator={generator}\nmsm_tri={triangles}\n{common}{capture}"
        ),
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Applied {
    #[default]
    Off,
    Waiting,
    Active,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Hud {
    #[default]
    Off,
    Waiting(Instant),
    NotConfirmed,
    Composed,
    Unavailable,
}

fn diagnostic(line: &str) -> Option<&str> {
    let (_, message) = line.split_once("  ")?;
    if message.starts_with("[window] another program is in front")
        || message.starts_with("[window] the window is minimised")
        || message.starts_with("[window] something covers the window")
    {
        return Some("capture paused");
    }
    if message.starts_with("[window] the game is in front again")
        || message.starts_with("[window] the window is back - output shown")
    {
        return Some("capture resumed");
    }
    (message.starts_with("[hud] SMHUD:")
        || message.starts_with("[hud] SMHUD is not available")
        || message.starts_with("[hud] SMHUD off")
        || message.starts_with("[dlssg] pacing: "))
    .then_some(message)
}

fn expected_wgc_source(mut parts: std::str::SplitWhitespace<'_>, hwnd: isize) -> bool {
    let actual = parts.next().and_then(|v| usize::from_str_radix(v, 16).ok());
    actual == Some(hwnd as usize) && hwnd != 0 && parts.nth(2) == Some("wgc")
}

pub fn requested_multiplier(backend: u32, multiplier: f32) -> u32 {
    if backend >= FIRST_EXTERNAL && multiplier >= 2. {
        multiplier as u32
    } else {
        0
    }
}

fn generator(backend: u32) -> Option<(u32, &'static str)> {
    match backend {
        9 => Some((2, "Next Boost FG")),
        10 => Some((0, "NVIDIA DLSS MFG")),
        11 => Some((1, "Intel XeSS MFG")),
        _ => None,
    }
}

pub fn runtime(backend: u32) -> Result<PathBuf, &'static str> {
    let exe = engine().ok_or("The Next Boost engine is missing from this installation.")?;
    let dir = exe.parent().unwrap();
    match backend {
        9 => Ok(exe),
        10 if dir.join("nvngx_dlssg.dll").is_file() => Ok(exe),
        11 if dir.join("xess/libxess_fg.dll").is_file() => Ok(exe),
        _ => Err("The Next Boost generator package is missing."),
    }
}

pub fn engine() -> Option<PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("framegen/engine/nvngx.dll");
    path.is_file().then_some(path)
}

#[derive(Default, Debug, Clone, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Starting,
    WaitingForFrames,
    CapturePaused,
    Rates {
        source: u32,
        output: u32,
    },
    Unavailable(&'static str),
    StartError(String),
    EngineError(String),
    Stopped,
}

impl Status {
    pub fn failed(&self) -> bool {
        matches!(
            self,
            Self::Unavailable(_) | Self::StartError(_) | Self::EngineError(_) | Self::Stopped
        )
    }

    pub fn label(&self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Starting => tr("Starting Next Boost…").into(),
            Self::WaitingForFrames => tr("Next Boost · waiting for frames").into(),
            Self::CapturePaused => {
                tr("Next Boost paused. Return to the video window to resume.").into()
            }
            Self::Rates { source, output } => format!("Next Boost · {source} → {output} FPS"),
            Self::Unavailable(key) => tr(key).into(),
            Self::StartError(error) => msg!("Could not start Next Boost: {e}", e = error),
            Self::EngineError(error) => msg!("Next Boost error · {detail}", detail = error),
            Self::Stopped => tr("Next Boost stopped. Turn it off and back on to retry.").into(),
        }
    }
}

#[derive(Default)]
pub struct NextBoostFg {
    child: Option<Child>,
    config_file: Option<PathBuf>,
    lines: Option<Receiver<String>>,
    diagnostics: Option<Receiver<String>>,
    requested: u32,
    options: Options,
    hud: Hud,
    low_delay: Applied,
    balanced_fallback: bool,
    capture_hwnd: isize,
    source_confirmed: bool,
    backend: u32,
    stopping: Option<Instant>,
    pub status: Status,
    pub applied_multiplier: u32,
}

impl NextBoostFg {
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }
    fn request_changed(&self, wanted: u32, backend: u32, options: Options) -> bool {
        self.requested != wanted
            || (wanted > 0 && (backend != self.backend || options != self.options))
    }
    pub fn blocks_pause(
        &self,
        wanted: u32,
        backend: u32,
        options: Options,
        available: impl FnOnce() -> bool,
    ) -> bool {
        self.child.is_some()
            || (wanted > 0 && self.request_changed(wanted, backend, options) && available())
    }

    pub fn hud_status(&self, requested: bool, backend: u32, multiplier: f32) -> &'static str {
        if !requested {
            return if self.options.hud && self.child.is_some() {
                tr("Turning off · restarting capture")
            } else {
                ""
            };
        }
        if multiplier <= 1. {
            return tr("Requested · generation is off");
        }
        if !self.options.hud || backend != self.backend || self.stopping.is_some() {
            return tr("Requested · next capture");
        }
        match self.hud {
            Hud::Off => tr("Requested · no active capture"),
            Hud::Waiting(_) => tr("Requested · waiting for the engine"),
            Hud::NotConfirmed => tr("Requested · composition unconfirmed"),
            Hud::Composed => tr("Applied · engine confirmed composition"),
            Hud::Unavailable => tr("Unavailable for this capture"),
        }
    }

    pub fn queue_status(&self) -> &'static str {
        if self.balanced_fallback {
            return tr("Late frames · using the balanced queue");
        }
        match self.low_delay {
            Applied::Off => "",
            Applied::Waiting => tr("Low-latency queue requested · awaiting confirmation"),
            Applied::Active => tr("Low-latency queue active · Queue 0"),
            Applied::Unavailable => tr("Low-latency queue unavailable · using the default queue"),
        }
    }

    fn accept_diagnostic(&mut self, message: &str) {
        if !self.status.failed() {
            match message {
                "capture paused" => {
                    self.status = Status::CapturePaused;
                }
                "capture resumed" if self.status == Status::CapturePaused => {
                    self.status = Status::WaitingForFrames;
                }
                _ => {}
            }
        }
        if self.hud != Hud::Off && self.hud != Hud::Unavailable {
            if message.starts_with("[hud] SMHUD is not available")
                || message.starts_with("[hud] SMHUD off")
                || (message.starts_with("[hud] SMHUD:") && message.contains("the HUD is not kept"))
            {
                self.hud = Hud::Unavailable;
            } else if self.source_confirmed
                && self.applied_multiplier > 1
                && message
                    .strip_prefix("[hud] SMHUD: ")
                    .and_then(|line| line.split_once(" pairs, "))
                    .and_then(|(_, line)| line.split_once(" frames in between with the HUD kept"))
                    .and_then(|(count, _)| count.parse::<u32>().ok())
                    .is_some_and(|count| count > 0)
            {
                self.hud = Hud::Composed;
            }
        }
        if self.source_confirmed
            && matches!(self.low_delay, Applied::Waiting | Applied::Active)
            && message.starts_with("[dlssg] pacing: ")
            && message.contains("(Queue target 0)")
        {
            self.low_delay = Applied::Active;
            // The engine reports about five seconds per window. Ignore short startup samples.
            if let Some((_, counts)) = message.split_once("(Queue target 0), ")
                && let Some((counts, _)) = counts.split_once(" pairs came late")
                && let Some((late, total)) = counts.split_once(" of ")
                && let (Ok(late), Ok(total)) = (late.parse::<u32>(), total.parse::<u32>())
                && total >= 100
                && late <= total
                && late >= total.div_ceil(4)
            {
                self.balanced_fallback = true;
            }
        }
    }

    fn update_hud_deadline(&mut self, now: Instant) {
        if let Hud::Waiting(since) = self.hud
            && now.saturating_duration_since(since) >= HUD_REPORT_WAIT
        {
            self.hud = Hud::NotConfirmed;
        }
    }
    fn start(
        &mut self,
        root: &Path,
        hwnd: isize,
        multiplier: u32,
        backend: u32,
    ) -> Result<(), Status> {
        self.applied_multiplier = 0;
        let exe = runtime(backend).map_err(Status::Unavailable)?;
        let (code, name) = generator(backend).ok_or(Status::Unavailable("Unknown generator"))?;
        if hwnd == 0 {
            return Err(Status::Unavailable("The video window is unavailable."));
        }
        let reviewed = reviewed_engine(&exe);
        let hud_installed = ["ai/smhud.onnx", "ai/DirectML.dll", "ai/onnxruntime.dll"]
            .iter()
            .all(|file| exe.parent().unwrap().join(file).is_file());
        let hud = match (self.options.hud, reviewed && hud_installed) {
            (false, _) => Hud::Off,
            (true, true) => Hud::Waiting(Instant::now()),
            (true, false) => Hud::Unavailable,
        };
        let low_delay = match (self.options.low_delay, reviewed) {
            (false, _) => Applied::Off,
            (true, true) => Applied::Waiting,
            (true, false) => Applied::Unavailable,
        };
        let verbose = reviewed;
        let capture = capture_options(reviewed, hud_installed, self.options);
        let cfg = root.join(format!("next-boost-fg-{}.cfg", std::process::id()));
        write_capture_config(&cfg, hwnd, multiplier, code, &capture)
            .map_err(|e| Status::StartError(e.to_string()))?;
        self.config_file = Some(cfg.clone());
        let mut command = Command::new(&exe);
        if verbose {
            command.arg("--verbose");
        }
        if matches!(hud, Hud::Waiting(_)) || low_delay == Applied::Waiting {
            command
                .env_remove("SM_HUD_NOSHOW")
                .env_remove("SM_HUD_SHOW");
        }
        let mut child = command
            .current_dir(exe.parent().unwrap())
            .arg("--config")
            .arg(cfg)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if verbose {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .spawn()
            .map_err(|e| Status::StartError(e.to_string()))?;
        self.hud = hud;
        self.low_delay = low_delay;
        self.capture_hwnd = hwnd;
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        let (diag_tx, diag_rx) = mpsc::sync_channel(16);
        if let Some(stderr) = child.stderr.take() {
            thread::spawn(move || {
                for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                    if let Some(message) = diagnostic(&String::from_utf8_lossy(&line)) {
                        let _ = diag_tx.try_send(message.trim_end().to_owned());
                    }
                }
            });
        }
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        unsafe { super::portal_motion_pid(child.id()) };
        super::session_event(&format!(
            "next-boost generator={name} pid={} reviewedEngine={} hudRequested={} queueRequested={}",
            child.id(),
            reviewed,
            matches!(hud, Hud::Waiting(_)),
            if self.low_delay == Applied::Waiting {
                0
            } else {
                1
            }
        ));
        self.child = Some(child);
        self.lines = Some(rx);
        self.diagnostics = Some(diag_rx);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(pipe) = self.child.as_mut().and_then(|c| c.stdin.take()) {
            let _ = writeln!(&pipe, "stop");
            self.stopping = Some(Instant::now());
        }
        self.hud = Hud::Off;
        self.low_delay = Applied::Off;
        self.source_confirmed = false;
    }

    // Called on the session tick. Wait for the previous overlay to leave before reopening.
    pub fn tick(
        &mut self,
        root: &Path,
        hwnd: isize,
        session_multiplier: u32,
        backend: u32,
        mut options: Options,
    ) -> bool {
        if session_multiplier == 0 || !options.low_delay || backend != self.backend {
            self.balanced_fallback = false;
        }
        if self.balanced_fallback {
            options.low_delay = false;
        }
        // PiP suspends capture by withholding the window, while the session keeps its queue policy.
        let wanted = if hwnd == 0 { 0 } else { session_multiplier };
        let changed = self.request_changed(wanted, backend, options)
            || (wanted > 0 && self.child.is_some() && hwnd != self.capture_hwnd);
        if self.child.is_none() && !changed {
            return false;
        }
        let before = self.status.clone();
        let before_pid = self.pid();
        let before_options = (self.hud, self.low_delay);
        let mut wrong_source = false;
        if let Some(lines) = self
            .lines
            .as_ref()
            .filter(|_| self.stopping.is_none() && !changed)
        {
            for line in lines.try_iter() {
                if line.starts_with("@fps ")
                    || line.starts_with("@mfg ")
                    || line.starts_with("@error ")
                    || line.starts_with("@source ")
                {
                    super::session_event(&format!("next-boost {line}"));
                }
                let mut parts = line.split_whitespace();
                match parts.next() {
                    Some("@source") => {
                        self.source_confirmed = expected_wgc_source(parts, self.capture_hwnd);
                        if !self.source_confirmed {
                            wrong_source = true;
                            break;
                        }
                    }
                    Some("@fps") if !self.status.failed() => {
                        if let (Some(base), Some(out)) = (parts.next(), parts.next()) {
                            self.status = match (base.parse::<u32>(), out.parse::<u32>()) {
                                (Ok(source), Ok(output)) => Status::Rates { source, output },
                                _ if self.status == Status::CapturePaused => Status::CapturePaused,
                                _ => Status::WaitingForFrames,
                            };
                        }
                    }
                    Some("@mfg") if !line.contains("unavailable") && !self.status.failed() => {
                        self.applied_multiplier =
                            parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                        if self.applied_multiplier <= 1 && self.hud == Hud::Composed {
                            self.hud = Hud::NotConfirmed;
                        }
                    }
                    Some("@error") | Some("@mfg")
                        if line.starts_with("@error") || line.starts_with("@mfg unavailable") =>
                    {
                        self.applied_multiplier = 0;
                        if self.options.hud {
                            self.hud = Hud::Unavailable;
                        }
                        self.low_delay = Applied::Off;
                        self.status = Status::EngineError(line.trim_start_matches('@').to_owned());
                    }
                    _ => {}
                }
            }
        }
        if wrong_source {
            self.status = Status::Unavailable(
                "Next Boost error · the WGC source is not the PSFlow video window.",
            );
            self.applied_multiplier = 0;
            self.stop();
        }
        if self.stopping.is_none() && !changed {
            for _ in 0..16 {
                let Some(line) = self.diagnostics.as_ref().and_then(|rx| rx.try_recv().ok()) else {
                    break;
                };
                super::session_event(&format!("next-boost {line}"));
                self.accept_diagnostic(&line);
            }
            self.update_hud_deadline(Instant::now());
        }
        if let Some(child) = &mut self.child {
            if self
                .stopping
                .is_some_and(|t| t.elapsed() > Duration::from_secs(5))
            {
                let _ = child.kill();
            }
            if let Ok(Some(_)) = child.try_wait() {
                if self.stopping.take().is_none() && !self.status.failed() {
                    self.status = Status::Stopped;
                }
                self.applied_multiplier = 0;
                unsafe { super::portal_motion_pid(0) };
                self.child = None;
                self.lines = None;
                self.diagnostics = None;
                if self.hud != Hud::Unavailable {
                    self.hud = Hud::Off;
                }
                self.low_delay = Applied::Off;
                self.source_confirmed = false;
            }
        }
        if changed {
            self.stop();
            if self.child.is_none() || wanted == 0 {
                self.requested = wanted;
                self.options = options;
                self.backend = backend;
                self.status = if wanted == 0 {
                    Status::Idle
                } else {
                    self.start(root, hwnd, wanted, backend)
                        .err()
                        .unwrap_or(Status::Starting)
                };
            } else if self.stopping.is_some() {
                self.requested = 0;
            }
        }
        before != self.status
            || before_pid != self.pid()
            || before_options != (self.hud, self.low_delay)
    }
}

impl Drop for NextBoostFg {
    fn drop(&mut self) {
        self.stop();
        if let Some(mut child) = self.child.take() {
            let until = Instant::now() + Duration::from_secs(5);
            while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
                thread::sleep(Duration::from_millis(25));
            }
            if matches!(child.try_wait(), Ok(None)) {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Some(file) = &self.config_file {
            let _ = fs::remove_file(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counter_format_does_not_restart_a_running_capture() {
        let mut fg = NextBoostFg::default();
        fg.backend = 9;
        fg.requested = 2;
        let options = |changed: &str| {
            Options::from_settings(
                9,
                CAPTURE_FIELDS.map(|path| if path == changed { 1. } else { 0. }),
            )
        };
        fg.options = options("");
        assert!(!fg.request_changed(2, 9, options("finalFpsOnly")));
        assert!(fg.request_changed(2, 9, options("nextBoostLowDelay")));
    }

    #[test]
    fn hidden_output_clears_rates_and_resume_waits_for_new_frames() {
        let mut fg = NextBoostFg::default();
        fg.status = Status::Rates {
            source: 60,
            output: 120,
        };
        fg.accept_diagnostic(
            diagnostic("12:00  [window] another program is in front (some window) - output hidden")
                .unwrap(),
        );
        assert_eq!(fg.status, Status::CapturePaused);
        fg.accept_diagnostic(
            diagnostic("12:01  [window] the game is in front again - frames are made again")
                .unwrap(),
        );
        assert_eq!(fg.status, Status::WaitingForFrames);
    }

    #[test]
    fn reviewed_engine_keeps_visible_video_running_on_another_monitor() {
        assert!(
            capture_options(true, false, Options::default())
                .lines()
                .any(|v| v == "multi_display=1")
        );
        assert!(!capture_options(false, false, Options::default()).contains("multi_display"));
    }

    #[test]
    fn external_generators_use_next_boost_protocol_ids() {
        assert_eq!(generator(8), None);
        assert_eq!(generator(9), Some((2, "Next Boost FG")));
        assert_eq!(generator(10), Some((0, "NVIDIA DLSS MFG")));
        assert_eq!(generator(11), Some((1, "Intel XeSS MFG")));
    }

    #[test]
    fn balanced_capture_shares_gpu_only_with_automatic_8k_dlss() {
        let settings = [0., 0., 1., 0., 2., 2.];
        let requests_normal = |backend, values, reviewed| {
            capture_options(reviewed, true, Options::from_settings(backend, values))
                .lines()
                .any(|line| line == "gpu_class=0")
        };
        assert!(requests_normal(9, settings, true));
        assert!(!requests_normal(9, settings, false));
        for generator in [4, 10, 11] {
            assert!(!requests_normal(generator, settings, true));
        }
        for (index, value) in [(1, 1.), (2, 0.), (3, 5.), (4, 1.), (5, 1.)] {
            let mut changed = settings;
            changed[index] = value;
            assert!(!requests_normal(9, changed, true));
        }
    }

    #[test]
    fn missing_capture_target_never_starts_a_picker() {
        let mut motion = NextBoostFg::default();
        let options = Options::default();
        assert!(!motion.tick(Path::new("."), 0, 4, 9, options));
        assert!(motion.child.is_none());
        assert!(!motion.tick(Path::new("."), 0, 4, 9, options));
        assert!(!motion.tick(Path::new("."), 0, 0, 9, options));
        assert_eq!(motion.status, Status::Idle);
    }

    #[test]
    fn suspending_capture_keeps_queue_recovery_until_disabled_or_reconfigured() {
        let options = Options {
            low_delay: true,
            ..Options::default()
        };
        let mut motion = NextBoostFg::default();
        motion.backend = 9;
        motion.requested = 2;
        motion.balanced_fallback = true;
        motion.tick(Path::new("."), 0, 2, 9, options);
        assert_eq!(motion.status, Status::Idle);
        assert_eq!(motion.requested, 0);
        assert!(motion.balanced_fallback);
        assert!(!motion.options.low_delay);
        for (multiplier, backend, low_delay) in [(0, 9, true), (2, 10, true), (2, 9, false)] {
            motion.balanced_fallback = true;
            motion.tick(
                Path::new("."),
                0,
                multiplier,
                backend,
                Options {
                    low_delay,
                    ..options
                },
            );
            assert!(!motion.balanced_fallback);
        }
    }

    #[test]
    fn only_an_external_generator_above_one_requests_capture() {
        assert_eq!(requested_multiplier(4, 2.), 0);
        assert_eq!(requested_multiplier(9, 1.), 0);
        assert_eq!(requested_multiplier(9, 2.), 2);
    }

    #[test]
    fn only_a_pending_request_with_a_runtime_blocks_pause_before_spawn() {
        let mut motion = NextBoostFg::default();
        let options = Options::default();
        assert!(motion.blocks_pause(2, 9, options, || true));
        assert!(!motion.blocks_pause(2, 9, options, || false));
        assert!(!motion.blocks_pause(0, 9, options, || panic!("capture is off")));
        motion.requested = 2;
        motion.backend = 9;
        assert!(!motion.blocks_pause(2, 9, options, || panic!("unchanged request")));
        assert!(motion.blocks_pause(3, 9, options, || true));
        assert!(motion.blocks_pause(
            2,
            9,
            Options {
                hud: true,
                ..options
            },
            || true
        ));
    }

    #[test]
    fn engine_config_preserves_old_defaults_and_only_requests_reviewed_features() {
        let on = Options {
            hud: true,
            low_delay: true,
            ..Options::default()
        };
        assert_eq!(capture_options(false, true, on), "queue=1\n");
        assert_eq!(
            capture_options(true, false, on),
            "queue=0\nlink=0\nmulti_display=1\nhud_ai=0\n"
        );
        assert_eq!(
            capture_options(true, true, on),
            "queue=0\nlink=0\nmulti_display=1\nhud_ai=1\n"
        );
        assert_eq!(
            capture_options(true, true, Options::default()),
            "queue=1\nlink=0\nmulti_display=1\nhud_ai=0\n"
        );
    }

    #[test]
    fn config_written_for_next_boost_fg_keeps_a_single_wgc_window() {
        let folder =
            std::env::temp_dir().join(format!("psflow-next-boost-fg-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let file = folder.join("next-boost-fg.cfg");
        for (name, options) in [
            ("off", Options::default()),
            (
                "hud",
                Options {
                    hud: true,
                    ..Options::default()
                },
            ),
            (
                "queue",
                Options {
                    low_delay: true,
                    ..Options::default()
                },
            ),
        ] {
            let capture = capture_options(true, true, options);
            assert_eq!(
                capture,
                format!(
                    "queue={}\nlink=0\nmulti_display=1\nhud_ai={}\n",
                    u8::from(!options.low_delay),
                    u8::from(options.hud)
                )
            );
            write_capture_config(&file, 0x1234, 2, generator(9).unwrap().0, &capture).unwrap();
            let actual = fs::read_to_string(&file).unwrap();
            let lines: Vec<_> = actual.lines().collect();
            for required in [
                "hwnd=4660",
                "multiplier=2",
                "generator=2",
                "counter=0",
                "msm_tri=1",
                "mfg=1",
                "capture_api=1",
                "source=0",
                "window_mode=2",
                "sync=2",
                "link=0",
            ] {
                assert_eq!(
                    lines.iter().filter(|&&line| line == required).count(),
                    1,
                    "{required}"
                );
            }
            if let Some(path) = std::env::var_os("VELORANR_QA_CONFIG_DIR") {
                fs::copy(&file, Path::new(&path).join(format!("{name}.cfg"))).unwrap();
            }
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn low_delay_recovers_from_the_recorded_overload_only() {
        let mut motion = NextBoostFg::default();
        motion.source_confirmed = true;
        motion.low_delay = Applied::Active;
        motion.accept_diagnostic("[dlssg] pacing: test (Queue target 0), 3 of 301 pairs came late, 0 frames in between passed over");
        assert!(!motion.balanced_fallback);
        motion.accept_diagnostic("[dlssg] pacing: test (Queue target 0), 108 of 274 pairs came late, 8 frames in between passed over");
        assert!(motion.balanced_fallback);
    }

    #[test]
    fn settings_are_applied_only_on_evidence_of_composition_and_queue() {
        let mut motion = NextBoostFg::default();
        let waiting = Hud::Waiting(Instant::now());
        motion.hud = waiting;
        motion.low_delay = Applied::Waiting;
        let shown = "[hud] SMHUD: 18 pairs, 11 frames in between with the HUD kept; handing the network its work";
        motion.accept_diagnostic(shown);
        assert_eq!(motion.hud, waiting);
        motion.source_confirmed = true;
        motion.accept_diagnostic(shown);
        assert_eq!(motion.hud, waiting);
        motion.applied_multiplier = 2;
        motion.accept_diagnostic("[hud] SMHUD on GPU: the HUD found once a pair");
        motion.accept_diagnostic("[hud] SMHUD: 18 pairs, 0 frames in between with the HUD kept");
        assert_eq!(motion.hud, waiting);
        motion.accept_diagnostic(shown);
        assert_eq!(motion.hud, Hud::Composed);
        motion.accept_diagnostic(
            "[hud] SMHUD is not available (its run) - frames in between go without it",
        );
        assert_eq!(motion.hud, Hud::Unavailable);
        motion.accept_diagnostic(
            "[dlssg] pacing: every frame 22.1 ms after its moment (Queue target 1)",
        );
        assert_eq!(motion.low_delay, Applied::Waiting);
        motion.accept_diagnostic(
            "[dlssg] pacing: every frame 14.1 ms after its moment (Queue target 0)",
        );
        assert_eq!(motion.low_delay, Applied::Active);
    }

    #[test]
    fn dlss_hud_waiting_is_not_success_and_startup_failure_is_visible() {
        let now = Instant::now();
        let mut motion = NextBoostFg::default();
        motion.backend = 10;
        motion.options.hud = true;
        motion.hud = Hud::Waiting(now);
        motion.update_hud_deadline(now + HUD_REPORT_WAIT);
        assert_eq!(
            motion.hud_status(true, 10, 2.),
            "Requested · composition unconfirmed"
        );
        assert_eq!(motion.hud_status(false, 10, 2.), "");
        assert_eq!(motion.hud_status(true, 9, 2.), "Requested · next capture");
        motion.accept_diagnostic("[hud] SMHUD is not available (DirectML)");
        assert_eq!(
            motion.hud_status(true, 10, 2.),
            "Unavailable for this capture"
        );
        motion.stop();
        assert_ne!(motion.hud, Hud::Composed);
    }

    #[test]
    fn dlss_mfg_hud_config_does_not_change_queue_or_choose_a_different_generator() {
        let folder =
            std::env::temp_dir().join(format!("psflow-dlss-hud-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        for (name, hud) in [("dlss-off", false), ("dlss-hud", true)] {
            let file = folder.join(format!("{name}.cfg"));
            let options = Options {
                hud,
                ..Options::default()
            };
            write_capture_config(
                &file,
                0x1234,
                2,
                generator(10).unwrap().0,
                &capture_options(true, true, options),
            )
            .unwrap();
            let contents = fs::read_to_string(&file).unwrap();
            for line in [
                "generator=0",
                "counter=0",
                "capture_api=1",
                "sync=2",
                "hwnd=4660",
                "queue=1",
                "link=0",
            ] {
                assert!(contents.lines().any(|actual| actual == line), "{line}");
            }
            assert!(
                contents
                    .lines()
                    .any(|line| line == if hud { "hud_ai=1" } else { "hud_ai=0" })
            );
            if let Some(path) = std::env::var_os("VELORANR_QA_CONFIG_DIR") {
                fs::copy(&file, Path::new(&path).join(format!("{name}.cfg"))).unwrap();
            }
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn capture_ack_must_match_the_requested_window_and_api() {
        let owns_source = |line: &str| expected_wgc_source(line.split_whitespace(), 0x13ab);
        assert!(owns_source("13AB 1920 1080 wgc window"));
        assert!(!owns_source("13AC 1920 1080 wgc window"));
        assert!(!owns_source("13AB 1920 1080 dxgi screen"));
        assert!(!owns_source("13AB 1920 1080 dlss5 window"));
        assert!(!owns_source("13AB 1920 1080"));
    }
}
