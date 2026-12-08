use gpui::{
    AnyElement, AnyWindowHandle, App, AvailableSpace, Bounds, BoxShadow, Div, Element,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Position, ScrollHandle,
    Size, Stateful, Style, Styled, Window, point, px, rgb, size,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    time::{Duration, Instant},
};

const TOGGLE: Duration = Duration::from_millis(120);
const NAV: Duration = Duration::from_millis(180);
const DRAWER: Duration = Duration::from_millis(240);
const POPUP: Duration = Duration::from_millis(180);
const CONTENT: Duration = Duration::from_millis(240);

#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
}

pub(super) fn animations_enabled() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled = 0;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut enabled, 0) };
    ok != 0 && enabled != 0
}

pub(super) fn focus_ring() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgb(super::FOCUS).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.5),
        spread_radius: px(2.),
    }]
}

fn ease_out(time: f32) -> f32 {
    if time <= 0. || time >= 1. {
        return time;
    }
    // Invert the x coordinate of cubic-bezier(0.22, 1, 0.36, 1).
    let (mut low, mut high) = (0_f32, 1_f32);
    for _ in 0..15 {
        let t = (low + high) * 0.5;
        let s = 1. - t;
        if 3. * s * s * t * 0.22 + 3. * s * t * t * 0.36 + t * t * t < time {
            low = t;
        } else {
            high = t;
        }
    }
    1. - (1. - (low + high) * 0.5).powi(3)
}

#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    target: f32,
    since: Instant,
}

impl Tween {
    fn at(value: f32, now: Instant) -> Self {
        Self {
            from: value,
            target: value,
            since: now,
        }
    }

    fn active(self, now: Instant, duration: Duration) -> bool {
        self.from != self.target && now.saturating_duration_since(self.since) < duration
    }

    fn value(self, now: Instant, duration: Duration) -> f32 {
        let t = (now.saturating_duration_since(self.since).as_secs_f32() / duration.as_secs_f32())
            .clamp(0., 1.);
        if t >= 1. {
            self.target
        } else {
            self.from + (self.target - self.from) * ease_out(t)
        }
    }

