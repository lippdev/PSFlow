use gpui::{prelude::*, *};
use std::sync::Arc;

pub(super) fn body_font() -> Font {
    Font {
        features: FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
        ..font(super::BODY_FONT)
    }
}

/// Apply CSS-style tracking to single-line display text. Delegate wrapping
/// and measurement to GPUI so narrow windows still lay out complete text.
pub(super) struct TrackedText {
    text: &'static str,
    spacing_em: f32,
}

impl TrackedText {
    pub(super) fn new(text: &'static str, spacing_em: f32) -> Self {
        Self { text, spacing_em }
    }
}

impl IntoElement for TrackedText {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for TrackedText {
    type RequestLayoutState = TextLayout;
    type PrepaintState = Option<(ShapedLine, Pixels)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, TextLayout) {
        self.text.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut TextLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.text
            .prepaint(id, inspector_id, bounds, layout, window, cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        if bounds.size.height >= line_height * 1.5 {
            return None;
        }
        let mut line = window.text_system().shape_line(
            self.text.into(),
            font_size,
            &[style.to_run(self.text.len())],
            None,
        );
        let spacing = font_size * self.spacing_em;
        let mut runs = line.runs.clone();
        let mut cluster = None;
        let mut offset = px(0.);
        for glyph in runs.iter_mut().flat_map(|run| &mut run.glyphs) {
            if cluster.is_some_and(|index| index != glyph.index) {
                offset += spacing;
            }
            cluster = Some(glyph.index);
            glyph.position.x += offset;
        }
        let tracked = LineLayout {
            font_size,
            width: line.width + offset + spacing,
            ascent: line.ascent,
            descent: line.descent,
            len: line.len(),
            runs,
        };
        *std::ops::DerefMut::deref_mut(&mut line) = Arc::new(tracked);
        Some((line, line_height))
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut TextLayout,
        tracked: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((line, line_height)) = tracked {
            let _ = line.paint(bounds.origin, *line_height, window, cx);
        } else {
            self.text
                .paint(id, inspector_id, bounds, layout, &mut (), window, cx);
        }
    }
}
