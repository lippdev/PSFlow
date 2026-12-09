pub(super) fn source_label(local_preview: bool, transport: i32) -> &'static str {
    match (local_preview, transport) {
        (true, _) => "Vídeo local · teste",
        (false, 2) => "PlayStation 5 · ao vivo",
        (false, 3) => "PlayStation 5 · pausado pelo motor",
        _ => "PlayStation 5",
    }
}

pub(super) fn motion_metric(final_fps: Option<u32>, status: &str) -> Option<String> {
    if let Some(fps) = final_fps {
        return Some(format!("{fps} FPS finais"));
    }
    let fps = status.strip_prefix("Next Boost · ")?.strip_suffix(" FPS")?;
    let (source, output) = fps.split_once(" → ")?;
    let source: u32 = source.parse().ok()?;
    let output: u32 = output.parse().ok()?;
    Some(format!("{source} → {output} FPS"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_preview_is_not_labeled_as_a_live_console() {
        assert_eq!(source_label(true, 2), "Vídeo local · teste");
        assert_eq!(source_label(false, 2), "PlayStation 5 · ao vivo");
        assert_eq!(source_label(false, 1), "PlayStation 5");
    }

    #[test]
    fn fps_are_conditional_on_the_next_boost_output() {
        assert_eq!(motion_metric(None, ""), None);
        assert_eq!(motion_metric(None, "Next Boost · aguardando quadros"), None);
        assert_eq!(
            motion_metric(None, "Falha no Next Boost · sem runtime"),
            None
        );
        assert_eq!(
            motion_metric(None, "Next Boost · 48 → 96 FPS").as_deref(),
            Some("48 → 96 FPS"),
        );
        assert_eq!(
            motion_metric(Some(115), "Next Boost · 58 → 115 FPS").as_deref(),
            Some("115 FPS finais"),
        );
    }

    #[test]
    fn receiver_rates_and_session_totals_are_readable_in_portuguese() {
        assert_eq!(mbps(0), "0,0");
        assert_eq!(mbps(8), "< 0,1");
        assert_eq!(mbps(50_000), "0,1");
        assert_eq!(mbps(2_268_700), "2,3");
        assert_eq!(mbps(99_999_992), "100,0");
        assert_eq!(frame_count(0), "0");
        assert_eq!(frame_count(999), "999");
        assert_eq!(frame_count(1299), "1.299");
        assert_eq!(frame_count(u64::MAX), "18.446.744.073.709.551.615");
    }

    #[test]
    fn pip_is_opt_in_and_never_requests_an_external_capture() {
        let player = Presentation::Player;
        assert_eq!(player.enter_pip(false, 2), player);
        assert_eq!(player.enter_pip(true, 1), player);
        let pip = player.enter_pip(true, 2);
        assert_eq!(pip, Presentation::Pip);
        assert!(pip.shows_video(2) && pip.shows_video(3));
        assert!(!pip.opens_capture(2) && !pip.opens_capture(3));
        assert!(player.opens_capture(2));
        assert!(!Presentation::Hidden.opens_capture(2));
    }

    #[test]
    fn pip_viewport_leaves_room_for_controls_and_resizes_with_client() {
        assert_eq!(
            PipRect::for_client(1280, 900),
            Some(PipRect {
                x: 895,
                y: 628,
                width: 360,
                height: 203
            })
        );
        assert_eq!(
            PipRect::for_client(860, 720),
            Some(PipRect {
                x: 549,
                y: 490,
                width: 286,
                height: 161
            })
        );
        assert!(PipRect::for_client(180, 100).is_none());
    }
}
use std::ffi::{c_char, c_void};

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> isize;
    fn GetWindow(window: isize, relation: u32) -> isize;
    fn IsWindowVisible(window: isize) -> i32;
    fn SetActiveWindow(window: isize) -> isize;
    fn SetFocus(window: isize) -> isize;
}

pub(super) fn panel_is_active(panel: isize) -> bool {
    panel != 0 && unsafe { GetForegroundWindow() == panel }
}

pub(super) fn finish_panel_focus_request(panel: isize, owner: isize) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front == 0 || (front != owner && GetWindow(front, 4) != owner) {
            return true;
        }
        if panel == 0 || IsWindowVisible(panel) == 0 {
            return false;
        }
        SetActiveWindow(panel);
        SetFocus(panel);
    }
    true
}

pub(super) fn return_panel_focus(panel: isize, owner: isize) {
    if panel_is_active(panel) {
        unsafe {
            SetActiveWindow(owner);
            SetFocus(owner);
        }
    }
}