    fn retarget(&mut self, target: f32, now: Instant, duration: Duration) {
        if self.target != target {
            *self = Self {
                from: self.value(now, duration),
                target,
                since: now,
            };
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Session {
    #[default]
    Idle,
    Opening,
    Reopening,
    Video,
    Failed,
}

impl Session {
    pub(super) fn observe(self, transport: i32) -> Self {
        match transport {
            1 if matches!(self, Self::Video | Self::Reopening | Self::Failed) => Self::Reopening,
            1 => Self::Opening,
            2 | 3 => Self::Video,
            6 => Self::Failed,
            _ => Self::Idle,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MenuSpec {
    Bitrate,
    Mode {
        field: usize,
    },
    Setting {
        field: usize,
        first: f32,
        count: usize,
    },
}

impl MenuSpec {
    pub(super) fn len(self) -> usize {
        match self {
            Self::Bitrate => super::BITRATES.len(),
            Self::Mode { .. } => 2,
            Self::Setting { count, .. } => count,
        }
    }
}

pub(super) struct Menu {
    pub(super) spec: MenuSpec,
    pub(super) cursor: usize,
    pub(super) highlight: MenuHighlight,
    pub(super) trigger: gpui::FocusHandle,
    pub(super) window: AnyWindowHandle,
    pub(super) scroll: ScrollHandle,
}

pub(super) struct MenuHighlight(Tween);

impl MenuHighlight {
    pub(super) fn new(index: usize) -> Self {
        Self(Tween::at(index as f32, Instant::now()))
    }

    pub(super) fn set(&mut self, index: usize, animate: bool) {
        let now = Instant::now();
        if animate {
            self.0.retarget(index as f32, now, TOGGLE);
        } else {
            self.0 = Tween::at(index as f32, now);
        }
    }

    pub(super) fn position(&self) -> f32 {
        self.0.value(Instant::now(), TOGGLE)
    }

    pub(super) fn active(&self, now: Instant) -> bool {
        self.0.active(now, TOGGLE)
    }
}

pub(super) fn menu_cursor(index: usize, len: usize, key: &str) -> Option<usize> {
    match key {
        "up" | "left" => Some(index.checked_sub(1).unwrap_or(len - 1)),
        "down" | "right" => Some((index + 1) % len),
        "home" => Some(0),
        "end" => Some(len - 1),
        _ => None,
    }
}

fn menu_bounds(
    trigger: Bounds<Pixels>,
    desired: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Bounds<Pixels> {
    let inset = px(4.);
    let right = viewport.width - inset;
    let bottom = viewport.height - inset;
    let below = (trigger.bottom() + inset).clamp(inset, bottom.max(inset));
    let above = (trigger.top() - inset).clamp(inset, bottom.max(inset));
    let lower = (bottom - below).max(px(0.));
    let upper = (above - inset).max(px(0.));
    let open_below = desired.height <= lower || lower >= upper;
    let width = desired.width.min((right - inset).max(px(0.)));
    let height = desired.height.min(if open_below { lower } else { upper });
    Bounds::new(
        point(
            (trigger.right() - width).clamp(inset, (right - width).max(inset)),
            if open_below { below } else { above - height },
        ),
        size(width, height),
    )
}

pub(super) struct MenuAnchor {
    pub(super) menu: Option<Stateful<Div>>,
    pub(super) trigger: std::rc::Rc<Cell<Bounds<Pixels>>>,
    pub(super) minimum: Size<Pixels>,
    pub(super) keep_all_visible: bool,
    pub(super) progress: f32,
}

impl IntoElement for MenuAnchor {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for MenuAnchor {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let trigger = self.trigger.get();
        let mut bounds = menu_bounds(
            trigger,
            size(
                self.minimum.width.max(trigger.size.width),
                self.minimum.height,
            ),
            window.viewport_size(),
        );
        if self.keep_all_visible {
            let viewport = window.viewport_size();
            let margin = px(8.);
            let height = self
                .minimum
                .height
                .min((viewport.height - margin * 2.).max(px(0.)));
            let below = trigger.bottom() + margin;
            let above = trigger.top() - margin - height;
            let opens_above = below + height > viewport.height
                && trigger.top() > viewport.height - trigger.bottom();
            bounds.size.height = height;
            bounds.origin.y = (if opens_above { above } else { below })
                .clamp(margin, (viewport.height - height - margin).max(margin));
        }
        bounds.origin.y -= px(4. * (1. - self.progress));
        let mut menu = self
            .menu
            .take()?
            .w(bounds.size.width)
            .h(bounds.size.height)
            .into_any_element();
        menu.prepaint_as_root(
            bounds.origin,
            size(
                AvailableSpace::Definite(bounds.size.width),
                AvailableSpace::Definite(bounds.size.height),
            ),
            window,
            cx,
        );
        Some(menu)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        menu: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(menu) = menu {
            menu.paint(window, cx);
        }
    }
}

pub(super) struct ReversibleMotion {
    progress: Tween,
    duration: Duration,
    shortening: f32,
}

impl Default for ReversibleMotion {
    fn default() -> Self {
        Self {
            progress: Tween::at(0., Instant::now()),
            duration: Duration::ZERO,
            shortening: 1.,
        }
    }
}

impl ReversibleMotion {
    fn set(&mut self, open: bool, animate: bool, now: Instant, duration: Duration) {
        let target = if open { 1. } else { 0. };
        if !animate {
            self.progress = Tween::at(target, now);
            self.duration = Duration::ZERO;
            self.shortening = 1.;
        } else if self.progress.target != target {
            let from = self.value(now);
            self.shortening = if self.active(now) {
                // Both endpoints are binary. A direction change is a CSS reversal.
                let elapsed = now.saturating_duration_since(self.progress.since);
                let eased = ease_out(elapsed.as_secs_f32() / self.duration.as_secs_f32());
                (eased * self.shortening + 1. - self.shortening).clamp(0., 1.)
            } else {
                1.
            };
            self.duration = duration.mul_f32(self.shortening);
            self.progress = Tween {
                from,
                target,
                since: now,
            };
        }
    }

    pub(super) fn set_open(&mut self, open: bool, animate: bool, now: Instant) {
        self.set(
            open,
            animate,
            now,
            if open {
                DRAWER
            } else {
                Duration::from_millis(170)
            },
        );
    }

    pub(super) fn set_popup(&mut self, open: bool, animate: bool, now: Instant) {
        self.set(open, animate, now, if open { POPUP } else { TOGGLE });
    }

    pub(super) fn width(&self, now: Instant) -> i32 {
        (self.value(now) * super::QUICK_WIDTH as f32).round() as i32
    }

    pub(super) fn active(&self, now: Instant) -> bool {
        self.progress.active(now, self.duration)
    }

    pub(super) fn value(&self, now: Instant) -> f32 {
        if self.active(now) {
            self.progress.value(now, self.duration)
        } else {
            self.progress.target
        }
    }
}

pub(super) struct Motion {
    now: Instant,
    enabled: bool,
    pointer: bool,
    active: Cell<bool>,
    content: Tween,
    nav: [Option<Tween>; 2],
    switches: RefCell<BTreeMap<usize, Tween>>,
}

impl Default for Motion {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            now,
            enabled: false,
            pointer: false,
            active: Cell::new(false),
            content: Tween::at(1., now),
            nav: [None; 2],
            switches: RefCell::default(),
        }
    }
}

impl Motion {
    pub(super) fn input(&mut self, pointer: bool) {
        self.pointer = pointer;
    }

    pub(super) fn pointer_input(&self) -> bool {
        self.pointer
    }

    pub(super) fn begin(&mut self, enabled: bool) {
        self.now = Instant::now();
        self.enabled = enabled;
        self.active.set(false);
        if !enabled {
            self.content = Tween::at(1., self.now);
            self.nav = [None; 2];
            self.switches.get_mut().clear();
        }
    }

    fn entrance(&self, current: Tween, start: f32, duration: Duration, animate: bool) -> Tween {
        if self.enabled && animate {
            Tween {
                from: if current.active(self.now, duration) {
                    current.value(self.now, duration)
                } else {
                    start
                },
                target: 1.,
                since: self.now,
            }
        } else {
            Tween::at(1., self.now)
        }
    }

    pub(super) fn enter_content(&mut self, session: bool) {
        self.content = self.entrance(self.content, 0., CONTENT, session || self.pointer);
    }

    fn sample(&self, value: Tween, duration: Duration) -> f32 {
        if value.active(self.now, duration) {
            self.active.set(true);
        }
        value.value(self.now, duration)
    }

    pub(super) fn content_entrance(&self, stream: bool) -> (Pixels, f32) {
        let remaining = 1. - self.sample(self.content, CONTENT);
        if stream {
            (px(0.), 1. - 0.12 * remaining)
        } else {
            (px(14. * remaining), 1. - 0.46 * remaining)
        }
    }

    pub(super) fn nav_marker(&mut self, rail: usize, target: Option<f32>) -> Option<Pixels> {
        self.nav[rail] = target.map(|target| {
            let mut marker = self.nav[rail].unwrap_or_else(|| Tween::at(target, self.now));
            if self.enabled && self.pointer {
                marker.retarget(target, self.now, NAV);
                marker
            } else {
                Tween::at(target, self.now)
            }
        });
        self.nav[rail].map(|marker| px(self.sample(marker, NAV)))
    }

    pub(super) fn toggle_offset(&self, id: usize, enabled: bool) -> Pixels {
        let target = if enabled { 18. } else { 0. };
        let mut switches = self.switches.borrow_mut();
        let knob = switches
            .entry(id)
            .or_insert_with(|| Tween::at(target, self.now));
        if self.enabled && self.pointer {
            knob.retarget(target, self.now, TOGGLE);
        } else {
            *knob = Tween::at(target, self.now);
        }
        px(self.sample(*knob, TOGGLE))
    }

    pub(super) fn pending(&self) -> bool {
        self.active.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retargeting_in_both_directions_starts_at_the_painted_position() {
        let start = Instant::now();
        let halfway = start + NAV / 2;
        let mut value = Tween::at(0., start);
        value.retarget(41., start, NAV);
        let painted = value.value(halfway, NAV);
        assert!((0. ..41.).contains(&painted));
        value.retarget(0., halfway, NAV);
        assert_eq!(value.value(halfway, NAV), painted);
        let finish = halfway + NAV;
        assert_eq!(value.value(finish, NAV), 0.);
        assert!(!value.active(finish, NAV));
    }

    #[test]
    fn keyboard_and_disabled_motion_use_the_destination_immediately() {
        let mut motion = Motion::default();
        motion.begin(true);
        motion.enter_content(false);
        assert_eq!(motion.content_entrance(false), (px(0.), 1.));
        assert_eq!(motion.toggle_offset(7, false), px(0.));
        motion.input(true);
        assert_eq!(motion.toggle_offset(7, true), px(0.));
        assert!(motion.pending());
        motion.begin(false);
        assert_eq!(motion.toggle_offset(7, true), px(18.));
        assert!(!motion.pending());
    }

    #[test]
    fn page_entrance_settles_and_quick_navigation_continues_from_the_current_position() {
        let mut motion = Motion::default();
        motion.begin(true);
        motion.input(true);
        motion.enter_content(false);
        let (start, alpha) = motion.content_entrance(false);
        assert_eq!(start, px(14.));
        assert!(alpha < 0.6);
        motion.now += CONTENT / 4;
        let midway = motion.content_entrance(false);
        assert!(midway.0 < start && midway.0 > px(0.) && midway.1 > alpha);
        motion.enter_content(false);
        assert_eq!(motion.content_entrance(false), midway);
        assert_eq!(motion.content_entrance(true).0, px(0.));
        motion.now += CONTENT;
        assert_eq!(motion.content_entrance(false), (px(0.), 1.));
        motion.enter_content(false);
        motion.begin(false);
        assert_eq!(motion.content_entrance(false), (px(0.), 1.));
    }

    #[test]
    fn cursor_wraps_without_changing_the_checked_value() {
        for len in [2, 9] {
            assert_eq!(menu_cursor(0, len, "up"), Some(len - 1));
            assert_eq!(menu_cursor(len - 1, len, "down"), Some(0));
            assert_eq!(menu_cursor(1, len, "home"), Some(0));
            assert_eq!(menu_cursor(0, len, "end"), Some(len - 1));
            assert_eq!(menu_cursor(1, len, "escape"), None);
        }
    }

    #[test]
    fn popup_prefers_the_trigger_edges_then_fits_the_client() {
        let viewport = gpui::size(px(640.), px(480.));
        let menu = gpui::size(px(144.), px(226.));
        let trigger = |x, y| Bounds::new(point(px(x), px(y)), gpui::size(px(126.), px(36.)));
        assert_eq!(
            menu_bounds(trigger(470., 90.), menu, viewport).origin,
            point(px(452.), px(130.))
        );
        assert_eq!(
            menu_bounds(trigger(470., 398.), menu, viewport).origin,
            point(px(452.), px(168.))
        );
        assert_eq!(
            menu_bounds(trigger(555., 210.), menu, viewport).origin,
            point(px(492.), px(250.))
        );
        assert_eq!(
            menu_bounds(trigger(-29., 211.), menu, viewport).origin,
            point(px(4.), px(251.))
        );
    }

    #[test]
    fn long_menu_scrolls_without_covering_its_trigger_or_leaving_its_client() {
        let trigger = Bounds::new(point(px(18.), px(110.)), size(px(116.), px(31.)));
        let viewport = size(px(146.), px(216.));
        let desired = size(px(196.), px(250.));
        let menu = menu_bounds(trigger, desired, viewport);
        assert_eq!(menu.origin, point(px(4.), px(4.)));
        assert_eq!(menu.size, size(px(138.), px(102.)));
        assert_eq!(menu.bottom() + px(4.), trigger.top());
    }

    #[test]
    fn drawer_reverses_from_current_width_and_keyboard_is_immediate() {
        let now = Instant::now();
        let mut drawer = ReversibleMotion::default();
        drawer.set_open(true, true, now);
        let turn = now + Duration::from_millis(90);
        let partial = drawer.width(turn);
        assert!((1..super::super::QUICK_WIDTH).contains(&partial));
        drawer.set_open(false, true, turn);
        assert_eq!(drawer.width(turn), partial);
        let reopen = turn + Duration::from_millis(50);
        let shrinking = drawer.width(reopen);
        assert!(shrinking < partial);
        drawer.set_open(true, true, reopen);
        assert_eq!(drawer.width(reopen), shrinking);
        assert_eq!(drawer.width(reopen + DRAWER), super::super::QUICK_WIDTH);
        drawer.set_open(false, false, reopen);
        assert_eq!(drawer.width(reopen), 0);
    }

    #[test]
    fn session_chrome_reflects_native_status_without_holdover() {
        let opening = Session::Idle.observe(1);
        assert_eq!(opening, Session::Opening);
        let playing = opening.observe(2);
        assert_eq!(playing, Session::Video);
        assert_eq!(playing.observe(3), Session::Video);
        assert_eq!(playing.observe(1), Session::Reopening);
        let failed = playing.observe(6);
        assert_eq!(failed, Session::Failed);
        assert_eq!(failed.observe(1), Session::Reopening);
        assert_eq!(failed.observe(0), Session::Idle);
    }
}
