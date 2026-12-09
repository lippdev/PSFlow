use crate::i18n::{msg, tr};
use crate::next_boost_fg::Status;
pub(super) fn source_label(local_preview: bool, transport: i32) -> &'static str {
    match (local_preview, transport) {
        (true, _) => tr("Local video · test"),
        (false, 2) => tr("PlayStation 5 · live"),
        (false, 3) => tr("PlayStation 5 · paused by engine"),
        _ => "PlayStation 5",
    }
}

pub(super) fn motion_metric(final_fps: Option<u32>, status: &Status) -> Option<String> {
    if let Some(fps) = final_fps {
        return Some(msg!("{fps} final FPS", fps = fps));
    }
    match status {
        Status::Rates { source, output } => Some(format!("{source} → {output} FPS")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_preview_is_not_labeled_as_a_live_console() {
        assert_eq!(source_label(true, 2), "Local video · test");
        assert_eq!(source_label(false, 2), "PlayStation 5 · live");
        assert_eq!(source_label(false, 1), "PlayStation 5");
    }

    #[test]
    fn fps_are_conditional_on_the_next_boost_output() {
        assert_eq!(motion_metric(None, &Status::Idle), None);
        assert_eq!(motion_metric(None, &Status::WaitingForFrames), None);
        assert_eq!(motion_metric(None, &Status::Stopped), None);
        assert_eq!(
            motion_metric(
                None,
                &Status::Rates {
                    source: 48,
                    output: 96
                }
            )
            .as_deref(),
            Some("48 → 96 FPS"),
        );
        assert_eq!(
            motion_metric(
                Some(115),
                &Status::Rates {
                    source: 58,
                    output: 115
                }
            )
            .as_deref(),
            Some("115 final FPS"),
        );
    }

    #[test]
    fn receiver_rates_and_session_totals_follow_the_language() {
        for (decimal, group) in [('.', ','), (',', '.')] {
            assert_eq!(mbps(0, decimal), format!("0{decimal}0"));
            assert_eq!(mbps(8, decimal), format!("< 0{decimal}1"));
            assert_eq!(mbps(50_000, decimal), format!("0{decimal}1"));
            assert_eq!(mbps(2_268_700, decimal), format!("2{decimal}3"));
            assert_eq!(mbps(99_999_992, decimal), format!("100{decimal}0"));
            assert_eq!(frame_count(0, group), "0");
            assert_eq!(frame_count(999, group), "999");
            assert_eq!(frame_count(1299, group), format!("1{group}299"));
            assert_eq!(
                frame_count(u64::MAX, group),
                ["18", "446", "744", "073", "709", "551", "615"].join(&group.to_string())
            );
        }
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
    fn SetWindowTextW(window: isize, title: *const u16) -> i32;
}

pub(super) fn update_panel_title(window: isize) {
    if window != 0 {
        let title: Vec<_> = tr("PSFlow - Quick settings")
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe { SetWindowTextW(window, title.as_ptr()) };
    }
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

pub(super) fn mbps(bps: u64, decimal: char) -> String {
    if (1..50_000).contains(&bps) {
        return format!("< 0{decimal}1");
    }
    let tenths = bps / 100_000 + u64::from(bps % 100_000 >= 50_000);
    format!("{}{decimal}{}", tenths / 10, tenths % 10)
}

pub(super) fn frame_count(frames: u64, group: char) -> String {
    let mut digits = frames.to_string();
    for i in (1..=digits.len().saturating_sub(3)).rev().step_by(3) {
        digits.insert(i, group);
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
