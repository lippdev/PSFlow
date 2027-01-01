#![windows_subsystem = "windows"]
mod cadence;
mod chrome;
mod connection_wave;
mod discovery;
mod distribution;
mod hardware;
mod i18n;
mod next_boost_fg;
mod pairing;
mod player;
mod preferences;
mod quality;
mod setup;
mod stream_video;
mod typography;
mod updates;

use i18n::{msg, tr};
use typography::TrackedText;

const BACKGROUND: u32 = 0x0e1011;
const PANEL: u32 = 0x191b1d;
const TEXT: u32 = 0xf5f4f1;
const MUTED: u32 = 0xabaeb4;
const SUBTLE: u32 = 0x8b8d96;
const BUTTON: u32 = 0x222528;
const BUTTON_HOVER: u32 = 0x303238;
const ACCENT: u32 = 0xbfa5ff;
const ACCENT_HOVER: u32 = 0xd5c3ff;
const BORDER: u32 = 0x37393e;
const CONTROL_BORDER: u32 = 0x3a3d46;
const FOCUS: u32 = ACCENT;
const QUICK_WIDTH: i32 = 352;
const COMPACT_SIDEBAR: f32 = 232.;
const DESKTOP_SIDEBAR: f32 = 252.;
const EDGE: i32 = 14;
const DISPLAY_FONT: &str = "PSFlow Bricolage";
const BODY_FONT: &str = "PSFlow Source Sans";
const MONO_FONT: &str = "JetBrains Mono";
const ACCENT_INK: u32 = 0x0b0c0e;
const BITRATES: [u32; 9] = [1, 5, 10, 15, 20, 30, 50, 80, 100];
const DEFAULT_BITRATE: u32 = 15;
const DEFAULT_FG_TOGGLE_MULTIPLIER: f32 = 2.;
const PIP_OLD_BRIDGE: &str = "This video engine does not support picture-in-picture.";
use gpui::{prelude::*, *};
use player::{PipRect, PipTick, PlaybackPause, Presentation};
use quality::ResetScope;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use setup::PairStep;
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::PathBuf, rc::Rc, time::Duration};
unsafe extern "C" {
    fn portal_login(media: *mut c_void, pin: *const std::ffi::c_char);
    fn portal_new(parent: isize, log: *const u16) -> *mut c_void;
    fn portal_free(media: *mut c_void);
    fn portal_open_video(
        media: *mut c_void,
        file: *const u16,
        wake: bool,
        bitrate_kbps: u32,
        height: u32,
        codec: u32,
    ) -> i32;
    fn portal_preview(media: *mut c_void, file: *const u16) -> bool;
    fn portal_capture_window(media: *mut c_void) -> isize;
    fn portal_stop(media: *mut c_void);
    fn portal_motion_pid(pid: u32);
    fn portal_cancel_measure();
    fn portal_attach_panel(media: *mut c_void, panel: isize);
    fn portal_panel(media: *mut c_void, open: bool, width: i32, height: i32);
    fn portal_event(event: *const std::ffi::c_char);
    fn portal_stretch(media: *mut c_void, enabled: bool);
    fn portal_player_edge(media: *mut c_void, previous: i32) -> i32;
    fn portal_floating_panel(media: *mut c_void, edge: i32, width: i32, height: i32);
    fn portal_pointer_x(media: *mut c_void) -> i32;
    fn portal_tick(media: *mut c_void, width: i32, show: bool) -> i32;
    fn portal_quality(media: *mut c_void, values: *const f32, count: usize) -> bool;
}
fn submit_quality(media: *mut c_void, values: &[f32]) -> bool {
    let values = quality::native_values(values);
    unsafe { portal_quality(media, values.as_ptr(), values.len()) }
}

