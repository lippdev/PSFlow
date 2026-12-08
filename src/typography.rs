use gpui::{prelude::*, *};
use std::borrow::Cow;
use std::sync::Arc;

pub(super) fn register_fonts(text_system: &TextSystem) {
    text_system
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/JetBrainsMono-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-400.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-500.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-600.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-700.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-520.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-560.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-620.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-650.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-660.ttf")),
            Cow::Borrowed(include_bytes!("../assets/SourceSans3-680.ttf")),
            Cow::Borrowed(include_bytes!("../assets/BricolageGrotesque-700.ttf")),
            Cow::Borrowed(include_bytes!("../assets/BricolageGrotesque-740.ttf")),
            Cow::Borrowed(include_bytes!("../assets/BricolageGrotesque-780.ttf")),
            Cow::Borrowed(include_bytes!("../assets/BricolageGrotesque-800.ttf")),
        ])
        .expect("carregar fontes do PSFlow");
}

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

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::register_fonts;
    use gpui::{
        AppContext, Application, EmptyView, Font, FontWeight, TextRun, WindowOptions, font, px, rgb,
    };

    #[test]
    fn native_titles_and_technical_values_use_their_embedded_fonts() {
        Application::headless().run(|cx| {
            register_fonts(cx.text_system());
            let window = cx
                .open_window(
                    WindowOptions {
                        show: false,
                        focus: false,
                        ..Default::default()
                    },
                    |_, cx| cx.new(|_| EmptyView),
                )
                .unwrap();

            window
                .update(cx, |_, window, _| {
                    let text_system = window.text_system();
                    assert!(
                        text_system
                            .all_font_names()
                            .iter()
                            .any(|family| family == crate::DISPLAY_FONT),
                        "DirectWrite did not register the Bricolage family under the name used by PSFlow"
                    );
                    let title = "Ajustes rápidos";
                    let mono = font(crate::MONO_FONT);
                    assert!(text_system.all_font_names().iter().any(|family| family == crate::MONO_FONT));
                    let value = "100 Mbps";
                    let mono_line = text_system.shape_line(
                        value.into(),
                        px(13.),
                        &[TextRun {
                            len: value.len(),
                            font: mono.clone(),
                            color: rgb(0xffffff).into(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        }],
                        None,
                    );
                    let mono_id = text_system.resolve_font(&mono);
                    assert_ne!(mono_id, text_system.resolve_font(&font(".SystemUIFont")));
                    assert!(!mono_line.runs.is_empty() && mono_line.runs.iter().all(|run| run.font_id == mono_id));
                    for weight in [700., 740., 780., 800.] {
                        let weight = FontWeight(weight);
                        let display = Font {
                            weight,
                            ..font(crate::DISPLAY_FONT)
                        };
                        let fallback = Font {
                            weight,
                            ..font(".SystemUIFont")
                        };
                        let shaped = text_system.shape_line(
                            title.into(),
                            px(39.),
                            &[TextRun {
                                len: title.len(),
                                font: display.clone(),
                                color: rgb(0xffffff).into(),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            }],
                            None,
                        );
                        let display_id = text_system.resolve_font(&display);
                        let fallback_id = text_system.resolve_font(&fallback);
                        assert!(
                            !shaped.runs.is_empty()
                                && shaped.runs.iter().all(|run| {
                                    run.font_id == display_id && run.font_id != fallback_id
                                }),
                            "DirectWrite did not use Bricolage for weight {weight:?}"
                        );
                    }
                })
                .unwrap();
            cx.quit();
        });
    }
}