pub(super) type PipTick = unsafe extern "C" fn(*mut c_void, i32, i32, i32, i32, bool) -> i32;
pub(super) type PlaybackPause = unsafe extern "C" fn(*mut c_void, bool) -> bool;

// ABI of portal_reception_stats_v1 in native/remote_connection.h.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct ReceptionStats {
    pub lost_frames: u64,
    pub received_bps: u64,
    pub limit_kbps: u32,
    pub received_fps: u32,
    pub decoded_fps: u32,
}
const _: () = assert!(std::mem::size_of::<ReceptionStats>() == 32);
pub(super) type ReadReception = unsafe extern "C" fn(*mut c_void, *mut ReceptionStats) -> bool;

pub(super) fn mbps(bps: u64) -> String {
    if (1..50_000).contains(&bps) {
        return "< 0,1".into();
    }
    let tenths = bps / 100_000 + u64::from(bps % 100_000 >= 50_000);
    format!("{},{}", tenths / 10, tenths % 10)
}

pub(super) fn frame_count(frames: u64) -> String {
    let mut digits = frames.to_string();
    for i in (1..=digits.len().saturating_sub(3)).rev().step_by(3) {
        digits.insert(i, '.');
    }
    digits
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(
        module: *mut c_void,
        symbol: *const c_char,
    ) -> Option<unsafe extern "system" fn()>;
}

fn media_symbol(name: &std::ffi::CStr) -> Option<unsafe extern "system" fn()> {
    let dll: Vec<u16> = "portal_media.dll".encode_utf16().chain([0]).collect();
    unsafe {
        let module = GetModuleHandleW(dll.as_ptr());
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, name.as_ptr())
    }
}

pub(super) fn pip_tick() -> Option<PipTick> {
    media_symbol(c"portal_tick_rect").map(|symbol| unsafe {
        std::mem::transmute::<unsafe extern "system" fn(), PipTick>(symbol)
    })
}

pub(super) type PanelStage = unsafe extern "C" fn(*mut c_void, bool, i32, i32, i32, i32);

pub(super) fn panel_stage() -> Option<PanelStage> {
    media_symbol(c"portal_panel_stage").map(|symbol| unsafe {
        std::mem::transmute::<unsafe extern "system" fn(), PanelStage>(symbol)
    })
}

pub(super) fn playback_pause() -> Option<PlaybackPause> {
    media_symbol(c"portal_pause").map(|symbol| unsafe {
        std::mem::transmute::<unsafe extern "system" fn(), PlaybackPause>(symbol)
    })
}

pub(super) fn reception_reader() -> Option<ReadReception> {
    media_symbol(c"portal_reception_stats_v1").map(|symbol| unsafe {
        std::mem::transmute::<unsafe extern "system" fn(), ReadReception>(symbol)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Presentation {
    Hidden,
    Player,
    Pip,
}

impl Presentation {
    pub(super) fn shows_video(self, transport: i32) -> bool {
        self != Self::Hidden && matches!(transport, 2..=3)
    }

    pub(super) fn opens_capture(self, transport: i32) -> bool {
        self == Self::Player && transport == 2
    }

    pub(super) fn enter_pip(self, available: bool, transport: i32) -> Self {
        if self == Self::Player && available && self.shows_video(transport) {
            Self::Pip
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PipRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PipRect {
    pub(super) const PLAYER_HEADER: i32 = 67;
    pub(super) const PLAYER_FOOTER: i32 = 65;

    pub(super) fn for_player(width: i32, height: i32) -> Option<Self> {
        (width > 0 && height > Self::PLAYER_HEADER + Self::PLAYER_FOOTER).then_some(Self {
            x: 0,
            y: Self::PLAYER_HEADER,
            width,
            height: height - Self::PLAYER_HEADER - Self::PLAYER_FOOTER,
        })
    }

    pub(super) const MARGIN: i32 = 24;
    pub(super) const FOOTER: i32 = 44;
    pub(super) const BORDER: i32 = 1;

    pub(super) fn for_client(width: i32, height: i32) -> Option<Self> {
        let inset = Self::MARGIN + Self::BORDER;
        let video_space = height - 2 * inset - Self::FOOTER;
        let max_width = (width - 2 * inset).min(video_space.saturating_mul(16) / 9);
        if max_width < 160 {
            return None;
        }
        let w = (width / 3).clamp(220, 360).min(max_width);
        let h = (w * 9 + 8) / 16;
        Some(Self {
            x: width - inset - w,
            y: height - inset - Self::FOOTER - h,
            width: w,
            height: h,
        })
    }
}