fn session_event(message: &str) {
    if let Ok(text) = std::ffi::CString::new(message) {
        unsafe { portal_event(text.as_ptr()) };
    }
}
struct Media(*mut c_void);
impl Drop for Media {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { portal_free(self.0) }
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Login,
    Stream,
    Network,
    About,
    Session,
    Pair,
    Quality,
    Dlss,
    FrameGen,
}
#[derive(Clone, Copy)]
enum Action {
    StreamVideo(stream_video::Control, usize),
    CaptureCadence,
    OpenReport,
    CloseQuick,
    OpenQuick,
    PinQuick,
    TogglePip,
    ToggleStretch,
    TogglePause,
    Fullscreen,
    Login,
    Scan,
    ScanNetwork,
    LocalVideo,
    SelectConsole(usize),
    Page(Page),
    AccountHelp,
    ToggleFg,
    OpenMenu(chrome::MenuSpec),
    ChooseSetting(usize, f32),
    PairStep(PairStep),
    ContinuePair,
    TogglePairHelp,
    ToggleEffectGroup(&'static str),
    ShowFilterTab(usize),
    ShowNrLayer(usize),
    Pair,
    Connect,
    Stop,
    Wake,
    Change(usize, f32),
    Bitrate(u32),
    Language(usize),
    AskReset(ResetScope),
    AskUnlink,
    Confirm,
    Cancel,
    Update(updates::Command),
    GithubFeedback,
}

#[derive(Clone, Copy)]
enum Confirmation {
    Reset(ResetScope),
    Unlink(preferences::SavedProfile),
}

struct Portal {
    updates: updates::Updates,
    connection_wave: Entity<connection_wave::ConnectionWave>,
    next_boost_fg: next_boost_fg::NextBoostFg,
    pending_internal: Option<f32>,
    media: Rc<Media>,
    local_preview: bool,
    presentation: Presentation,
    pip_tick: Option<PipTick>,
    playback_pause: Option<PlaybackPause>,
    pip_rect: Option<PipRect>,
    player_edge: i32,
    stretch: bool,
    profile: PathBuf,
    quality_file: PathBuf,
    bitrate_file: PathBuf,
    stream_video: stream_video::StreamVideo,
    language_file: PathBuf,
    bitrate: u32,
    main_window: WindowHandle<Portal>,
    fullscreen: bool,
    feedback: Option<(usize, std::time::Instant)>,
    feedback_text: String,
    connection_unstable: bool,
    reception_reader: Option<player::ReadReception>,
    reception: Option<player::ReceptionStats>,
    capturing: bool,
    report: Option<PathBuf>,
    capture_message: String,
    quick_open: bool,
    quick_motion: chrome::ReversibleMotion,
    quick_hwnd: isize,
    quick_focus: FocusHandle,
    quick_close_focus: FocusHandle,
    quick_focus_pending: bool,
    quick_scroll: ScrollHandle,
    pinned: bool,
    leave_at: Option<std::time::Instant>,
    previous_x: i32,
    previous_multiplier: f32,
    menu: Option<chrome::Menu>,
    closing_menu: Option<chrome::Menu>,
    popup_motion: chrome::ReversibleMotion,
    menu_focus: FocusHandle,
    chrome: chrome::Motion,
    chrome_page: Option<Page>,
    session_chrome: chrome::Session,
    expanded_effects: std::collections::BTreeSet<&'static str>,
    filter_tab: usize,
    nr_layer: usize,
    quality_query: String,
    pair_step: PairStep,
    pair_help_open: bool,
    hardware: hardware::Hardware,
    fields: Vec<quality::Field>,
    next_boost_option_indices: [usize; 7],
    values: Vec<f32>,
    page: Page,
    inputs: [String; 3],
    busy: bool,
    status: i32,
    effect_status: i32,
    reflex_active: bool,
    anti_lag_active: bool,
    notice: String,
    pip_notice: bool,
    confirmation: Option<Confirmation>,
    focus: FocusHandle,
    dialog_focus: FocusHandle,
    cancel_focus: FocusHandle,
    input_focus: [FocusHandle; 3],
    bitrate_focus: FocusHandle,
    search_focus: FocusHandle,
    discovery: discovery::State,
}
impl Page {
    fn is_dialog(self) -> bool {
        matches!(self, Self::Pair | Self::Login)
    }
}

impl Portal {
    fn new(window: &Window, cx: &mut Context<Self>) -> Self {
        let handle = HasWindowHandle::window_handle(window).unwrap();
        let RawWindowHandle::Win32(hwnd) = handle.as_raw() else {
            unreachable!()
        };
        let preview = std::env::args_os().skip(1).collect::<Vec<_>>();
        let preview = match preview.as_slice() {
            [flag, path] if flag == "--test-video" => Some(PathBuf::from(path)),
            _ => None,
        };
        let profile_override = std::env::var_os("PSFLOW_PROFILE_DIR").map(PathBuf::from);
        let default_dir = || PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA"));
        let profile_dir = profile_override
            .clone()
            .unwrap_or_else(|| default_dir().join("PortalPS5"));
        let language_file = profile_dir.join("language.txt");
        i18n::load(&language_file);
        let root = if preview.is_some() {
            profile_override.map_or_else(
                || default_dir().join("VeloraNR-test-video"),
                |dir| dir.join("test-video"),
            )
        } else {
            profile_dir
        };
        let mut notice = std::fs::create_dir_all(&root)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        let profile = root.join("console.dat");
        let quality_file = root.join("quality.json");
        let bitrate_file = root.join("bitrate.txt");
        let bitrate = std::fs::read_to_string(&bitrate_file)
            .ok()
            .and_then(|value| value.trim().parse().ok())
            .filter(|value| BITRATES.contains(value))
            .unwrap_or(DEFAULT_BITRATE);
        let mut stream_video = stream_video::StreamVideo::defaults();
        let mut stretch = false;
        let fields = quality::schema();
        let mut values: Vec<_> = fields.iter().map(|f| f.initial).collect();
        let media = Media(unsafe {
            portal_new(
                hwnd.hwnd.get(),
                root.join("stream.log")
                    .as_os_str()
                    .encode_wide()
                    .chain(Some(0))
                    .collect::<Vec<_>>()
                    .as_ptr(),
            )
        });
        let hardware = hardware::Hardware::detect();
        if media.0.is_null() {
            notice = tr("The video surface is unavailable.").into()
        } else {
            if let Ok(saved) = preferences::read_quality(&quality_file) {
                stream_video.load(&saved);
                stretch = saved.get("player.stretch").and_then(|v| v.as_f64()) == Some(1.);
                unsafe { portal_stretch(media.0, stretch) };
                for (value, field) in values.iter_mut().zip(&fields) {
                    if let Some(v) = saved.get(field.path).and_then(|entry| entry.as_f64()) {
                        *value = v as f32;
                    }
                }
            }
            hardware.normalize(&fields, &mut values);
            if !submit_quality(media.0, &values) {
                values = fields.iter().map(|f| f.initial).collect();
                hardware.normalize(&fields, &mut values);
                if !submit_quality(media.0, &values) {
                    notice = tr("The engine rejected the initial settings.").into();
                }
            }
        }
        if let Some(path) = &preview {
            let file: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            if media.0.is_null()
                || !path.is_file()
                || !unsafe { portal_preview(media.0, file.as_ptr()) }
            {
                notice = tr("Could not open the test video.").into();
            }
        }
        let backend_index = fields
            .iter()
            .position(|f| f.path == "frameGenerationBackend")
            .unwrap();
        let multiplier_index = fields.iter().position(|f| f.path == "multiplier").unwrap();
        let next_boost_option_indices = [
            "finalFpsOnly",
            "nextBoostHud",
            "nextBoostLowDelay",
            "sr",
            "videoSrQuality",
            "srTarget",
            "srMotion",
        ]
        .map(|path| fields.iter().position(|f| f.path == path).unwrap());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let Some(panel) = this
                    .update(cx, |p, cx| {
                        if !p.media.0.is_null() {
                            let playing = p.presentation == Presentation::Player
                                && !p.connection_wave.read(cx).phase.confirming()
                                && p.presentation.shows_video(p.status);
                            if playing {
                                let x = unsafe { portal_pointer_x(p.media.0) };
                                let pip_notice = p.pip_notice;
                                let open = if p.pinned
                                    || p.menu
                                        .as_ref()
                                        .is_some_and(|menu| menu.window != p.main_window.into())
                                    || p.quick_focus_pending
                                    || (p.quick_open && player::panel_is_active(p.quick_hwnd))
                                {
                                    p.leave_at = None;
                                    true
                                } else if p.quick_open && !(0..QUICK_WIDTH).contains(&x) {
                                    p.leave_at
                                        .get_or_insert_with(std::time::Instant::now)
                                        .elapsed()
                                        < Duration::from_millis(if pip_notice { 5000 } else { 260 })
                                } else {
                                    p.leave_at = None;
                                    p.quick_open
                                        || ((0..EDGE).contains(&x)
                                            && !(0..EDGE).contains(&p.previous_x))
                                };
                                p.previous_x = x;
                                if open != p.quick_open {
                                    p.set_quick_open(open, chrome::animations_enabled());
                                    if !open && pip_notice {
                                        p.notice.clear();
                                        p.pip_notice = false;
                                    }
                                    cx.notify();
                                }
                            } else {
                                p.set_quick_open(false, false);
                                if p.menu
                                    .as_ref()
                                    .is_some_and(|menu| menu.window != p.main_window.into())
                                {
                                    p.menu = None;
                                    cx.notify();
                                }
                                p.quick_focus_pending = false;
                                p.pinned = false;
                                p.leave_at = None;
                                p.previous_x = -1;
                            }
                            let drawer_width = p.quick_motion.width(std::time::Instant::now());
                            let drawer_visible = p.quick_open || drawer_width > 0;
                            let warning = p.connection_unstable
                                && (playing
                                    || (p.presentation == Presentation::Pip
                                        && p.pip_rect.is_some()))
                                && !p.modal_open();
                            let feedback = playing && !p.feedback_text.is_empty();
                            let edge = if playing && !drawer_visible && !p.modal_open() {
                                unsafe { portal_player_edge(p.media.0, p.player_edge) }
                            } else {
                                0
                            };
                            if edge != p.player_edge {
                                p.player_edge = edge;
                                cx.notify();
                            }
                            let panel = (
                                Rc::clone(&p.media),
                                (playing && drawer_visible) || warning || feedback,
                                if drawer_visible {
                                    drawer_width.max(1)
                                } else if warning && p.feedback_text.is_empty() {
                                    158
                                } else if p.feedback_text.is_empty() {
                                    100
                                } else {
                                    QUICK_WIDTH
                                },
                                if drawer_visible {
                                    0
                                } else {
                                    i32::from(warning) * 38 + i32::from(feedback) * 48
                                },
                                p.quick_focus_pending.then_some(p.quick_hwnd),
                                edge,
                            );
                            let sidebar = if playing && p.pinned { QUICK_WIDTH } else { 0 };
                            let show = p.presentation.shows_video(p.status);
                            let state = unsafe {
                                if let (Presentation::Pip, Some(tick)) =
                                    (p.presentation, p.pip_tick)
                                {
                                    if p.next_boost_fg.pid().is_some() {
                                        // Keep the capture HWND top-level until its owner exits.
                                        portal_tick(p.media.0, 0, false)
                                    } else if let Some(rect) = p.pip_rect {
                                        tick(
                                            p.media.0,
                                            rect.x,
                                            rect.y,
                                            rect.width,
                                            rect.height,
                                            show && !p.modal_open(),
                                        )
                                    } else {
                                        tick(p.media.0, 0, 0, 0, 0, false)
                                    }
                                } else {
                                    portal_tick(p.media.0, sidebar, playing && !p.modal_open())
                                }
                            };
                            let native_fg_active = state & (1 << 22) != 0;
                            p.reflex_active = state & (1 << 31) != 0;
                            let connection_unstable = state & (1 << 28) != 0;
                            if connection_unstable != p.connection_unstable {
                                p.connection_unstable = connection_unstable;
                                cx.notify();
                            }
                            let effects = ((state & 0x0fff_ff00) >> 8) | ((state >> 30 & 1) << 20);
                            let reception_updated = state & (1 << 29) != 0;
                            p.anti_lag_active = state & 0x80 != 0;
                            let state = state & 0x7f;
                            if reception_updated || (state != 2 && p.reception.is_some()) {
                                let sample = if state == 2 && !p.local_preview {
                                    p.reception_reader.and_then(|read| {
                                        let mut sample = player::ReceptionStats::default();
                                        unsafe { read(p.media.0, &mut sample) }.then_some(sample)
                                    })
                                } else {
                                    None
                                };
                                if p.reception != sample {
                                    p.reception = sample;
                                    if p.quick_open {
                                        cx.notify();
                                    }
                                }
                            }
                            let phase = p.connection_wave.read(cx).phase;
                            if state != p.status || phase.confirming() {
                                let next =
                                    if !p.local_preview && p.presentation == Presentation::Player {
                                        phase.observe(
                                            state,
                                            std::time::Instant::now(),
                                            chrome::animations_enabled(),
                                        )
                                    } else {
                                        connection_wave::Phase::Ready
                                    };
                                connection_wave::ConnectionWave::set(&p.connection_wave, next, cx);
                                if phase.confirming() != next.confirming() {
                                    cx.notify();
                                }
                            }
                            let backend = p.values[backend_index] as u32;
                            let multiplier = if p.presentation.shows_video(state) {
                                next_boost_fg::requested_multiplier(
                                    backend,
                                    p.values[multiplier_index],
                                )
                            } else {
                                0
                            };
                            let hwnd = if multiplier > 0
                                && playing
                                && p.pending_internal.is_none()
                                && p.presentation.opens_capture(state)
                                && p.status == 2
                                && effects & 15 <= 1
                                && !native_fg_active
                            {
                                unsafe { portal_capture_window(p.media.0) }
                            } else {
                                0
                            };
                            let options = p.next_boost_options(backend);
                            if p.next_boost_fg
                                .tick(&root, hwnd, multiplier, backend, options)
                            {
                                cx.notify();
                            }
                            if p.next_boost_fg.pid().is_none()
                                && let Some(target) = p.pending_internal.take()
                            {
                                let delta = (target - p.values[backend_index])
                                    / p.fields[backend_index].step;
                                p.change_setting(backend_index, delta, cx);
                                cx.notify();
                            }
                            if effects != p.effect_status {
                                p.effect_status = effects;
                                cx.notify();
                            }
                            if let Some((i, started)) = p.feedback {
                                let message = p.applied_feedback(i, started.elapsed());
                                if p.feedback_text != message {
                                    session_event(&format!(
                                        "effect={} status={message}",
                                        p.fields[i].path
                                    ));
                                    p.feedback_text = message;
                                    cx.notify();
                                }
                                if !playing || started.elapsed() >= Duration::from_secs(8) {
                                    cx.notify();
                                    p.feedback = None;
                                    p.feedback_text.clear();
                                }
                            }
                            if state != p.status {
                                p.status = state;
                                if state == 7 {
                                    p.confirmation = None;
                                    p.page = Page::Login;
                                    p.inputs[2].clear();
                                } else if p.page == Page::Login {
                                    p.page = Page::Stream;
                                    p.presentation = Presentation::Player;
                                } else if p.presentation == Presentation::Pip
                                    && !matches!(state, 1..=3)
                                {
                                    p.presentation = Presentation::Hidden;
                                }
                                cx.notify();
                            }
                            Some(panel)
                        } else {
                            None
                        }
                    })
                    .ok()
                else {
                    break;
                };
                if let Some((media, show, width, height, focus, edge)) = panel {
                    unsafe {
                        if edge != 0 {
                            portal_floating_panel(
                                media.0,
                                edge,
                                if edge == 1 { 440 } else { 450 },
                                48 + height,
                            );
                        } else {
                            portal_panel(media.0, show, width, height);
                        }
                    };
                    if let Some(panel) = focus
                        && player::finish_panel_focus_request(panel, hwnd.hwnd.get())
                    {
                        let _ = this.update(cx, |p, _| p.quick_focus_pending = false);
                    }
                }
            }
        })
        .detach();
        let mut portal = Self {
            updates: Default::default(),
            connection_wave: cx.new(|_| connection_wave::ConnectionWave::new()),
            next_boost_fg: Default::default(),
            pending_internal: None,
            media: Rc::new(media),
            local_preview: preview.is_some(),
            presentation: if preview.is_some() {
                Presentation::Player
            } else {
                Presentation::Hidden
            },
            pip_tick: player::pip_tick(),
            playback_pause: player::playback_pause(),
            pip_rect: None,
            player_edge: 0,
            stretch,
            profile,
            quality_file,
            bitrate_file,
            stream_video,
            language_file,
            bitrate,
            main_window: window.window_handle().downcast().unwrap(),
            fullscreen: false,
            feedback: None,
            feedback_text: String::new(),
            connection_unstable: false,
            reception_reader: player::reception_reader(),
            reception: None,
            capturing: false,
            report: None,
            capture_message: String::new(),
            quick_open: false,
            quick_motion: Default::default(),
            quick_hwnd: 0,
            quick_focus: cx.focus_handle(),
            quick_close_focus: cx.focus_handle().tab_stop(true),
            quick_focus_pending: false,
            quick_scroll: ScrollHandle::new(),
            pinned: false,
            leave_at: None,
            previous_x: -1,
            previous_multiplier: DEFAULT_FG_TOGGLE_MULTIPLIER,
            menu: None,
            closing_menu: None,
            popup_motion: Default::default(),
            menu_focus: cx.focus_handle().tab_stop(false),
            chrome: chrome::Motion::default(),
            chrome_page: None,
            session_chrome: chrome::Session::Idle,
            expanded_effects: Default::default(),
            filter_tab: usize::from(!hardware.has_hdr()),
            nr_layer: 0,
            quality_query: String::new(),
            pair_step: PairStep::Search,
            pair_help_open: false,
            hardware,
            fields,
            next_boost_option_indices,
            values,
            page: if preview.is_some() {
                Page::Stream
            } else {
                Page::Session
            },
            inputs: Default::default(),
            busy: false,
            status: 0,
            effect_status: 0,
            reflex_active: false,
            anti_lag_active: false,
            notice,
            pip_notice: false,
            confirmation: None,
            focus: cx.focus_handle().tab_stop(false),
            dialog_focus: cx.focus_handle().tab_stop(false),
            cancel_focus: cx.focus_handle().tab_stop(true),
            input_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            bitrate_focus: cx.focus_handle().tab_stop(true),
            search_focus: cx.focus_handle().tab_stop(true),
            discovery: discovery::State::Searching,
        };
        if preview.is_none() {
            portal.scan(cx);
            portal.start_update_checks(cx);
        }
        portal
    }
    fn scan(&mut self, cx: &mut Context<Self>) {
        self.discovery = discovery::State::Searching;
        let task = cx.background_executor().spawn(async { discovery::scan() });
        cx.spawn(async move |this, cx| {
            let results = task.await;
            let _ = this.update(cx, |portal, cx| {
                portal.discovery = results;
                cx.notify();
            });
        })
        .detach();
    }

    fn set_quick_open(&mut self, open: bool, animate: bool) {
        self.quick_open = open;
        self.quick_motion
            .set_open(open, animate, std::time::Instant::now());
    }

    fn open_local_video(&self, cx: &mut Context<Self>) {
        if matches!(self.status, 1..=5) {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Test local video").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.first() else {
                return;
            };
            let _ = this.update(cx, |portal, cx| {
                if matches!(portal.status, 1..=5) {
                    return;
                }
                let result = std::env::current_exe().and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg("--test-video")
                        .arg(path)
                        .spawn()
                });
                if let Err(error) = result {
                    portal.notice = msg!("Could not start the video test: {error}", error = error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn act(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        if let Action::OpenMenu(spec) = action {
            if !self.modal_open() && !self.busy {
                self.toggle_menu(spec, w, cx);
            }
            return;
        }
        self.close_menu(
            w,
            matches!(
                action,
                Action::Bitrate(_)
                    | Action::StreamVideo(..)
                    | Action::ChooseSetting(..)
                    | Action::Language(_)
            ),
        );
        if Window::window_handle(w) != self.main_window.into() {
            let main = self.main_window;
            cx.defer(move |cx| {
                let _ = main.update(cx, |p, w, cx| p.act(action, w, cx));
            });
            return;
        }
        if self.page == Page::Pair && self.busy {
            return;
        }
        if self.confirmation.is_some() && !matches!(action, Action::Confirm | Action::Cancel) {
            return;
        }
        if let Action::Update(command) = action {
            self.update_action(command, w, cx);
            return;
        }
        if self.updates.dialog {
            return;
        }
        self.notice.clear();
        self.pip_notice = false;
        let file: Vec<u16> = self
            .profile
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        let action = if let Action::ChooseSetting(i, value) = action {
            Action::Change(i, (value - self.values[i]) / self.fields[i].step)
        } else if matches!(action, Action::ToggleFg) {
            let i = self
                .fields
                .iter()
                .position(|f| f.path == "multiplier")
                .unwrap();
            Action::Change(
                i,
                if self.values[i] > 1. {
                    self.previous_multiplier = self.values[i];
                    1. - self.values[i]
                } else {
                    self.previous_multiplier - 1.
                },
            )
        } else {
            action
        };
        match action {
            Action::ToggleFg | Action::ChooseSetting(..) | Action::Update(_) => unreachable!(),
            Action::GithubFeedback => {
                let url = distribution::feedback_url(
                    env!("CARGO_PKG_VERSION"),
                    &i18n::current().code,
                    tr("PSFlow feedback"),
                    tr("What happened, and what did you expect?"),
                );
                cx.open_url(url.as_str());
            }
            Action::Language(index) => match i18n::select(&self.language_file, index) {
                Ok(()) => {
                    self.feedback = None;
                    self.feedback_text.clear();
                    self.capture_message.clear();
                    player::update_panel_title(self.quick_hwnd);
                }
                Err(error) => {
                    self.notice = msg!("Could not save the language: {error}", error = error)
                }
            },
            Action::CaptureCadence => {
                if self.capturing {
                    return;
                }
                let root = self.quality_file.parent().unwrap().to_owned();
                let sidecar = self.next_boost_fg.pid();
                self.capturing = true;
                self.capture_message.clear();
                session_event(&format!(
                    "capture=start rendererPid={} sidecarPid={sidecar:?}",
                    std::process::id()
                ));
                let work = cx
                    .background_executor()
                    .spawn(async move { cadence::capture(&root, sidecar) });
                cx.spawn(async move |this, cx| {
                    let result = work.await;
                    let _ = this.update(cx, |p, cx| {
                        p.capturing = false;
                        match result {
                            Ok((path, lost)) => {
                                session_event(&format!("capture=saved path={}", path.display()));
                                p.report = Some(path);
                                p.capture_message = if lost == 0 {
                                    tr("Measurement complete").into()
                                } else {
                                    msg!("Partial capture · {lost} events lost", lost = lost)
                                };
                            }
                            Err(e) => {
                                session_event(&format!("capture=failed error={e}"));
                                p.capture_message = e;
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Action::OpenReport => {
                if let Some(dir) = &self.report {
                    cx.open_with_system(dir);
                }
            }
            Action::PinQuick => {
                self.pinned = !self.pinned;
                self.leave_at = None;
            }
            Action::OpenQuick => {
                self.set_quick_open(
                    true,
                    self.chrome.pointer_input() && chrome::animations_enabled(),
                );
                self.quick_focus_pending = true;
            }
            Action::CloseQuick => {
                self.pinned = false;
                self.set_quick_open(
                    false,
                    self.chrome.pointer_input() && chrome::animations_enabled(),
                );
                self.quick_focus_pending = false;
                if let Ok(handle) = HasWindowHandle::window_handle(&*w)
                    && let RawWindowHandle::Win32(main) = handle.as_raw()
                {
                    player::return_panel_focus(self.quick_hwnd, main.hwnd.get());
                }
                self.focus.focus(w);
            }
            Action::ToggleStretch => {
                let next = !self.stretch;
                match preferences::quality_json(
                    &self.quality_file,
                    [("player.stretch", f32::from(next))].into_iter(),
                )
                .and_then(|bytes| preferences::write_atomic(&self.quality_file, &bytes))
                {
                    Ok(()) => {
                        self.stretch = next;
                        unsafe { portal_stretch(self.media.0, next) };
                    }
                    Err(err) => self.notice = msg!("Could not save settings: {e}", e = err),
                }
            }
            Action::TogglePause => {
                if self.can_pause()
                    && let Some(pause) = self.playback_pause
                    && !unsafe { pause(self.media.0, self.status == 2) }
                {
                    self.notice = tr("The engine could not change the playback state.").into();
                }
            }
            Action::TogglePip => {
                if self.presentation == Presentation::Pip {
                    self.act(Action::Page(Page::Stream), w, cx);
                    return;
                }
                if self.pip_tick.is_none() {
                    session_event("presentation=pip-unavailable reason=missing-export");
                    self.pip_notice = true;
                    self.notice = tr(PIP_OLD_BRIDGE).into();
                    self.leave_at = None;
                    self.set_quick_open(true, false);
                } else {
                    let size = w.viewport_size();
                    let rect = PipRect::for_client(
                        f32::from(size.width) as i32,
                        f32::from(size.height) as i32,
                    );
                    let next = self.presentation.enter_pip(rect.is_some(), self.status);
                    if next == Presentation::Pip {
                        if w.is_fullscreen() {
                            w.toggle_fullscreen();
                        }
                        self.presentation = next;
                        self.pip_rect = rect;
                        self.page = Page::Session;
                        self.notice.clear();
                        self.pinned = false;
                        self.set_quick_open(false, false);
                        self.focus.focus(w);
                        session_event("presentation=pip");
                    } else {
                        self.notice =
                            tr("Picture-in-picture needs a playing video and space in the window.")
                                .into();
                    }
                }
            }
            Action::Fullscreen => {
                if self.presentation == Presentation::Pip {
                    self.presentation = Presentation::Player;
                    self.page = Page::Stream;
                    self.pip_rect = None;
                    session_event("presentation=player");
                }
                w.toggle_fullscreen();
                self.set_quick_open(self.pinned, false);
                self.focus.focus(w);
            }
            Action::OpenMenu(_) => unreachable!(),
            Action::PairStep(step) => {
                if self.page != Page::Pair {
                    self.inputs[0].clear();
                    self.inputs[2].clear();
                }
                self.page = Page::Pair;
                self.pair_step = step;
                self.pair_help_open = false;
                self.focus_dialog(w);
            }
            Action::ContinuePair => {
                if setup::valid_address(&self.inputs[0]) {
                    self.act(Action::PairStep(PairStep::Credentials), w, cx);
                    return;
                }
                self.notice = tr("Enter the PS5’s IP address or hostname.").into();
            }
            Action::TogglePairHelp => self.pair_help_open = !self.pair_help_open,
            Action::ToggleEffectGroup(group) => {
                if !self.expanded_effects.remove(group) {
                    self.expanded_effects.insert(group);
                }
            }
            Action::ShowFilterTab(tab) => self.filter_tab = tab,
            Action::ShowNrLayer(layer) => self.nr_layer = layer,
            Action::AccountHelp => cx.open_url("https://pyrosoft.pro/psnid/"),
            Action::LocalVideo => self.open_local_video(cx),
            Action::Scan | Action::ScanNetwork => {
                if matches!(action, Action::ScanNetwork) {
                    self.act(Action::Page(Page::Network), w, cx);
                }
                if !matches!(self.discovery, discovery::State::Searching) {
                    self.scan(cx);
                }
            }
            Action::SelectConsole(index) => {
                if !self.busy
                    && let discovery::State::Found(consoles) = &self.discovery
                    && let Some(console) = consoles.get(index)
                {
                    self.inputs[0].clone_from(&console.address);
                    self.inputs[2].clear();
                    self.page = Page::Pair;
                    self.pair_step = PairStep::Credentials;
                    self.pair_help_open = false;
                    self.focus_dialog(w);
                }
            }
            Action::Page(page) => {
                if page == Page::Dlss && self.hardware.nr == 0 {
                    return;
                }
                let was_dialog = self.page.is_dialog();
                if self.page == Page::Stream && page != Page::Stream && w.is_fullscreen() {
                    w.toggle_fullscreen();
                }
                if page == Page::Pair {
                    self.inputs[0].clear();
                    self.inputs[2].clear();
                    self.pair_step = PairStep::Search;
                    self.pair_help_open = false;
                }
                if page != self.page {
                    self.quality_query.clear();
                }
                if page == Page::Stream {
                    if self.status == 1 && !self.local_preview {
                        connection_wave::ConnectionWave::set(
                            &self.connection_wave,
                            connection_wave::Phase::Loading,
                            cx,
                        );
                    }
                    if self.presentation == Presentation::Pip {
                        session_event("presentation=player");
                    }
                    self.presentation = Presentation::Player;
                    self.pip_rect = None;
                } else if self.presentation == Presentation::Player && self.page == Page::Stream {
                    self.presentation = Presentation::Hidden;
                    connection_wave::ConnectionWave::set(
                        &self.connection_wave,
                        connection_wave::Phase::Ready,
                        cx,
                    );
                }
                if page == Page::Session && self.page.is_dialog() {
                    self.inputs[2].clear();
                    if self.page == Page::Login && !self.media.0.is_null() {
                        unsafe { portal_stop(self.media.0) };
                    }
                }
                self.page = page;
                if page == Page::Pair {
                    self.focus_dialog(w);
                } else if page == Page::Session && was_dialog {
                    self.focus.focus(w);
                }
            }
            Action::Pair
                if !self.busy
                    && self.page == Page::Pair
                    && self.pair_step == PairStep::Credentials =>
            {
                let [host, id, pin] = self.inputs.clone();
                if !setup::valid_address(&host) || id.trim().is_empty() || !pairing::valid_pin(&pin)
                {
                    self.notice =
                        tr("Enter the IP address, account ID and eight-digit code.").into()
                } else if let Some(account) = pairing::account_id(&id) {
                    self.inputs[2].clear();
                    self.busy = true;
                    self.notice = tr("Pairing…").into();
                    let task = cx
                        .background_executor()
                        .spawn(async move { pairing::register(&file, &host, account, &pin) });
                    cx.spawn(async move |this, cx| {
                        let rc = task.await;
                        let _ = this.update(cx, |p, cx| {
                            p.busy = false;
                            if rc == 0 {
                                p.pair_step = PairStep::Complete;
                                p.notice.clear();
                                let main = p.main_window;
                                cx.defer(move |cx| {
                                    let _ = main.update(cx, |p, w, _| {
                                        if p.page == Page::Pair && p.pair_step == PairStep::Complete {
                                            p.focus_dialog(w);
                                        }
                                    });
                                });
                            } else {
                                p.notice = msg!("Pairing failed ({rc}). Check the IP address, account ID and code.", rc = rc);
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                } else {
                    self.notice =
                        tr("Invalid account ID. Use decimal, Base64 or hex with 0x.").into();
                }
            }
            Action::Pair => {}
            Action::Login => {
                let pin = std::mem::take(&mut self.inputs[2]);
                if !pin.is_empty() && pin.bytes().all(|b| b.is_ascii_digit()) {
                    let digits = std::ffi::CString::new(pin).unwrap();
                    unsafe { portal_login(self.media.0, digits.as_ptr()) }
                } else {
                    self.notice = tr("Enter your login passcode.").into();
                }
            }
            Action::AskReset(scope) => {
                self.confirmation = Some(Confirmation::Reset(scope));
                self.focus_dialog(w);
            }
            Action::AskUnlink => {
                if self.can_unlink() {
                    match preferences::SavedProfile::inspect(&self.profile) {
                        Ok(profile) => {
                            self.confirmation = Some(Confirmation::Unlink(profile));
                            self.focus_dialog(w);
                        }
                        Err(err) => {
                            self.notice =
                                msg!("Could not identify the saved profile: {err}", err = err)
                        }
                    }
                } else {
                    self.notice = tr("End the session or finish pairing before unlinking.").into();
                }
            }
            Action::Cancel => {
                self.confirmation = None;
                self.focus.focus(w);
            }
            Action::Confirm => {
                match self.confirmation.take() {
                    Some(Confirmation::Reset(scope)) => self.restore_video(scope),
                    Some(Confirmation::Unlink(profile)) if self.can_unlink() => {
                        match profile.unlink(&self.profile) {
                            Ok(()) => {
                                self.notice = tr("The saved PS5 profile has been unlinked.").into()
                            }
                            Err(err) => {
                                self.notice =
                                    msg!("Could not unlink the saved profile: {err}", err = err)
                            }
                        }
                    }
                    Some(Confirmation::Unlink(_)) => {
                        self.notice =
                            tr("End the session or finish pairing before unlinking.").into();
                    }
                    None => {}
                }
                self.focus.focus(w);
            }
            _ if self.media.0.is_null() => self.notice = tr("Video engine unavailable").into(),
            Action::Connect | Action::Wake => {
                let wake = matches!(action, Action::Wake);
                if !self.profile.is_file() {
                    self.act(Action::Page(Page::Pair), w, cx);
                    return;
                } else if unsafe {
                    portal_open_video(
                        self.media.0,
                        file.as_ptr(),
                        wake,
                        self.bitrate * 1000,
                        self.stream_video.height,
                        self.stream_video.codec,
                    )
                } != 0
                {
                    self.notice = tr("Could not reach the PS5.").into()
                } else if wake {
                    self.notice = tr("Command sent.").into()
                } else {
                    self.page = Page::Stream;
                    self.presentation = Presentation::Player;
                    self.status = 1;
                    self.local_preview = false;
                    connection_wave::ConnectionWave::set(
                        &self.connection_wave,
                        connection_wave::Phase::Loading,
                        cx,
                    );
                }
            }
            Action::Stop => {
                if self.page == Page::Stream && self.status == 1 {
                    self.page = Page::Session;
                }
                if w.is_fullscreen() {
                    w.toggle_fullscreen();
                }
                unsafe { portal_stop(self.media.0) }
                connection_wave::ConnectionWave::set(
                    &self.connection_wave,
                    connection_wave::Phase::Ready,
                    cx,
                );
                self.presentation = Presentation::Hidden;
                self.pip_rect = None;
            }
            Action::StreamVideo(control, option) => {
                let next = self.stream_video.choose(control, option);
                match preferences::quality_json(&self.quality_file, next.entries().into_iter())
                    .and_then(|bytes| preferences::write_atomic(&self.quality_file, &bytes))
                {
                    Ok(()) => self.stream_video = next,
                    Err(err) => self.notice = msg!("Could not save settings: {e}", e = err),
                }
            }
            Action::Bitrate(requested) => {
                match std::fs::write(&self.bitrate_file, requested.to_string()) {
                    Ok(()) => {
                        self.bitrate = requested;
                        if matches!(self.status, 1..=3) {
                            self.notice = msg!(
                                "Saved {requested} Mbps for the next connection.",
                                requested = requested
                            );
                        }
                    }
                    Err(err) => self.notice = msg!("Could not save the bitrate: {err}", err = err),
                }
            }
            Action::Change(i, d) => self.change_setting(i, d, cx),
        }
        cx.notify();
    }

    fn change_setting(&mut self, i: usize, d: f32, cx: &mut Context<Self>) {
        let f = &self.fields[i];
        let old = self.values.clone();
        self.values[i] = ((old[i] + d * f.step).clamp(f.min, f.max) * 10000.).round() / 10000.;
        self.hardware.normalize(&self.fields, &mut self.values);
        session_event(&format!(
            "request={} previous={} requested={}",
            f.path, old[i], self.values[i]
        ));
        self.feedback = None;
        self.feedback_text.clear();
        let backend = self.setting_value("frameGenerationBackend") as u32;
        if f.path == "frameGenerationBackend" {
            self.pending_internal = None;
            if backend < next_boost_fg::FIRST_EXTERNAL && self.next_boost_fg.pid().is_some() {
                self.pending_internal = Some(self.values[i]);
                self.values = old;
                return;
            }
        }
        if backend >= next_boost_fg::FIRST_EXTERNAL
            && (f.path == "frameGenerationBackend"
                || (f.path == "multiplier" && self.values[i] > 1.))
            && let Err(reason) = next_boost_fg::runtime(backend)
        {
            self.values = old;
            self.notice = tr(reason).into();
            cx.notify();
            return;
        }
        let capture_option = matches!(f.path, "nextBoostHud" | "nextBoostLowDelay");
        if !capture_option && !submit_quality(self.media.0, &self.values) {
            session_event(&format!(
                "effect={} result=rejected retained={}",
                f.path, old[i]
            ));
            self.values = old;
            self.notice = tr("These settings cannot be used together.").into();
        } else {
            if !capture_option && matches!(self.status, 2..=3) {
                self.feedback = Some((i, std::time::Instant::now()));
                self.feedback_text = tr("Applying…").into();
            }
            if let Err(e) = preferences::quality_json(
                &self.quality_file,
                self.fields
                    .iter()
                    .map(|f| f.path)
                    .zip(self.values.iter().copied()),
            )
            .and_then(|bytes| preferences::write_atomic(&self.quality_file, &bytes))
            {
                self.notice = msg!("Could not save settings: {e}", e = e);
            }
        }
    }

    fn restore_video(&mut self, scope: ResetScope) {
        self.pending_internal = None;
        if self.media.0.is_null() {
            self.notice =
                tr("The video engine is unavailable. Your settings are unchanged.").into();
            return;
        }
        let mut next = scope.defaults(&self.fields, &self.values);
        self.hardware.normalize(&self.fields, &mut next);
        let data = preferences::quality_json(
            &self.quality_file,
            self.fields
                .iter()
                .zip(&next)
                .filter_map(|(f, &v)| scope.contains(f).then_some((f.path, v)))
                .chain(
                    stream_video::StreamVideo::defaults()
                        .entries()
                        .into_iter()
                        .filter(|_| scope == ResetScope::All),
                ),
        );
        let bandwidth =
            (scope == ResetScope::All).then_some((self.bitrate_file.as_path(), DEFAULT_BITRATE));
        let result = data
            .map_err(preferences::ResetError::from)
            .and_then(|document| {
                preferences::reset_video(
                    (&self.quality_file, &document),
                    bandwidth,
                    &self.values,
                    &next,
                    |values| submit_quality(self.media.0, values),
                )
            });
        self.notice = match result {
            Ok(()) => {
                self.values = next;
                self.feedback = None;
                self.feedback_text.clear();
                if matches!(scope, ResetScope::FrameGen | ResetScope::All) {
                    self.previous_multiplier = DEFAULT_FG_TOGGLE_MULTIPLIER;
                }
                if scope == ResetScope::All {
                    self.stream_video = stream_video::StreamVideo::defaults();
                    self.bitrate = DEFAULT_BITRATE;
                    msg!(
                        "Video defaults saved. The {DEFAULT_BITRATE} Mbps limit takes effect on the next connection.",
                        DEFAULT_BITRATE = DEFAULT_BITRATE
                    )
                } else {
                    tr("Defaults for this page were sent to the engine and saved.").into()
                }
            }
            Err(preferences::ResetError::Refused) => {
                tr("The engine rejected the defaults. Your settings are unchanged.").into()
            }
            Err(preferences::ResetError::Save(err)) => {
                msg!("Could not prepare the settings: {err}", err = err)
            }
            Err(preferences::ResetError::Rollback {
                engine_restored: true,
                bitrate_restored: true,
                cause,
            }) => {
                msg!(
                    "Could not save defaults. Previous settings were kept: {cause}",
                    cause = cause
                )
            }
            Err(preferences::ResetError::Rollback {
                engine_restored,
                bitrate_restored,
                cause,
            }) => {
                if !engine_restored {
                    self.values = next;
                }
                if !bitrate_restored {
                    self.bitrate = DEFAULT_BITRATE;
                }
                msg!(
                    "The reset failed. Check your settings before continuing because some could not be restored: {cause}",
                    cause = cause
                )
            }
        };
    }

    fn can_unlink(&self) -> bool {
        preferences::can_unlink(self.busy, self.status)
    }

    fn modal_open(&self) -> bool {
        self.updates.dialog || self.confirmation.is_some() || self.page.is_dialog()
    }

    fn can_pause(&self) -> bool {
        !self.media.0.is_null()
            && matches!(self.status, 2 | 3)
            && self.playback_pause.is_some()
            && !self.next_boost_blocks_pause()
    }

    fn next_boost_blocks_pause(&self) -> bool {
        let backend = self.setting_value("frameGenerationBackend") as u32;
        let wanted = if self.presentation.opens_capture(self.status) {
            next_boost_fg::requested_multiplier(backend, self.setting_value("multiplier"))
        } else {
            0
        };
        self.next_boost_fg
            .blocks_pause(wanted, backend, self.next_boost_options(backend), || {
                next_boost_fg::runtime(backend).is_ok()
            })
    }
    fn next_boost_options(&self, backend: u32) -> next_boost_fg::Options {
        next_boost_fg::Options::from_settings(
            backend,
            self.next_boost_option_indices.map(|i| self.values[i]),
        )
    }
    fn dialog_fields(&self) -> &'static [usize] {
        if self.page == Page::Login {
            &[2]
        } else {
            self.pair_step.fields()
        }
    }

    fn focus_dialog(&self, window: &mut Window) {
        if self.updates.dialog || self.confirmation.is_some() {
            self.cancel_focus.focus(window);
            return;
        }
        let focus = self
            .dialog_fields()
            .first()
            .map_or(&self.dialog_focus, |&i| &self.input_focus[i]);
        focus.focus(window);
    }

    fn menu_in(&self, window: &Window) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|m| m.window == Window::window_handle(window))
    }

    fn toggle_menu(&mut self, spec: chrome::MenuSpec, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_in(window) && self.menu.as_ref().is_some_and(|menu| menu.spec == spec) {
            self.close_menu(window, true);
        } else {
            let cursor = match spec {
                chrome::MenuSpec::Language => i18n::selected(),
                chrome::MenuSpec::Bitrate => BITRATES
                    .iter()
                    .position(|&value| value == self.bitrate)
                    .unwrap_or(0),
                chrome::MenuSpec::Mode { field } => {
                    usize::from(self.values[field] as u32 >= next_boost_fg::FIRST_EXTERNAL)
                }
                chrome::MenuSpec::Setting { field, first, mask } => {
                    (mask & ((1u32 << ((self.values[field] - first) as u32).min(31)) - 1))
                        .count_ones() as usize
                }
            };
            let scroll = ScrollHandle::new();
            scroll.scroll_to_item(cursor + usize::from(spec == chrome::MenuSpec::Bitrate));
            let fallback = if Window::window_handle(window) == self.main_window.into() {
                &self.focus
            } else {
                &self.quick_focus
            };
            let now = std::time::Instant::now();
            let reversing = self.closing_menu.take().is_some_and(|menu| {
                menu.spec == spec && menu.window == Window::window_handle(window)
            });
            if !reversing {
                self.popup_motion.set_popup(false, false, now);
            }
            self.popup_motion.set_popup(
                true,
                self.chrome.pointer_input() && chrome::animations_enabled(),
                now,
            );
            self.menu = Some(chrome::Menu {
                spec,
                cursor,
                highlight: chrome::MenuHighlight::new(cursor),
                trigger: window.focused(cx).unwrap_or_else(|| fallback.clone()),
                window: Window::window_handle(window),
                scroll,
            });
            self.menu_focus.focus(window);
        }
        cx.notify();
    }

    fn close_menu(&mut self, window: &mut Window, restore_focus: bool) {
        if let Some(menu) = self.menu.take() {
            let now = std::time::Instant::now();
            self.popup_motion.set_popup(
                false,
                self.chrome.pointer_input() && chrome::animations_enabled(),
                now,
            );
            if restore_focus && menu.window == Window::window_handle(window) {
                menu.trigger.focus(window);
            }
            self.closing_menu = self.popup_motion.active(now).then_some(menu);
        }
    }

    fn menu_action(&self, spec: chrome::MenuSpec, option: usize) -> Action {
        match spec {
            chrome::MenuSpec::Language => Action::Language(option),
            chrome::MenuSpec::Bitrate => Action::Bitrate(BITRATES[option]),
            chrome::MenuSpec::Mode { field } => {
                let value = self.values[field];
                let external = value as u32 >= next_boost_fg::FIRST_EXTERNAL;
                let target = if usize::from(external) == option {
                    value
                } else {
                    self.hardware
                        .first_fg(option != 0)
                        .map_or(value, |v| v as f32)
                };
                Action::ChooseSetting(field, target)
            }
            chrome::MenuSpec::Setting { field, first, mask } => {
                let index = (0..32)
                    .filter(|i| mask & (1 << i) != 0)
                    .nth(option)
                    .expect("visible menu option");
                Action::ChooseSetting(field, first + index as f32)
            }
        }
    }

    fn menu_input(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.menu_in(w) {
            return false;
        }
        let menu = self.menu.as_mut().unwrap();
        match e.keystroke.key.as_str() {
            "tab" => {
                self.close_menu(w, true);
                if e.keystroke.modifiers.shift {
                    w.focus_prev();
                } else {
                    w.focus_next();
                }
            }
            "escape" => self.close_menu(w, true),
            "enter" | "space" => {
                let (spec, cursor) = (menu.spec, menu.cursor);
                self.act(self.menu_action(spec, cursor), w, cx);
            }
            key => {
                let Some(cursor) = chrome::menu_cursor(menu.cursor, menu.spec.len(), key) else {
                    return false;
                };
                menu.cursor = cursor;
                menu.highlight.set(cursor, false);
                menu.scroll
                    .scroll_to_item(cursor + usize::from(menu.spec == chrome::MenuSpec::Bitrate));
            }
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    fn input(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.connection_wave.read(cx).phase.confirming() {
            return;
        }
        self.chrome.input(false);
        let k = &e.keystroke;
        if self.menu_input(e, window, cx) {
            return;
        }
        if window.is_fullscreen() && !self.quick_open && e.keystroke.key == "escape" {
            window.toggle_fullscreen();
            cx.stop_propagation();
            return;
        }
        if !self.modal_open() && self.presentation.shows_video(self.status) {
            if e.keystroke.key == "f9" {
                self.act(Action::TogglePip, window, cx);
                cx.stop_propagation();
                return;
            }
            if self.presentation == Presentation::Pip && e.keystroke.key == "f11" {
                self.act(Action::Fullscreen, window, cx);
                cx.stop_propagation();
                return;
            }
        }
        if self.presentation == Presentation::Player && self.presentation.shows_video(self.status) {
            match e.keystroke.key.as_str() {
                "f8" => self.act(Action::ToggleStretch, window, cx),
                "space" if self.can_pause() => self.act(Action::TogglePause, window, cx),
                "f11" => self.act(Action::Fullscreen, window, cx),
                "escape" if self.quick_open => self.act(Action::CloseQuick, window, cx),
                "escape" if window.is_fullscreen() => self.act(Action::Fullscreen, window, cx),
                "f10" if self.quick_open => self.act(Action::CloseQuick, window, cx),
                "f10" => self.act(Action::OpenQuick, window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.busy {
            return;
        }
        if k.key == "tab" {
            let start = window.focused(cx);
            loop {
                let previous = window.focused(cx);
                if k.modifiers.shift {
                    window.focus_prev();
                } else {
                    window.focus_next();
                }
                let current = window.focused(cx);
                if !self.modal_open() || self.dialog_focus.contains_focused(window, cx) {
                    break;
                }
                if current == previous || current == start {
                    self.focus_dialog(window);
                    break;
                }
            }
            cx.stop_propagation();
            return;
        }
        if self.updates.dialog {
            if k.key == "escape" {
                self.update_action(updates::Command::Hide, window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.confirmation.is_some() {
            if k.key == "escape" {
                self.act(Action::Cancel, window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if !self.page.is_dialog() {
            if matches!(self.page, Page::Quality | Page::Dlss | Page::FrameGen)
                && self.search_focus.is_focused(window)
            {
                match k.key.as_str() {
                    "escape" => self.quality_query.clear(),
                    "backspace" => {
                        self.quality_query.pop();
                    }
                    _ => {
                        let text = if k.modifiers.control && k.key.eq_ignore_ascii_case("v") {
                            cx.read_from_clipboard().and_then(|item| item.text())
                        } else if !k.modifiers.control && !k.modifiers.alt {
                            k.key_char.clone()
                        } else {
                            None
                        };
                        if let Some(text) = text {
                            let available =
                                80usize.saturating_sub(self.quality_query.chars().count());
                            self.quality_query
                                .extend(text.chars().filter(|c| !c.is_control()).take(available));
                        }
                    }
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let active_field = self
            .dialog_fields()
            .iter()
            .copied()
            .find(|&i| self.input_focus[i].is_focused(window));
        match k.key.as_str() {
            "escape" => self.act(Action::Page(Page::Session), window, cx),
            "enter" => {
                let action = if self.page == Page::Login {
                    Action::Login
                } else {
                    match self.pair_step {
                        PairStep::Search => return,
                        PairStep::Address => Action::ContinuePair,
                        PairStep::Credentials => Action::Pair,
                        PairStep::Complete => Action::Connect,
                    }
                };
                self.act(action, window, cx);
            }
            "backspace" => {
                if let Some(i) = active_field {
                    self.inputs[i].pop();
                }
            }
            _ if let Some(i) = active_field => {
                let paste = k.modifiers.control && k.key.eq_ignore_ascii_case("v");
                let text = if paste {
                    cx.read_from_clipboard().and_then(|i| i.text())
                } else if !k.modifiers.control && !k.modifiers.alt {
                    k.key_char.clone()
                } else {
                    None
                };
                if let Some(text) = text {
                    let field = &mut self.inputs[i];
                    if paste && self.page == Page::Pair && self.pair_step == PairStep::Credentials {
                        let pin = i == 2;
                        if let Some(value) = setup::pasted_credential(field, &text, pin) {
                            *field = value;
                            self.notice.clear();
                        } else if pin {
                            self.notice =
                                tr("Code unchanged. Paste the eight digits shown on your PS5.")
                                    .into();
                        } else {
                            self.notice =
                                tr("Account ID unchanged. Paste a decimal, Base64 or hex (0x) ID.")
                                    .into();
                        }
                        cx.notify();
                        return;
                    }
                    let max = [253usize, 32, 8][i];
                    field.extend(
                        text.chars()
                            .filter(|c| c.is_ascii_graphic() && (i != 2 || c.is_ascii_digit()))
                            .take(max.saturating_sub(field.len())),
                    );
                }
            }
            _ => return,
        }
        cx.notify();
    }

    fn quick_input(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.chrome.input(false);
        if self.menu_input(e, w, cx) {
            return;
        }
        match e.keystroke.key.as_str() {
            "escape" | "f10" => self.act(Action::CloseQuick, w, cx),
            "f9" => self.act(Action::TogglePip, w, cx),
            "f11" => self.act(Action::Fullscreen, w, cx),
            "tab" if e.keystroke.modifiers.shift => w.focus_prev(),
            "tab" => w.focus_next(),
            "pageup" | "pagedown" => {
                let mut offset = self.quick_scroll.offset();
                let delta = (self.quick_scroll.bounds().size.height - px(32.)).max(px(32.));
                offset.y += if e.keystroke.key == "pageup" {
                    delta
                } else {
                    -delta
                };
                self.quick_scroll.set_offset(offset);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn button<T: Into<SharedString>>(
        id: usize,
        text: T,
        act: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        Self::button_base(id, act, cx).child(text.into())
    }

    fn button_base(id: usize, act: Action, cx: &Context<Self>) -> Stateful<Div> {
        let (base, hover) = match act {
            Action::Connect
            | Action::Login
            | Action::Pair
            | Action::ContinuePair
            | Action::Update(updates::Command::Download | updates::Command::Install)
            | Action::Page(Page::Pair | Page::Stream) => (ACCENT, ACCENT_HOVER),
            Action::Page(Page::Session | Page::Quality) | Action::Scan => (PANEL, BUTTON),
            _ => (BUTTON, BUTTON_HOVER),
        };
        Self::action_target(id, act, cx)
            .px(px(14.))
            .min_h(px(if matches!(act, Action::ChooseSetting(..)) {
                30.
            } else {
                36.
            }))
            .flex()
            .items_center()
            .justify_center()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if base == ACCENT {
                ACCENT
            } else {
                CONTROL_BORDER
            }))
            .text_size(px(15.))
            .line_height(relative(1.15))
            .font_weight(FontWeight(620.))
            .text_color(rgb(if base == ACCENT { ACCENT_INK } else { TEXT }))
            .bg(rgb(base))
            .hover(move |style| style.bg(rgb(hover)))
    }

    fn action_target(id: usize, act: Action, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id(("action", id))
            .focusable()
            .tab_stop(true)
            .focus(|style| style.border_1().border_color(rgb(FOCUS)))
            .on_key_down(cx.listener(move |p, event: &KeyDownEvent, w, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    if !event.is_held {
                        p.chrome.input(false);
                        p.act(act, w, cx);
                    }
                }
            }))
            .cursor_pointer()
            .on_click(cx.listener(move |p, event: &ClickEvent, w, cx| {
                // Keyboard actions dispatch on key-down. GPUI also synthesizes a click
                // on key-up, which may reach the newly restored focus after selection.
                if !event.is_keyboard() {
                    p.chrome.input(true);
                    p.act(act, w, cx);
                }
            }))
    }
    fn dialog(&self, cx: &Context<Self>) -> AnyElement {
        if self.updates.dialog {
            return self.update_dialog(cx);
        }
        if let Some(confirmation) = self.confirmation {
            let (title, detail, confirm) = match confirmation {
                Confirmation::Reset(ResetScope::Filters) => (
                    tr("Restore Filters & Upscaling defaults?"),
                    tr(
                        "This restores the defaults for this page and keeps your other pages and presets.",
                    ),
                    tr("Restore"),
                ),
                Confirmation::Reset(ResetScope::Dlss) => (
                    tr("Restore DLSS 5 defaults?"),
                    tr(
                        "This restores DLSS 5 and its four layers. Your other pages and presets are kept.",
                    ),
                    tr("Restore"),
                ),
                Confirmation::Reset(ResetScope::FrameGen) => (
                    tr("Restore frame generation defaults?"),
                    tr(
                        "This turns off frame generation and restores its defaults. Your other pages and presets are kept.",
                    ),
                    tr("Restore"),
                ),
                Confirmation::Reset(ResetScope::All) => (
                    tr("Reset all video settings?"),
                    tr(
                        "This resets video effects and the bandwidth limit. Your presets and PS5 profile are kept.",
                    ),
                    tr("Reset all"),
                ),
                Confirmation::Unlink(_) => (
                    tr("Unlink the local PS5 profile?"),
                    tr(
                        "This removes the profile saved on this PC. Your PS5 and other apps keep their settings. Pair again to reconnect.",
                    ),
                    tr("Unlink"),
                ),
            };
            return self.modal(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .line_height(px(21.))
                            .text_color(rgb(MUTED))
                            .child(detail),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Self::button(36_020, tr("Cancel"), Action::Cancel, cx)
                                    .track_focus(&self.cancel_focus),
                            )
                            .child(
                                Self::button(36_021, confirm, Action::Confirm, cx)
                                    .text_color(rgb(0xe4e5ea)),
                            ),
                    ),
            );
        }
        let pairing = self.page == Page::Pair;
        let (title, intro) = if pairing {
            match self.pair_step {
                PairStep::Search => (
                    tr("Find your PS5"),
                    tr("Turn on the console and connect this PC to the same network."),
                ),
                PairStep::Address => (
                    tr("Enter the PS5 address"),
                    tr("On the console, open Settings → Network → Connection Status."),
                ),
                PairStep::Credentials => (
                    tr("Pair your PlayStation 5"),
                    tr(
                        "On PS5, open Settings → System → Remote Play. Enable Remote Play, then choose Pair Device.",
                    ),
                ),
                PairStep::Complete => (
                    tr("Your PS5 is paired"),
                    tr("Next time, connect directly from Overview."),
                ),
            }
        } else {
            (
                tr("PS5 login passcode"),
                tr("Enter the login passcode for the user on the console."),
            )
        };
        let mut body = div().flex().flex_col().gap(px(12.));
        if pairing {
            let current = match self.pair_step {
                PairStep::Search | PairStep::Address => 0,
                PairStep::Credentials => 1,
                PairStep::Complete => 2,
            };
            let mut steps = div().flex().items_center().gap_2().flex_1();
            for (i, label) in [tr("Find"), tr("Pair"), tr("Play")].into_iter().enumerate() {
                if i > 0 {
                    steps = steps.child(div().w(px(22.)).h(px(1.)).bg(rgb(CONTROL_BORDER)));
                }
                let active = i == current;
                let done = i < current;
                steps = steps.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(if active { TEXT } else { SUBTLE }))
                        .child(
                            div()
                                .size(px(20.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(11.))
                                .bg(rgb(if active {
                                    ACCENT
                                } else if done {
                                    0x25272e
                                } else {
                                    BUTTON
                                }))
                                .text_color(rgb(if active {
                                    BACKGROUND
                                } else if done {
                                    0xf5f5f7
                                } else {
                                    MUTED
                                }))
                                .child(if done {
                                    "✓".into()
                                } else {
                                    (i + 1).to_string()
                                }),
                        )
                        .child(label),
                );
            }
            body = body.child(div().flex().items_start().gap_2().child(steps).when(
                !self.busy,
                |d| {
                    d.child(
                        Self::button(1004, "×", Action::Page(Page::Session), cx)
                            .rounded_full()
                            .size(px(34.))
                            .min_h(px(34.))
                            .px_0()
                            .text_size(px(19.)),
                    )
                },
            ));
        }
        body = body.child(
            div()
                .text_size(px(24.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .child(title)
                .child(
                    div()
                        .mt_2()
                        .text_size(px(14.))
                        .line_height(px(21.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(MUTED))
                        .child(intro),
                ),
        );
        if pairing && self.pair_step == PairStep::Search {
            body = body.child(self.discovery_controls(cx));
        }
        if pairing && matches!(self.pair_step, PairStep::Credentials | PairStep::Complete) {
            body = body.child(
                div()
                    .p_4()
                    .rounded_lg()
                    .bg(rgb(0x1d1f25))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("PlayStation 5"),
                            )
                            .child(
                                div()
                                    .mt(px(3.))
                                    .text_size(px(13.))
                                    .text_color(rgb(MUTED))
                                    .child(msg!("Address: {address}", address = self.inputs[0])),
                            ),
                    ),
            );
        }
        let fields = [
            (tr("PS5 address"), tr("IP address or hostname")),
            (tr("PSN account ID"), tr("Decimal, Base64 or hex (0x)")),
            (
                if pairing {
                    tr("Code shown on PS5")
                } else {
                    tr("Login passcode")
                },
                if pairing {
                    tr("8 digits")
                } else {
                    tr("Enter the digits")
                },
            ),
        ];
        for &i in self.dialog_fields() {
            let (label, hint) = fields[i];
            let input = &self.inputs[i];
            let value = if input.is_empty() {
                hint.to_string()
            } else if i == 2 && !pairing {
                "•".repeat(input.len())
            } else {
                input.clone()
            };
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(MUTED))
                            .child(label),
                    )
                    .child(
                        div()
                            .id(("input", i))
                            .track_focus(&self.input_focus[i])
                            .px_3()
                            .h(px(43.))
                            .flex()
                            .items_center()
                            .text_size(px(14.))
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(CONTROL_BORDER))
                            .focus(|d| d.border_color(rgb(FOCUS)))
                            .bg(rgb(0x13151a))
                            .text_color(rgb(if input.is_empty() { SUBTLE } else { TEXT }))
                            .cursor_text()
                            .child(value),
                    ),
            );
        }
        if pairing && self.pair_step == PairStep::Credentials && !self.busy {
            body = body.child(Self::action_target(1002, Action::AccountHelp, cx)
                .text_size(px(13.)).text_color(rgb(ACCENT)).underline()
                .child(tr("Find my account ID on Pyrosoft (opens in browser)")))
                .child(div().rounded_lg().border_1().border_color(rgb(BORDER)).bg(rgb(0x1a1c22))
                    .child(Self::action_target(1003, Action::TogglePairHelp, cx).p_3().text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if self.pair_help_open { tr("▾ Where do I find the pairing details?") } else { tr("▸ Where do I find the pairing details?") }))
                    .when(self.pair_help_open, |d| d.child(div().px_3().pb_3().text_size(px(13.)).text_color(rgb(MUTED))
                        .child(tr("Use the active PS5 user's account ID and temporary code. Keep the final “=” in Base64 IDs. Start hex IDs with “0x”. Online lookup is optional.")))));
        }
        if !self.notice.is_empty() {
            body = body.child(div().text_sm().child(self.notice.clone()));
        }
        if !self.busy {
            let (back, back_action, next) = if pairing {
                match self.pair_step {
                    PairStep::Search => (tr("Cancel"), Action::Page(Page::Session), None),
                    PairStep::Address => (
                        tr("Back"),
                        Action::PairStep(PairStep::Search),
                        Some((tr("Continue"), Action::ContinuePair)),
                    ),
                    PairStep::Credentials => (
                        tr("Back"),
                        Action::PairStep(PairStep::Address),
                        Some((tr("Pair console"), Action::Pair)),
                    ),
                    PairStep::Complete => (
                        tr("Not now"),
                        Action::Page(Page::Session),
                        Some((tr("Connect"), Action::Connect)),
                    ),
                }
            } else {
                (
                    tr("Cancel"),
                    Action::Page(Page::Session),
                    Some((tr("Send passcode"), Action::Login)),
                )
            };
            let actions = div()
                .flex()
                .flex_wrap()
                .gap_2()
                .mt_2()
                .pt_4()
                .border_t_1()
                .border_color(rgb(BORDER))
                .when_some(next, |d, (label, action)| {
                    d.child(Self::button(1001, label, action, cx))
                })
                .child(Self::button(1000, back, back_action, cx).bg(rgb(PANEL)));
            body = body.child(actions);
        }
        self.modal(body)
    }

    fn modal(&self, body: Div) -> AnyElement {
        div()
            .id("setup-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .bg(rgba(0x05060ab8))
            .child(
                div()
                    .id("console-dialog")
                    .track_focus(&self.dialog_focus)
                    .tab_group()
                    .w(px(500.))
                    .max_w_full()
                    .max_h_full()
                    .overflow_y_scroll()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(CONTROL_BORDER))
                    .bg(rgb(PANEL))
                    .p(px(26.))
                    .child(body),
            )
            .into_any_element()
    }
}
mod dashboard;
impl Render for Portal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = std::time::Instant::now();
        let popup_active = self.popup_motion.active(now);
        if !popup_active {
            self.closing_menu = None;
        }
        let highlight_active = self
            .menu
            .as_ref()
            .is_some_and(|menu| menu.highlight.active(now));
        if popup_active || highlight_active {
            window.on_next_frame(|window, _| window.refresh());
        }
        if Window::window_handle(window) != self.main_window.into() {
            if self.quick_open && !self.menu_in(window) {
                if self.quick_focus_pending {
                    self.quick_close_focus.focus(window);
                } else if !self.quick_focus.contains_focused(window, cx) {
                    self.quick_focus.focus(window);
                }
            }
            let width = self.quick_motion.width(std::time::Instant::now());
            let drawer_visible = self.quick_open || width > 0;
            return div()
                .id("quick-window")
                .track_focus(&self.quick_focus)
                .size_full()
                .font(typography::body_font())
                .text_size(px(16.))
                .line_height(relative(1.5))
                .bg(rgb(if !drawer_visible && self.connection_unstable {
                    0x191b1d
                } else {
                    PANEL
                }))
                .relative()
                .overflow_hidden()
                .text_color(rgb(TEXT))
                .on_key_down(cx.listener(|p, e, w, cx| p.quick_input(e, w, cx)))
                .when(!drawer_visible && self.player_edge == 1, |d| {
                    d.child(self.playback_chrome(cx))
                })
                .when(drawer_visible, |d| d.child(self.quick_panel(cx)))
                .when(!drawer_visible && self.connection_unstable, |d| {
                    d.child(Self::connection_warning())
                })
                .when(!drawer_visible && !self.feedback_text.is_empty(), |d| {
                    d.child(
                        div()
                            .w_full()
                            .h(px(48.))
                            .flex()
                            .items_center()
                            .px_4()
                            .bg(rgb(PANEL))
                            .text_sm()
                            .child(self.feedback_text.clone()),
                    )
                })
                .when(!drawer_visible && self.player_edge == 2, |d| {
                    d.child(self.playback_chrome(cx))
                })
                .into_any_element();
        }
        self.fullscreen = window.is_fullscreen();
        let dialog = self.modal_open();
        if dialog && !self.dialog_focus.contains_focused(window, cx) {
            self.focus_dialog(window);
        } else if !dialog && !self.menu_in(window) && !self.focus.contains_focused(window, cx) {
            self.focus.focus(window);
        }
        let page = if self.page.is_dialog() {
            Page::Session
        } else {
            self.page
        };
        let confirming = self.connection_wave.read(cx).phase.confirming();
        let player = page == Page::Stream && !confirming && matches!(self.status, 2..=3);
        self.chrome.begin(!player && chrome::animations_enabled());
        let session = self.session_chrome.observe(self.status);
        let session_changed = self.session_chrome != session;
        self.session_chrome = session;
        let visible_session_change = page == Page::Stream
            && !self.local_preview
            && session_changed
            && matches!(
                session,
                chrome::Session::Opening | chrome::Session::Reopening | chrome::Session::Failed
            );
        if visible_session_change || self.chrome_page.is_some_and(|previous| previous != page) {
            self.chrome.enter_content(visible_session_change);
        }
        self.chrome_page = Some(page);
        let live = matches!(self.status, 1..=3);
        let width = f32::from(window.viewport_size().width);
        self.pip_rect = (self.presentation == Presentation::Pip)
            .then(|| {
                PipRect::for_client(
                    width as i32,
                    f32::from(window.viewport_size().height) as i32,
                )
            })
            .flatten();
        let height = f32::from(window.viewport_size().height);
        let waiting = page == Page::Stream && (self.status == 1 || confirming);
        let compact = width <= 1140.;
        let sidebar_width = if compact {
            COMPACT_SIDEBAR
        } else {
            DESKTOP_SIDEBAR
        };
        let inset = if compact {
            32.
        } else {
            (width * 0.042).clamp(24., 56.)
        };
        let workspace_width = width - if player { 0. } else { sidebar_width };
        let gutter = inset + ((workspace_width - 1040.) / 2.).max(0.);
        let split = workspace_width - 2. * gutter >= 640.;
        let mut col = div()
            .id(("content", page as usize))
            .min_w_0()
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .when(self.menu_in(window), |col| {
                col.on_scroll_wheel(cx.listener(|p, _, w, cx| {
                    p.close_menu(w, true);
                    cx.notify();
                }))
            })
            .flex()
            .flex_col()
            .px(px(gutter))
            .pt(px(if compact || height <= 740. { 24. } else { 40. }))
            .pb(px(if compact || height <= 740. { 32. } else { 48. }));
        let show_overview_header = waiting
            || (page == Page::Stream
                && !live
                && (self.local_preview || session != chrome::Session::Failed));
        let (title, intro) = match if show_overview_header {
            Page::Session
        } else {
            page
        } {
            Page::Session => (
                "Remote Play.",
                tr("Stream from your PlayStation 5 with real-time image processing."),
            ),
            Page::Quality => (
                tr("Filters & Upscaling"),
                tr("Adjust anti-aliasing, upscaling, HDR and post-processing filters."),
            ),
            Page::Dlss => (
                "DLSS 5",
                tr("Apply DLSS before upscaling to reduce GPU load."),
            ),
            Page::FrameGen => (
                tr("Frame Generation"),
                tr("Choose a frame generator and multiplier for smoother motion."),
            ),
            Page::Network => (
                tr("Settings"),
                tr("Manage consoles on your network and change PSFlow preferences."),
            ),
            Page::About => (tr("About"), "PSFlow Desktop"),
            _ => ("", ""),
        };
        if !title.is_empty() {
            col = col.child(self.page_header(
                title,
                intro,
                width,
                matches!(page, Page::Quality | Page::Dlss | Page::FrameGen),
                match page {
                    Page::Quality => Some(ResetScope::Filters),
                    Page::Dlss => Some(ResetScope::Dlss),
                    Page::FrameGen => Some(ResetScope::FrameGen),
                    _ => None,
                },
                cx,
            ));
        }
        if !dialog && !self.notice.is_empty() {
            col = col.child(
                div()
                    .mb_3()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(CONTROL_BORDER))
                    .bg(rgb(PANEL))
                    .child(self.notice.clone()),
            );
        }
        match page {
            Page::Pair | Page::Login => unreachable!(),
            Page::Session => {
                col = col.child(
                    div()
                        .child(self.console_card(width, cx))
                        .child(self.streaming_card(cx))
                        .child(self.overview_footer(cx)),
                );
            }
            Page::Stream => {
                if waiting {
                    col = col.child(self.connection_wait(session, confirming, cx));
                } else if !live {
                    if !self.local_preview && session == chrome::Session::Failed {
                        col = col.child(self.page_header(
                            tr("Session failed"),
                            tr("The stream was interrupted. Reconnect to try again."),
                            width,
                            false,
                            None,
                            cx,
                        ));
                    }
                    col = col
                        .child(self.console_card(width, cx))
                        .child(self.streaming_card(cx))
                        .child(self.overview_footer(cx));
                }
            }
            Page::Network => col = col.child(self.network_page(split, cx)),
            Page::About => {
                col = col.child(Self::card(
                    "PSFlow",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(tr("Remote Play for PlayStation 5"))
                        .child(msg!(
                            "Version {version}",
                            version = env!("CARGO_PKG_VERSION")
                        ))
                        .child(Self::button(
                            36_001,
                            tr("Back to settings"),
                            Action::Page(Page::Network),
                            cx,
                        )),
                ));
            }
            Page::Quality | Page::Dlss | Page::FrameGen
                if !self.quality_query.trim().is_empty() =>
            {
                col = col.child(self.search_results(page, cx))
            }
            Page::Quality => col = col.child(self.filters_page(split, cx)),
            Page::Dlss => col = col.child(self.dlss_page(split, cx)),
            Page::FrameGen => col = col.child(self.fg_page(cx)),
        }
        let (offset, opacity) = self.chrome.content_entrance(page == Page::Stream);
        let root = div()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|v, e, w, cx| v.input(e, w, cx)))
            .size_full()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
            .font(typography::body_font())
            .text_size(px(16.))
            .line_height(relative(1.5))
            .child(
                div()
                    .size_full()
                    .flex()
                    .when(!player, |row| {
                        row.child(self.navigation(
                            if waiting { Page::Session } else { page },
                            compact,
                            cx,
                        ))
                    })
                    .child(col.relative().top(offset).opacity(opacity)),
            )
            .when_some(
                self.pip_rect
                    .filter(|_| !dialog && self.presentation.shows_video(self.status)),
                |root, rect| root.child(self.pip_card(rect, cx)),
            )
            .when(!dialog && self.show_update_toast(cx), |root| {
                root.child(self.update_toast(cx))
            })
            .when(dialog, |root| root.child(self.dialog(cx)));
        if self.chrome.pending() {
            window.on_next_frame(|window, _| window.refresh());
        }
        root.into_any_element()
    }
}
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("PSFlow {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // GPUI's DirectComposition surface can cover the native DXGI child.
    // Set the renderer mode before GPUI starts any threads.
    unsafe { std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1") };
    Application::new().with_assets(dashboard::Assets).run(|cx| {
        typography::register_fonts(cx.text_system());

        let b = Bounds::centered(None, size(px(1150.), px(680.)), cx);
        let main = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(b)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("PSFlow".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |w, cx| cx.new(|cx| Portal::new(w, cx)),
            )
            .expect("janela GPUI");
        let view = main.update(cx, |_, _, cx| cx.entity()).unwrap();
        let panel = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(QUICK_WIDTH as f32), px(540.)),
                        cx,
                    ))),
                    titlebar: None,
                    focus: false,
                    show: false,
                    is_movable: false,
                    is_resizable: false,
                    is_minimizable: false,
                    ..Default::default()
                },
                move |w, cx| {
                    let RawWindowHandle::Win32(handle) =
                        HasWindowHandle::window_handle(w).unwrap().as_raw()
                    else {
                        unreachable!()
                    };
                    view.update(cx, |p, _| p.quick_hwnd = handle.hwnd.get());
                    view
                },
            )
            .expect("janela de ajustes");
        cx.spawn(async move |cx| {
            if let Ok((media, hwnd)) =
                panel.update(cx, |p, _, _| (Rc::clone(&p.media), p.quick_hwnd))
                && !media.0.is_null()
            {
                unsafe { portal_attach_panel(media.0, hwnd) };
                player::update_panel_title(hwnd);
            }
        })
        .detach();
        cx.on_window_closed(move |cx| {
            if !cx.windows().contains(&main.into()) {
                unsafe { portal_cancel_measure() };
                cx.quit();
            }
        })
        .detach();
        let _ = main.update(cx, |_, w, _| w.activate_window());
        cx.activate(true);
    });
}
