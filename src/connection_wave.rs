use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

const HANDOFF: Duration = Duration::from_millis(280);

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Phase {
    #[default]
    Ready,
    Loading,
    Confirmed(Instant),
}

impl Phase {
    pub(super) fn observe(self, transport: i32, now: Instant, animate: bool) -> Self {
        match (self, transport) {
            (_, 1 | 7) => Self::Loading,
            (Self::Loading, 2 | 3) if animate => Self::Confirmed(now),
            (Self::Confirmed(start), 2 | 3) if animate && now - start < HANDOFF => self,
            _ => Self::Ready,
        }
    }

    pub(super) fn confirming(self) -> bool {
        matches!(self, Self::Confirmed(_))
    }

    fn period(self) -> f64 {
        if self == Self::Ready { 3.2 } else { 1.15 }
    }
}

pub(super) struct ConnectionWave {
    pub(super) phase: Phase,
    started: Instant,
    offset: f64,
}

impl ConnectionWave {
    pub(super) fn new() -> Self {
        Self {
            phase: Phase::Ready,
            started: Instant::now(),
            offset: 0.,
        }
    }

    pub(super) fn set(view: &Entity<Self>, phase: Phase, cx: &mut App) {
        if view.read(cx).phase != phase {
            view.update(cx, |wave, cx| {
                let now = Instant::now();
                wave.offset = (wave.offset
                    + (now - wave.started).as_secs_f64() / wave.phase.period())
                .fract();
                wave.started = now;
                wave.phase = phase;
                cx.notify();
            });
        }
    }

    pub(super) fn band(&self, moving: bool) -> impl IntoElement + use<> {
        let phase = self.phase;
        let started = self.started;
        let offset = self.offset;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if !window.content_mask().bounds.intersects(&bounds) {
                    return;
                }
                let animate = moving && super::chrome::animations_enabled();
                let now = Instant::now();
                let tint = match phase {
                    Phase::Ready => super::ACCENT,
                    Phase::Loading => 0x8ce8aa,
                    Phase::Confirmed(_) => 0x72acff,
                };
                let time = if animate {
                    offset + (now - started).as_secs_f64() / phase.period()
                } else {
                    0.
                };
                let angle = time.fract() as f32 * std::f32::consts::TAU;
                let width = f32::from(bounds.size.width);
                let front = match phase {
                    Phase::Confirmed(start) if animate => {
                        Some((now - start).as_secs_f32() / HANDOFF.as_secs_f32())
                    }
                    _ => None,
                };
                for col in 0..(width / 5.) as usize {
                    let x = col as f32 * 5.;
                    let ridge = 1.5 + 1.4 * (x / 45. - angle).sin();
                    let glow = front.map_or(0., |t| (1. - (x / width - t).abs() * 7.).max(0.));
                    for row in 0..4 {
                        let light = (1. - (row as f32 - ridge).abs() / 1.45).max(0.);
                        let alpha = (0.09 + 0.78 * light + 0.5 * glow).min(1.);
                        let origin = bounds.origin + point(px(x), px(row as f32 * 5.));
                        window.paint_quad(fill(
                            Bounds::new(origin, size(px(2.), px(2.))),
                            rgba(tint << 8 | (alpha * 255.) as u32),
                        ));
                    }
                }
                if animate {
                    window.request_animation_frame();
                }
            },
        )
        .w_full()
        .h(px(17.))
        .flex_shrink_0()
    }
}

impl Render for ConnectionWave {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.band(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, HANDOFF, Instant, Phase};

    #[test]
    fn native_video_confirms_once_and_then_releases_the_player() {
        let now = Instant::now();
        let loading = Phase::Ready.observe(1, now, true);
        assert_eq!(loading.observe(7, now, true), Phase::Loading);
        assert_eq!(
            loading.observe(1, now + Duration::from_secs(30), true),
            Phase::Loading
        );
        let confirmed = loading.observe(2, now, true);
        assert_eq!(confirmed, Phase::Confirmed(now));
        assert_eq!(confirmed.observe(3, now + HANDOFF / 2, true), confirmed);
        let done = confirmed.observe(2, now + HANDOFF, true);
        assert_eq!(done.observe(2, now + HANDOFF, true), Phase::Ready);
        assert_eq!(done, Phase::Ready);
    }

    #[test]
    fn failures_cancellation_and_reduced_motion_skip_the_handoff() {
        let now = Instant::now();
        for phase in [Phase::Loading, Phase::Confirmed(now)] {
            for transport in [0, 4, 5, 6] {
                assert_eq!(phase.observe(transport, now, true), Phase::Ready);
            }
            assert_eq!(phase.observe(2, now, false), Phase::Ready);
        }
    }
}
