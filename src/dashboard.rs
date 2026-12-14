use super::*;
use std::borrow::Cow;
use std::sync::Arc;

fn panel_surface() -> Div {
    div()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_xl()
}

const NR_PRIMARY: &[&str] = &["nrLayers[0].sizePolicy", "nrLayers[0].model.intensity"];

fn range_value(min: f32, max: f32, step: f32, ratio: f32) -> f32 {
    (min + ((max - min) * ratio.clamp(0., 1.) / step).round() * step).clamp(min, max)
}

fn fg_field_visible(path: &str, backend: u32) -> bool {
    let external = backend >= next_boost_fg::FIRST_EXTERNAL;
    match path {
        "frameGenerationBackend" | "multiplier" | "nvidiaReflex" | "amdAntiLag" => true,
        "finalFpsOnly" | "nextBoostHud" | "nextBoostLowDelay" => external,
        "vfgQuality" | "vfgAutoRegulate" => backend == 4,
        "fgMotion" => !external && !matches!(backend, 4 | 6 | 7),
        "hudLock" => !external && backend != 1,
        _ => !external,
    }
}

pub(super) struct Assets;

const ICONS: &[(&str, &[u8])] = &[
    ("House.svg", include_bytes!("../assets/House.svg")),
    (
        "SlidersHorizontal.svg",
        include_bytes!("../assets/SlidersHorizontal.svg"),
    ),
    ("Sparkles.svg", include_bytes!("../assets/Sparkles.svg")),
    ("Layers3.svg", include_bytes!("../assets/Layers3.svg")),
    ("Settings2.svg", include_bytes!("../assets/Settings2.svg")),
    ("Gamepad2.svg", include_bytes!("../assets/Gamepad2.svg")),
    ("Play.svg", include_bytes!("../assets/Play.svg")),
    ("Power.svg", include_bytes!("../assets/Power.svg")),
    ("Film.svg", include_bytes!("../assets/Film.svg")),
    ("Search.svg", include_bytes!("../assets/Search.svg")),
    (
        "ChevronRight.svg",
        include_bytes!("../assets/ChevronRight.svg"),
    ),
    ("X.svg", include_bytes!("../assets/X.svg")),
    ("Pin.svg", include_bytes!("../assets/Pin.svg")),
    ("Pause.svg", include_bytes!("../assets/Pause.svg")),
    ("Maximize.svg", include_bytes!("../assets/Maximize.svg")),
    (
        "PictureInPicture2.svg",
        include_bytes!("../assets/PictureInPicture2.svg"),
    ),
    ("RotateCcw.svg", include_bytes!("../assets/RotateCcw.svg")),
    ("Check.svg", include_bytes!("../assets/Check.svg")),
    ("WifiAlert.svg", include_bytes!("../assets/WifiAlert.svg")),
    ("dualsense.svg", include_bytes!("../assets/dualsense.svg")),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS.iter().map(|(name, _)| (*name).into()).collect())
    }
}

fn icon(path: &'static str, color: u32) -> Svg {
    svg()
        .path(path)
        .size(px(16.))
        .flex_shrink_0()
        .text_color(rgb(color))
}

struct BrandMark;

impl Asset for BrandMark {
    type Source = u32;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(side: u32, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            let original = image::load_from_memory_with_format(
                include_bytes!("../assets/psflow-logo.png"),
                image::ImageFormat::Png,
            )?;
            let mut pixels = original
                .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
                .into_rgba8();
            // GPUI uploads RenderImage textures in BGRA order.
            for pixel in pixels.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
        }
    }
}

fn brand_mark(side: f32) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        let physical_side = (side * window.scale_factor()).round().max(1.) as u32;
        window.use_asset::<BrandMark>(&physical_side, cx)
    })
    .size(px(side))
    .flex_shrink_0()
    .object_fit(ObjectFit::Contain)
}

const AA_METHODS: [&str; 5] = ["FXAA", "SMAA", "MLAA", "NVIDIA DLAA", "AMD FSR Native AA"];

fn field_options(
    field: &quality::Field,
    quick: bool,
    backend: u32,
    aa_method: u32,
) -> (&'static str, &'static [&'static str]) {
    let external = backend >= next_boost_fg::FIRST_EXTERNAL;
    let (label, options): (&str, &[&str]) = match field.path {
        "frameGenerationBackend" if external => (
            "Generator",
            &["Next Boost FG", "NVIDIA DLSS MFG", "Intel XeSS MFG"],
        ),
        "frameGenerationBackend" => (
            "Generator",
            &[
                "NVIDIA DLSS FG",
                "Intel XeSS FG",
                "AMD FSR 3.1",
                "AMD FSR 4 ML",
                "NVIDIA VFG (internal)",
                "ANR FG",
                "AMD FRC",
                "RIFE",
            ],
        ),
        "nrRuntime" => (
            "Noise reduction runtime",
            &[
                "Optimized · RTX 20, 30 and 40",
                "Original package · RTX 50",
                "Radeon · experimental (model required)",
            ],
        ),
        "finalFpsOnly" => (
            if quick {
                "FPS counter"
            } else {
                "Frame rate counter"
            },
            if quick {
                &["Source → output", "Output only"]
            } else {
                &["Source / generated output", "Final FPS only"]
            },
        ),
        "fgMotion" | "nrMotion" | "srMotion" => {
            ("Motion source", &["No motion", "Optical flow", "Automatic"])
        }
        "vfgQuality" => (
            "VFG quality",
            &[
                "Low",
                "Medium",
                "High",
                "High + medium",
                "High + low",
                "Medium + low",
            ],
        ),
        "multiplier" => (
            "Multiplier",
            &["Off", "2×", "3×", "4×", "5×", "6×", "7×", "8×"]
                [..quality::fg_limit(backend) as usize],
        ),
        "antiAlias.quality" if aa_method == 0 => ("AA quality", &["Medium", "High", "Ultra"]),
        "antiAlias.quality" => ("AA quality", &["Low", "Medium", "High", "Ultra"]),
        "nrReuse" => (
            "Frame reuse",
            &[
                "Disabled",
                "Auto",
                "Every 2 frames",
                "Every 3 frames",
                "Every 4 frames",
            ],
        ),
        "srTarget" | "dualSrTarget" => (
            if field.path == "srTarget" {
                "Output resolution"
            } else {
                "Second pass output"
            },
            &["1440p · QHD", "4K", "8K", "5K", "6K", "7K"],
        ),
        "srOutput" => (
            "Output after SR",
            &[
                "Keep target",
                "Original resolution",
                "1440p",
                "4K",
                "5K",
                "6K",
                "7K",
            ],
        ),
        "srPrescale" => (
            "Prescaling",
            &["Disabled", "720p", "900p", "1080p", "1440p"],
        ),
        "videoSrQuality" | "dualSrQuality" => (
            "Algorithm",
            &[
                "DLSS",
                "RTX · Low",
                "RTX · Medium",
                "RTX · High",
                "RTX · Ultra",
                "FSR",
            ],
        ),
        _ if field.path.ends_with(".sizePolicy") => (
            "Processing resolution",
            &["1080p · default", "Native", "480p", "720p", "900p", "1440p"],
        ),
        "lowLatency" => ("Processing order", &["After upscaling", "Before upscaling"]),
        "antiAlias.method" => ("Method", &AA_METHODS),
        "antiAlias.temporal" => ("Temporal accumulation", &["Disabled", "T2x", "4x"]),
        "nrLayerCount" => ("DLSS NR layers", &[]),
        "nrHoldStrength" => ("Stabilization", &[]),
        _ => (field.label, &[]),
    };
    let label = if quick {
        match field.path {
            "nr" => "DLSS 5",
            "sr" => "Super resolution",
            "multiplier" => "Multiplier",
            "antiAlias.enabled" => "Smooth edges",
            "antiAlias.method" => "Filter",
            "videoHdr.enabled" => "Video HDR",
            _ => label,
        }
    } else {
        label
    };
    (label, options)
}

impl Portal {
    pub(super) fn page_header(
        &self,
        title: &'static str,
        subtitle: &'static str,
        width: f32,
        searchable: bool,
        reset: Option<ResetScope>,
        cx: &Context<Self>,
    ) -> Div {
        let overview = title == "Remote Play.";
        let title_size = if overview && width <= 1140. {
            39.
        } else if overview {
            (width * 0.036).clamp(39., 49.)
        } else {
            (width * 0.032).clamp(32., 42.)
        };
        let heading = div()
            .min_w_0()
            .when(searchable || reset.is_some(), |d| {
                d.flex_1().min_w(px(280.))
            })
            .child(
                div()
                    .font_family(DISPLAY_FONT)
                    .text_size(px(title_size))
                    .line_height(relative(1.12))
                    .font_weight(FontWeight(780.))
                    .child(TrackedText::new(title, -0.045)),
            )
            .child(
                div()
                    .mt_2()
                    .max_w(px(if overview { 445. } else { 420. }))
                    .text_size(px(if overview { 16. } else { 15.5 }))
                    .line_height(relative(1.5))
                    .text_color(rgb(MUTED))
                    .child(subtitle),
            );
        let tools = div()
            .ml_auto()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .when(searchable, |d| {
                d.child(
                    div()
                        .id("filter-settings")
                        .track_focus(&self.search_focus)
                        .w(px(if width <= 1140. { 196. } else { 232. }))
                        .h(px(40.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon("Search.svg", MUTED))
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(CONTROL_BORDER))
                        .bg(rgb(0x15171a))
                        .focus(|d| d.border_color(rgb(FOCUS)))
                        .cursor_text()
                        .text_size(px(13.5))
                        .text_color(rgb(if self.quality_query.is_empty() {
                            MUTED
                        } else {
                            TEXT
                        }))
                        .child(if self.quality_query.is_empty() {
                            tr("Search settings…").into()
                        } else {
                            self.quality_query.clone()
                        }),
                )
            })
            .when_some(reset, |d, scope| {
                d.child(
                    Self::button_base(36_010, Action::AskReset(scope), cx)
                        .h(px(40.))
                        .gap_2()
                        .text_size(px(14.5))
                        .child(icon("RotateCcw.svg", TEXT))
                        .child(tr("Restore defaults")),
                )
            });
        let heading_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap_4()
            .child(heading)
            .when(searchable || reset.is_some(), |d| d.child(tools));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .mb_4()
            .flex_shrink_0()
            .child(heading_row)
            .child(if self.modal_open() {
                self.connection_wave.read(cx).band(false).into_any_element()
            } else {
                self.connection_wave.clone().into_any_element()
            })
    }

    pub(super) fn effect_health(&self, fg: bool) -> Div {
        if !matches!(self.status, 2..=3) {
            return div();
        }
        if fg
            && self.setting_value("frameGenerationBackend") as u32 >= next_boost_fg::FIRST_EXTERNAL
        {
            let label = if self.next_boost_fg.status != next_boost_fg::Status::Idle {
                self.next_boost_fg.status.label()
            } else if self.setting_value("multiplier") <= 1. {
                tr("Next Boost is off").into()
            } else {
                tr("Next Boost is ready · start a stream").into()
            };
            return div().text_sm().text_color(rgb(MUTED)).child(label);
        }
        let multiplier = self.effect_status & 15;
        let requested = self.setting_value("multiplier") as i32;
        let vfg = fg && self.setting_value("frameGenerationBackend") == 4.;
        let nr_active = self.effect_status & 16 != 0;
        let status = if self.effect_status & 32 != 0 {
            tr("Applying settings…").into()
        } else if fg && requested > 1 && multiplier != requested {
            msg!(
                "Requested {requested}× · applied {actual}×. See the log for details.",
                requested = requested,
                actual = multiplier.max(1)
            )
        } else if vfg && multiplier > 1 {
            if self.effect_status & (1 << 15) == 0 {
                if self.effect_status & 64 != 0 {
                    tr("Internal NVIDIA VFG is unconfirmed · see the log").into()
                } else {
                    msg!(
                        "Internal NVIDIA VFG · {multiplier}× · waiting for generated frames",
                        multiplier = multiplier
                    )
                }
            } else {
                let protection = match (self.effect_status >> 16) & 15 {
                    15 => tr("HUD protection on"),
                    1..=14 => tr("partial HUD protection"),
                    0 if self.setting_value("hudLock") != 0. => tr("HUD protection unavailable"),
                    _ => tr("HUD protection off"),
                };
                msg!(
                    "Internal NVIDIA VFG · {multiplier}× applied · {protection}",
                    multiplier = multiplier,
                    protection = protection
                )
            }
        } else if fg && multiplier > 1 {
            msg!("Active · {multiplier}× applied", multiplier = multiplier)
        } else if !fg && nr_active {
            tr("DLSS NR active on video").into()
        } else if !fg && self.setting_value("nr") != 0. {
            tr("DLSS NR requested · waiting for the engine").into()
        } else {
            tr("Off for this stream").into()
        };
        div().text_sm().text_color(rgb(MUTED)).child(status)
    }

    pub(super) fn setting_value(&self, path: &str) -> f32 {
        let index = self.fields.iter().position(|f| f.path == path).unwrap();
        self.values[index]
    }

    pub(super) fn applied_feedback(&self, i: usize, elapsed: std::time::Duration) -> String {
        let status = self.effect_status;
        let field = self.fields[i].path;
        let wanted = self.values[i] as u32;
        let (name, actual) = match field {
            "nvidiaReflex" => ("NVIDIA Reflex Low Latency", u32::from(self.reflex_active)),
            "amdAntiLag" => ("AMD Radeon Anti-Lag 2", u32::from(self.anti_lag_active)),
            "nr" => ("DLSS 5", (status >> 4 & 1) as u32),
            "sr" => (tr("Super resolution"), (status >> 7 & 1) as u32),
            "srTarget" if status & 128 != 0 => {
                (tr("Super resolution target"), (status >> 11 & 7) as u32)
            }
            "srTarget" => (tr("Super resolution target"), u32::MAX),
            "antiAlias.enabled" => (tr("Anti-aliasing"), (status >> 8 & 1) as u32),
            "antiAlias.method" if status & (1 << 8) == 0 => (tr("Filter"), u32::MAX),
            "antiAlias.method" => (
                tr("Filter"),
                ((status >> 9 & 3) | (status >> 18 & 4)) as u32,
            ),
            "multiplier"
                if self.setting_value("frameGenerationBackend") as u32
                    >= next_boost_fg::FIRST_EXTERNAL =>
            {
                if self.next_boost_fg.status.failed()
                    || self.next_boost_fg.status == next_boost_fg::Status::CapturePaused
                {
                    return self.next_boost_fg.status.label();
                }
                (
                    tr("Frame Gen"),
                    self.next_boost_fg.applied_multiplier.max(1),
                )
            }
            "multiplier" => (
                tr("Frame Gen"),
                if status & (1 << 14) != 0 {
                    (status & 15) as u32
                } else {
                    1
                },
            ),
            _ => return String::new(),
        };
        if status & 32 == 0 && actual == wanted {
            let value = match field {
                "multiplier" if wanted > 1 => msg!("{wanted}× active", wanted = wanted),
                "multiplier" => tr("off").into(),
                "antiAlias.method" => AA_METHODS[wanted as usize].into(),
                "srTarget" => ["1440p", "4K", "8K", "5K", "6K", "7K"][wanted as usize].into(),
                _ if wanted == 0 => tr("off").into(),
                _ => tr("active").into(),
            };
            format!("{name} · {value}")
        } else if elapsed.as_secs() >= 5 {
            if field == "amdAntiLag" && wanted == 1 && actual == 0 {
                return tr("AMD Radeon Anti-Lag 2 is unavailable for this session.").into();
            }
            if field == "multiplier" {
                msg!(
                    "Frame Gen · engine reports {actual}×",
                    actual = actual.max(1)
                )
            } else if status & 64 != 0 {
                msg!("{name} · engine reported an error", name = name)
            } else {
                msg!("{name} · awaiting engine confirmation", name = name)
            }
        } else {
            msg!("{name} · applying…", name = name)
        }
    }

    fn select_menu<L: Into<SharedString>>(
        &self,
        trigger: Stateful<Div>,
        spec: chrome::MenuSpec,
        selected: usize,
        options: impl IntoIterator<Item = L>,
        quick: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let open = self
            .menu
            .as_ref()
            .filter(|menu| menu.spec == spec && (menu.window != self.main_window.into()) == quick);
        let interactive = open.is_some();
        let painted = open.or_else(|| {
            self.closing_menu.as_ref().filter(|menu| {
                menu.spec == spec && (menu.window != self.main_window.into()) == quick
            })
        });
        let progress = self.popup_motion.value(std::time::Instant::now());
        let open_chevron = interactive;
        let trigger = trigger.gap(px(8.)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let center = bounds.center();
                    let direction = if open_chevron { -1. } else { 1. };
                    let mut path = PathBuilder::stroke(px(1.5));
                    path.move_to(point(center.x - px(4.), center.y - px(2. * direction)));
                    path.line_to(point(center.x, center.y + px(2. * direction)));
                    path.line_to(point(center.x + px(4.), center.y - px(2. * direction)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(TEXT));
                    }
                },
            )
            .size(px(12.))
            .flex_shrink_0(),
        );
        let mode = matches!(spec, chrome::MenuSpec::Mode { .. });
        let fg_select = matches!(spec, chrome::MenuSpec::Setting { field, .. } if self.fields[field].group == "Frame Generation");
        let full = quick
            && (mode
                || matches!(spec, chrome::MenuSpec::Setting { field, .. } if self.fields[field].path == "frameGenerationBackend"));
        let wrapper = div()
            .relative()
            .when(!quick, |d| d.flex_shrink_0())
            .when(quick, |d| d.min_w_0().max_w_full())
            .when(full, |d| d.w_full())
            .when(!quick && (mode || fg_select), |d| {
                d.w(px(224.)).max_w_full()
            })
            .child(trigger);
        let Some(open) = painted else {
            return wrapper.into_any_element();
        };
        let trigger_bounds = Rc::new(std::cell::Cell::new(Bounds::default()));
        let bounds = trigger_bounds.clone();
        let outside = trigger_bounds.clone();
        let bitrate = spec == chrome::MenuSpec::Bitrate;
        let row_height = if bitrate { 31. } else { 30. };
        let menu = div()
            .id("chrome-menu")
            .when(interactive, |menu| menu.track_focus(&self.menu_focus))
            .track_scroll(&open.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if bitrate { 0x565966 } else { CONTROL_BORDER }))
            .bg(rgb(PANEL))
            .p(px(if bitrate { 8. } else { 4. }))
            .gap(px(if bitrate { 4. } else { 0. }))
            .opacity(progress)
            .relative()
            .shadow_lg()
            .when(interactive, |menu| {
                menu.occlude().on_mouse_down_out(cx.listener(
                    move |p, event: &MouseDownEvent, w, cx| {
                        if !outside.get().contains(&event.position) {
                            p.chrome.input(true);
                            p.close_menu(w, false);
                            cx.notify();
                        }
                    },
                ))
            })
            .when(bitrate, |menu| {
                menu.child(
                    div()
                        .px_2()
                        .h(px(22.))
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child(if matches!(self.status, 1..=3) {
                            tr("Applies on the next connection")
                        } else {
                            tr("Bandwidth limit")
                        }),
                )
            })
            .when(bitrate, |menu| {
                menu.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .top(px(34. + 35. * open.highlight.position()))
                        .h(px(31.))
                        .rounded_md()
                        .bg(rgba(0xffffff17)),
                )
            })
            .children(options.into_iter().enumerate().map(|(i, label)| {
                Self::menu_item(
                    i,
                    label,
                    selected == i,
                    interactive && open.cursor == i && (!bitrate || !self.chrome.pointer_input()),
                    interactive,
                    bitrate,
                    self.menu_action(spec, i),
                    cx,
                )
                .min_h(px(row_height))
                .flex_shrink_0()
            }));

        wrapper
            .child(
                canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                deferred(chrome::MenuAnchor {
                    menu: Some(menu),
                    trigger: trigger_bounds,
                    keep_all_visible: bitrate,
                    progress,
                    minimum: size(
                        px(if bitrate { 188. } else { 184. }),
                        px(row_height * spec.len() as f32 + if bitrate { 76. } else { 10. }),
                    ),
                })
                .with_priority(2),
            )
            .into_any_element()
    }

    fn menu_item(
        id: usize,
        label: impl Into<SharedString>,
        checked: bool,
        focused: bool,
        interactive: bool,
        bitrate: bool,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(("menu-option", id))
            .min_h(px(24.))
            .px(px(if bitrate { 8. } else { 12. }))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .border_1()
            .border_color(if focused {
                rgb(FOCUS).into()
            } else {
                transparent_black()
            })
            .rounded_md()
            .when(checked, |d| d.bg(rgba(0xffffff24)))
            .when(interactive, |d| {
                d.hover(|d| d.bg(rgb(BUTTON_HOVER))).cursor_pointer()
            })
            .text_size(px(if bitrate { 14.5 } else { 13.5 }))
            .line_height(relative(1.5))
            .font_weight(match (bitrate, checked) {
                (true, true) => FontWeight(680.),
                (true, false) => FontWeight::NORMAL,
                (false, true) => FontWeight::SEMIBOLD,
                (false, false) => FontWeight::MEDIUM,
            })
            .child(div().min_w_0().child(label.into()))
            .when(checked, |d| d.child(icon("Check.svg", TEXT)))
            .when(interactive && bitrate, |row| {
                row.on_hover(cx.listener(move |p, hovered: &bool, _, cx| {
                    if *hovered && let Some(menu) = p.menu.as_mut() {
                        menu.highlight.set(id, chrome::animations_enabled());
                        cx.notify();
                    }
                }))
            })
            .when(interactive, |row| {
                row.on_click(cx.listener(move |p, event: &ClickEvent, w, cx| {
                    p.chrome.input(!event.is_keyboard());
                    p.act(action, w, cx);
                }))
            })
    }

    pub(super) fn connection_warning() -> Div {
        div()
            .flex()
            .items_center()
            .h(px(38.))
            .px_3()
            .gap_2()
            .rounded_md()
            .bg(rgb(0x191b1d))
            .text_color(rgb(0xf5f4f1))
            .text_size(px(15.))
            .whitespace_nowrap()
            .child(icon("WifiAlert.svg", 0xffcf84).size(px(19.)))
            .child(tr("Unstable connection"))
    }

    fn player_pill(value: impl Into<SharedString>, color: Option<u32>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py(px(5.))
            .rounded_full()
            .bg(rgb(BUTTON))
            .border_1()
            .border_color(rgb(CONTROL_BORDER))
            .text_size(px(12.))
            .font_family(MONO_FONT)
            .text_color(rgb(TEXT))
            .when_some(color, |d, color| {
                d.child(div().size(px(7.)).rounded_full().bg(rgb(color)))
            })
            .child(value.into())
    }

    pub(super) fn connection_wait(
        &self,
        session: chrome::Session,
        confirming: bool,
        cx: &Context<Self>,
    ) -> Div {
        panel_surface()
            .p_5()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .font_family(DISPLAY_FONT)
                    .text_size(px(30.))
                    .font_weight(FontWeight::BOLD)
                    .child(if confirming {
                        tr("PS5 connected")
                    } else if session == chrome::Session::Reopening {
                        tr("Reconnecting to PS5…")
                    } else {
                        tr("Connecting to PS5…")
                    }),
            )
            .child(
                div()
                    .text_color(rgb(MUTED))
                    .child(tr("Video will appear when the console starts streaming.")),
            )
            .when(!confirming, |d| {
                d.child(Self::button(9100, tr("Cancel"), Action::Stop, cx))
            })
    }

    fn pause_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        let (label, glyph) = if self.status == 3 {
            (tr("Continue"), "Play.svg")
        } else {
            (tr("Pause"), "Pause.svg")
        };
        Self::button_base(91_024, Action::TogglePause, cx)
            .gap_2()
            .child(icon(glyph, TEXT))
            .child(label)
    }

    pub(super) fn playback_chrome(&self, cx: &Context<Self>) -> Div {
        let row = div()
            .w_full()
            .h(px(48.))
            .flex()
            .items_center()
            .justify_between()
            .px_2()
            .gap_1();
        if self.player_edge == 1 {
            row.child(brand_mark(24.))
                .child(if self.local_preview {
                    tr("Local video")
                } else {
                    "PS5"
                })
                .child(Self::button(
                    91020,
                    if self.local_preview {
                        tr("Close video")
                    } else {
                        tr("Disconnect")
                    },
                    Action::Stop,
                    cx,
                ))
                .child(Self::button(91022, "PiP · F9", Action::TogglePip, cx))
                .child(Self::button(
                    91023,
                    if self.fullscreen {
                        tr("Exit full screen · F11")
                    } else {
                        tr("Full screen · F11")
                    },
                    Action::Fullscreen,
                    cx,
                ))
        } else {
            row.child(Self::button(
                91025,
                if self.stretch {
                    tr("Stretch to fit")
                } else {
                    tr("Keep aspect ratio")
                },
                Action::ToggleStretch,
                cx,
            ))
            .when(self.can_pause(), |d| d.child(self.pause_button(cx)))
            .child(Self::button(
                91021,
                tr("Quick settings · F10"),
                Action::OpenQuick,
                cx,
            ))
        }
    }

    fn transmission_panel(&self, cx: &Context<Self>) -> Div {
        let sample = self.reception;
        let (status, color) = match self.status {
            3 => (tr("Paused"), MUTED),
            2 if self.connection_unstable => (tr("Unstable"), 0xffcf84),
            2 if self.reception_reader.is_none() => (tr("Data unavailable"), MUTED),
            2 if sample.is_some() => (tr("Stable"), 0xa1d5b1),
            2 => (tr("Measuring…"), MUTED),
            _ => (tr("Waiting for video"), MUTED),
        };
        let label =
            |text: &'static str| div().text_size(px(14.)).text_color(rgb(MUTED)).child(text);
        let value = |text: Option<String>| {
            div()
                .font_family(MONO_FONT)
                .text_size(px(13.))
                .whitespace_nowrap()
                .child(text.unwrap_or_else(|| "—".into()))
        };
        let row = |name, data| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .min_h(px(29.))
                .child(label(name))
                .child(value(data))
        };
        let fps = |name, rate: Option<u32>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(name))
                .child(value(rate.map(|n| format!("{n} fps"))))
        };
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(rgb(BORDER))
            .pt_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Stream")))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(color))
                            .child(status),
                    ),
            )
            .child(label(tr("Received bitrate")))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .pb_2()
                    .mb_1()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(
                        div()
                            .font_family(DISPLAY_FONT)
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(30.))
                            .line_height(relative(1.2))
                            .child(sample.map_or_else(
                                || "—".into(),
                                |s| player::mbps(s.received_bps, i18n::current().decimal),
                            )),
                    )
                    .when(sample.is_some(), |d| {
                        d.child(value(Some("Mbps".into())).text_color(rgb(MUTED)))
                    }),
            )
            .child(row(
                tr("Current connection limit"),
                sample.map(|s| format!("{} Mbps", s.limit_kbps / 1000)),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(18.))
                    .my_2()
                    .child(fps(tr("Received"), sample.map(|s| s.received_fps)))
                    .child(fps(tr("Decoded"), sample.map(|s| s.decoded_fps))),
            )
            .child(row(
                tr("Frames lost this session"),
                sample.map(|s| player::frame_count(s.lost_frames, i18n::current().group)),
            ))
            .child(
                div()
                    .mt_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(label(tr("Next connection limit")))
                    .child(self.bitrate_control(true, cx)),
            )
    }

    pub(super) fn quick_panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let measured_fps = player::motion_metric(
            self.setting_value("finalFpsOnly") != 0.,
            &self.next_boost_fg.status,
        );
        let stats = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .gap_1()
            .child(
                Self::player_pill(
                    player::source_label(self.local_preview, self.status),
                    Some(if !self.local_preview && self.status == 2 {
                        0xf5f5f7
                    } else {
                        MUTED
                    }),
                )
                .px_2(),
            )
            .when_some(measured_fps.as_ref(), |d, fps| {
                d.child(Self::player_pill(fps.clone(), None).px_2())
            });
        let image = [
            "nr",
            "antiAlias.enabled",
            "antiAlias.method",
            "sr",
            "srTarget",
            "videoHdr.enabled",
        ]
        .into_iter()
        .fold(div().w_full().min_w_0().flex().flex_col(), |body, path| {
            body.child(self.effect_fields("Quick settings", |f| f.path == path, cx))
        });
        let frame_gen = self.effect_fields(
            "Quick settings",
            |f| {
                matches!(
                    f.path,
                    "frameGenerationBackend"
                        | "multiplier"
                        | "finalFpsOnly"
                        | "nvidiaReflex"
                        | "amdAntiLag"
                        | "nextBoostHud"
                        | "nextBoostLowDelay"
                )
            },
            cx,
        );
        let card = |label, body| {
            div()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .border_t_1()
                .border_color(rgb(BORDER))
                .py_1()
                .child(
                    div()
                        .py_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .child(label),
                )
                .child(body)
        };

        div()
            .id("quick-settings")
            .absolute()
            .right_0()
            .top_0()
            .h_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .tab_group()
            .w(px(QUICK_WIDTH as f32))
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(CONTROL_BORDER))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .h(px(63.))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(DISPLAY_FONT)
                            .text_size(px(20.))
                            .line_height(relative(1.12))
                            .font_weight(FontWeight::BOLD)
                            .child(TrackedText::new(tr("Quick settings"), -0.025)),
                    )
                    .child(
                        Self::button_base(9115, Action::PinQuick, cx)
                            .child(icon("Pin.svg", if self.pinned { ACCENT_INK } else { TEXT }))
                            .size(px(38.))
                            .min_h(px(38.))
                            .px_0()
                            .text_size(px(12.))
                            .when(self.pinned, |d| d.bg(rgb(TEXT)).text_color(rgb(BACKGROUND))),
                    )
                    .child(
                        Self::button_base(9102, Action::CloseQuick, cx)
                            .track_focus(&self.quick_close_focus)
                            .child(icon("X.svg", TEXT))
                            .size(px(38.))
                            .min_h(px(38.))
                            .px_0()
                            .text_size(px(17.)),
                    ),
            )
            .child(
                div()
                    .id("quick-scroll")
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .overflow_y_scroll()
                    .child(self.connection_wave.read(cx).band(false))
                    .track_scroll(&self.quick_scroll)
                    .on_scroll_wheel(cx.listener(|p, _, w, cx| {
                        if p.menu_in(w) {
                            p.close_menu(w, true);
                            cx.notify();
                        }
                    }))
                    .when(!self.local_preview, |d| d.child(stats))
                    .when(!self.local_preview, |d| {
                        d.child(self.transmission_panel(cx))
                    })
                    .child(card(tr("Frame Generation"), frame_gen))
                    .when(measured_fps.is_none(), |d| {
                        d.child(self.effect_health(true))
                    })
                    .when(self.pip_tick.is_none(), |d| {
                        d.child(
                            div().text_size(px(12.)).text_color(rgb(MUTED)).child(tr(
                                "Picture-in-picture requires a compatible video bridge.",
                            )),
                        )
                    })
                    .child(
                        Self::button_base(
                            9103,
                            if self.pip_tick.is_some() {
                                Action::TogglePip
                            } else {
                                Action::Page(Page::Session)
                            },
                            cx,
                        )
                        .gap_2()
                        .child(icon("PictureInPicture2.svg", TEXT))
                        .child(if self.pip_tick.is_some() {
                            tr("Back with PiP · F9")
                        } else {
                            tr("Back to overview")
                        })
                        .min_w_0()
                        .min_h(px(30.))
                        .justify_start()
                        .px_2(),
                    )
                    .when(!self.feedback_text.is_empty(), |d| {
                        d.child(div().text_sm().child(self.feedback_text.clone()))
                    })
                    .when(!self.notice.is_empty() && !self.pip_notice, |d| {
                        d.child(
                            div()
                                .text_sm()
                                .text_color(rgb(MUTED))
                                .child(self.notice.clone()),
                        )
                    })
                    .child(card(tr("Image"), image))
                    .child(self.advanced(
                        44_000,
                        "player-cadence",
                        tr("Frame timing diagnostics"),
                        || {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(Self::button(
                                    9110,
                                    if self.capturing {
                                        tr("Measuring frame timing…")
                                    } else {
                                        tr("Measure frame timing · 15 s")
                                    },
                                    Action::CaptureCadence,
                                    cx,
                                ))
                                .when(!self.capture_message.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(MUTED))
                                            .child(self.capture_message.clone()),
                                    )
                                })
                                .when(self.report.is_some(), |d| {
                                    d.child(Self::button(
                                        9111,
                                        tr("Open report"),
                                        Action::OpenReport,
                                        cx,
                                    ))
                                })
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .pt_3()
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .when(self.can_pause(), |d| d.child(self.pause_button(cx)))
                            .child(
                                Self::button_base(9101, Action::Fullscreen, cx)
                                    .gap_2()
                                    .child(icon("Maximize.svg", TEXT))
                                    .child(if self.fullscreen {
                                        tr("Exit full screen · F11")
                                    } else {
                                        tr("Full screen · F11")
                                    }),
                            )
                            .child(
                                Self::button(
                                    9104,
                                    if self.local_preview {
                                        tr("Close video")
                                    } else {
                                        tr("Disconnect session")
                                    },
                                    Action::Stop,
                                    cx,
                                )
                                .bg(rgb(0x25272e))
                                .border_color(rgb(0x565966))
                                .text_color(rgb(0xe4e5ea)),
                            ),
                    ),
            )
    }

    pub(super) fn pip_card(&self, rect: PipRect, cx: &Context<Self>) -> Div {
        let border = PipRect::BORDER;
        div()
            .absolute()
            .left(px((rect.x - border) as f32))
            .top(px((rect.y - border) as f32))
            .w(px((rect.width + 2 * border) as f32))
            .border_1()
            .border_color(rgb(CONTROL_BORDER))
            .bg(rgb(PANEL))
            .shadow_lg()
            .child(div().w_full().h(px(rect.height as f32)).bg(rgb(0x000000)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h(px(PipRect::FOOTER as f32))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(player::source_label(self.local_preview, self.status)),
                    )
                    .child(
                        Self::button(9117, tr("Expand"), Action::Page(Page::Stream), cx)
                            .min_h(px(30.))
                            .px_2()
                            .text_xs(),
                    )
                    .child(
                        Self::button(9118, tr("End"), Action::Stop, cx)
                            .min_h(px(30.))
                            .px_2()
                            .text_xs(),
                    ),
            )
    }

    fn effect_fields(
        &self,
        group: &'static str,
        visible: impl Fn(&quality::Field) -> bool,
        cx: &Context<Self>,
    ) -> Div {
        let mut body = div().flex().flex_col().w_full().min_w_0();
        let backend = self.setting_value("frameGenerationBackend") as u32;
        let aa_method = self.setting_value("antiAlias.method") as u32;
        let quick = group == "Quick settings";
        for (i, field) in self.fields.iter().enumerate().filter(|(_, f)| {
            if quick {
                match f.path {
                    "nr"
                    | "sr"
                    | "multiplier"
                    | "antiAlias.enabled"
                    | "videoHdr.enabled"
                    | "frameGenerationBackend"
                    | "finalFpsOnly"
                    | "nvidiaReflex"
                    | "amdAntiLag"
                    | "nextBoostHud"
                    | "nextBoostLowDelay" => true,
                    "srTarget" => self.setting_value("sr") != 0.,
                    "antiAlias.method" => self.setting_value("antiAlias.enabled") != 0.,
                    _ => false,
                }
            } else {
                match group {
                    "Noise reduction" => {
                        f.group == "Noise & AA" && !f.path.starts_with("antiAlias.")
                    }
                    "Anti-aliasing" => f.group == "Noise & AA" && f.path.starts_with("antiAlias."),
                    _ => f.group == group,
                }
            }
        }) {
            if !visible(field) || !self.hardware.visible(field) {
                continue;
            }
            let value = self.values[i];
            let applicable = match field.path {
                _ if field.group == "Frame Generation" => fg_field_visible(field.path, backend),
                "antiAlias.quality" => aa_method <= 1,
                "antiAlias.temporal" => aa_method == 1,
                "antiAlias.historyWeight" | "antiAlias.historyRejection" => {
                    aa_method == 1 && self.setting_value("antiAlias.temporal") > 0.
                }
                "antiAlias.mlaaThreshold" | "antiAlias.mlaaStrength" => aa_method == 2,
                _ => true,
            };
            if !applicable {
                continue;
            }
            let external = backend >= next_boost_fg::FIRST_EXTERNAL;
            if field.path == "frameGenerationBackend"
                && self.hardware.first_fg(false).is_some()
                && self.hardware.first_fg(true).is_some()
            {
                let choices = [tr("Internal"), tr("External · Next Boost")];
                let selected = usize::from(external);
                let mode_row = if quick {
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_1()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .child(Self::row_copy(tr("Mode"), "").flex_none())
                } else {
                    Self::fg_row(
                        tr("Generation mode"),
                        if external {
                            tr("Next Boost captures the final video from PSFlow.")
                        } else {
                            tr("PSFlow generates frames while processing the video.")
                        },
                    )
                };
                body = body.child(
                    mode_row.relative().child(
                        self.select_menu(
                            Self::button_base(
                                31_000,
                                Action::OpenMenu(chrome::MenuSpec::Mode { field: i }),
                                cx,
                            )
                            .child(div().min_w_0().child(choices[selected]))
                            .w_full()
                            .max_w(px(380.))
                            .when(quick, |d| {
                                d.min_w_0().min_h(px(31.)).px_2().text_size(px(13.))
                            })
                            .justify_between(),
                            chrome::MenuSpec::Mode { field: i },
                            selected,
                            choices,
                            quick,
                            cx,
                        ),
                    ),
                );
            }
            let (label, options) = field_options(field, quick, backend, aa_method);
            let label = tr(label);
            let toggle =
                options.is_empty() && field.min == 0. && field.max == 1. && field.step == 1.;
            if matches!(field.path, "nextBoostHud" | "nextBoostLowDelay") {
                let on = value != 0.;
                let hud = field.path == "nextBoostHud";
                let status = if hud {
                    self.next_boost_fg
                        .hud_status(on, backend, self.setting_value("multiplier"))
                } else {
                    self.next_boost_fg.queue_status()
                };
                if !quick {
                    let (title, detail) = if hud {
                        (
                            tr("HUD protection"),
                            tr("Keeps the game interface visible. Changing this restarts capture."),
                        )
                    } else {
                        (tr("Low-latency queue"), self.field_hint(field.path))
                    };
                    body = body.child(Self::fg_row(title, detail).child(Self::switch(
                        i * 2 + 1,
                        on,
                        Action::Change(i, if on { -1. } else { 1. }),
                        Some(&self.chrome),
                        cx,
                    )));
                    if !status.is_empty() {
                        body =
                            body.child(div().py_1().text_sm().text_color(rgb(MUTED)).child(status));
                    }
                    continue;
                }
                let row = div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(Self::row_copy(
                        if hud {
                            tr("HUD protection")
                        } else {
                            tr("Queue")
                        },
                        "",
                    ))
                    .child(
                        Self::button(
                            i * 2 + 1,
                            match (hud, on) {
                                (true, true) => tr("Enabled"),
                                (true, false) => tr("Disabled"),
                                (false, true) => tr("Lower latency"),
                                (false, false) => tr("Default"),
                            },
                            Action::Change(i, if on { -1. } else { 1. }),
                            cx,
                        )
                        .min_w_0()
                        .max_w_full()
                        .min_h(px(31.))
                        .px_2()
                        .text_size(px(13.)),
                    );
                body = body.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .child(row)
                        .when(!status.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child(status),
                            )
                        })
                        .when(hud, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child(tr("Changing this restarts capture.")),
                            )
                        }),
                );
                continue;
            }
            let mut row = if quick {
                let stack = field.path == "frameGenerationBackend";
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .gap_1()
                    .py_1()
                    .min_h(px(37.))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .when(stack, |d| d.flex_col())
                    .when(!stack, |d| d.items_center().flex_wrap())
                    .child(
                        Self::row_copy(label, "")
                            .when(stack, |d| d.flex_none())
                            .when(field.path == "multiplier", |d| d.min_w(px(88.))),
                    )
            } else if group == "Frame Generation" {
                Self::fg_row(label, self.field_hint(field.path))
            } else {
                Self::setting_row(label, self.field_hint(field.path))
            };
            if toggle {
                row = row.child(Self::switch(
                    i * 2 + 1,
                    value != 0.,
                    Action::Change(i, if value == 0. { 1. } else { -1. }),
                    (!quick).then_some(&self.chrome),
                    cx,
                ));
            } else if !options.is_empty() {
                let min = if field.path == "frameGenerationBackend" && external {
                    next_boost_fg::FIRST_EXTERNAL as f32
                } else {
                    field.min
                };
                let mask = (self.hardware.choices(field.path) >> min as u32)
                    & ((1u32 << options.len()) - 1);
                let labels: Vec<String> = options
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| mask & (1 << j) != 0)
                    .map(|(_, &label)| {
                        if label == "FSR" {
                            self.hardware.fsr_name()
                        } else {
                            tr(label).to_owned()
                        }
                    })
                    .collect();
                if labels.is_empty() {
                    continue;
                }
                let offset = (value - min) as u32;
                let selected = (mask & ((1u32 << offset.min(31)) - 1)).count_ones() as usize;
                let spec = chrome::MenuSpec::Setting {
                    field: i,
                    first: min,
                    mask,
                };
                let trigger = Self::button_base(i * 2 + 1, Action::OpenMenu(spec), cx)
                    .child(
                        div()
                            .min_w_0()
                            .child(labels.get(selected).cloned().unwrap_or_default()),
                    )
                    .min_w(px(if quick {
                        0.
                    } else if field.path == "frameGenerationBackend" {
                        214.
                    } else {
                        126.
                    }))
                    .when(quick, |d| {
                        d.max_w_full()
                            .min_h(px(31.))
                            .px_2()
                            .text_size(px(13.))
                            .when(field.path == "frameGenerationBackend", |d| d.w_full())
                    })
                    .justify_between()
                    .when(!quick && group == "Frame Generation", |d| {
                        d.min_w_0().w_full()
                    })
                    .when(!quick, |trigger| {
                        trigger.focus(|d| d.shadow(chrome::focus_ring()))
                    });
                row = row.child(self.select_menu(trigger, spec, selected, labels, quick, cx));
                body = body.child(row.relative());
                continue;
            } else if field.step < 1. && !quick {
                row = row.child(Self::range(i, field, value, cx));
            } else {
                let display = value.to_string();
                row = row.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .h(px(36.))
                        .border_1()
                        .border_color(rgb(CONTROL_BORDER))
                        .rounded_lg()
                        .bg(rgb(BUTTON))
                        .child(Self::step_button(
                            i * 2 + 1,
                            "−",
                            Action::Change(i, -1.),
                            cx,
                        ))
                        .child(
                            div()
                                .min_w(px(46.))
                                .h_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .border_l_1()
                                .border_r_1()
                                .border_color(rgb(CONTROL_BORDER))
                                .child(display),
                        )
                        .child(Self::step_button(i * 2 + 2, "+", Action::Change(i, 1.), cx)),
                );
            }
            body = body.child(row);
        }
        body
    }

    fn row_copy(title: &'static str, detail: &'static str) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(15.5))
                    .line_height(relative(1.28))
                    .font_weight(FontWeight(650.))
                    .child(title),
            )
            .when(!detail.is_empty(), |d| {
                d.child(
                    div()
                        .mt_1()
                        .text_size(px(14.))
                        .line_height(relative(1.35))
                        .text_color(rgb(MUTED))
                        .child(detail),
                )
            })
    }

    fn setting_row(title: &'static str, detail: &'static str) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .min_h(px(if detail.is_empty() { 52. } else { 65. }))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(Self::row_copy(title, detail))
    }

    fn fg_row(title: &'static str, detail: &'static str) -> Div {
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .py_3()
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                Self::row_copy(title, detail)
                    .flex_basis(px(185.))
                    .max_w_full(),
            )
    }

    fn field_hint(&self, path: &str) -> &'static str {
        match path {
            "nvidiaReflex" => tr("Reduces the player render queue on supported NVIDIA GPUs."),
            "amdAntiLag" => tr("Paces source frames on supported Radeon GPUs and drivers."),
            "srTarget" => tr("Resolution shown on screen after upscaling."),
            "videoSrQuality" | "srMotion" if self.hardware.sr & 1 == 0 => "",
            "antiAlias.method" if self.hardware.choices(path) & 24 != 24 => "",
            "videoSrQuality" => {
                tr("DLSS sharpens the image. RTX and FSR offer lighter alternatives.")
            }
            "srMotion" => tr(
                "With DLSS SR at 4K, 6K or 8K, Automatic can speed up motion estimation. Optical flow uses the balanced profile.",
            ),
            "videoDenoise.luma" => {
                tr("Reduces grain in bright areas while preserving edges and textures.")
            }
            "videoDenoise.chroma" => tr("Removes color blotches caused by video compression."),
            "antiAlias.method" => tr(
                "DLAA and FSR Native AA smooth edges at the original resolution. Each requires its GPU runtime.",
            ),
            "antiAlias.quality" => tr("How precisely the filter detects jagged edges."),
            "antiAlias.temporal" => tr("Combines previous frames to stabilize moving edges."),
            "lowLatency" => {
                tr("Processing before upscaling reduces GPU load while preserving detail.")
            }
            "nrLayers[0].sizePolicy" => tr("Internal resolution used by the neural model."),
            "nrLayers[0].model.intensity" => {
                tr("Strength of neural reconstruction on the primary layer.")
            }
            "nrLayerCount" => tr("Runs one to four neural passes in sequence."),
            "nrReuse" => tr("Reuses neural results between frames to reduce GPU load."),
            "hudLock" => {
                tr("Protects the HUD, crosshair and subtitles in frames generated by NVIDIA VFG.")
            }
            "nextBoostHud" => tr(
                "Protects the game HUD in frames generated by Next Boost. Requires a compatible engine.",
            ),
            "nextBoostLowDelay" => tr(
                "Prioritizes lower output latency in Next Boost. Motion can become less smooth under load.",
            ),
            _ => "",
        }
    }

    fn switch(
        id: usize,
        enabled: bool,
        action: Action,
        chrome: Option<&chrome::Motion>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        Self::action_target(id, action, cx)
            .w(px(44.))
            .h(px(26.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .when(enabled && chrome.is_none(), |d| d.justify_end())
            .when(chrome.is_some(), |d| {
                d.focus(|d| d.shadow(chrome::focus_ring()))
            })
            .p(px(3.))
            .rounded_full()
            .border_1()
            .bg(rgb(if enabled { ACCENT } else { BUTTON }))
            .border_color(rgb(if enabled { ACCENT } else { CONTROL_BORDER }))
            .child(
                div()
                    .size(px(18.))
                    .rounded_full()
                    .when_some(chrome, |knob, motion| {
                        knob.relative().left(motion.toggle_offset(id, enabled))
                    })
                    .bg(rgb(if enabled { 0x0b0c0e } else { 0xb8bac2 })),
            )
    }

    fn step_button(
        id: usize,
        label: &'static str,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        Self::action_target(id, action, cx)
            .w(px(32.))
            .h_full()
            .rounded_md()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(rgb(MUTED))
            .hover(|d| d.bg(rgb(BUTTON_HOVER)))
            .child(label)
    }

    fn range(i: usize, field: &quality::Field, value: f32, cx: &Context<Self>) -> Div {
        let (min, max, step) = (field.min, field.max, field.step);
        let width = 150.;
        let position = ((value - min) / (max - min)).clamp(0., 1.) * (width - 12.);
        let portal = cx.entity().downgrade();
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(
                Self::step_button(50_000 + i * 2, "−", Action::Change(i, -1.), cx)
                    .h(px(32.))
                    .bg(rgb(BUTTON))
                    .border_1()
                    .border_color(rgb(CONTROL_BORDER)),
            )
            .child(
                div()
                    .id(("range", i))
                    .relative()
                    .w(px(width))
                    .h(px(28.))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .rounded_md()
                    .focus(|d| d.border_1().border_color(rgb(FOCUS)))
                    .on_key_down(cx.listener(move |p, event: &KeyDownEvent, w, cx| {
                        let action = match event.keystroke.key.as_str() {
                            "left" | "down" => Action::Change(i, -1.),
                            "right" | "up" => Action::Change(i, 1.),
                            "home" => Action::ChooseSetting(i, min),
                            "end" => Action::ChooseSetting(i, max),
                            _ => return,
                        };
                        cx.stop_propagation();
                        p.act(action, w, cx);
                    }))
                    .child(
                        div()
                            .absolute()
                            .top(px(11.))
                            .w_full()
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb(CONTROL_BORDER)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(11.))
                            .w(px(position + 6.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb(ACCENT)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(8.))
                            .left(px(position))
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(TEXT)),
                    )
                    .child(
                        canvas(
                            |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
                            move |bounds, hitbox, w, _| {
                                w.on_mouse_event(move |event: &MouseDownEvent, phase, w, cx| {
                                    if phase == DispatchPhase::Bubble
                                        && event.button == MouseButton::Left
                                        && hitbox.is_hovered(w)
                                    {
                                        let ratio = (f32::from(event.position.x - bounds.origin.x)
                                            - 6.)
                                            / (width - 12.);
                                        let value = range_value(min, max, step, ratio);
                                        let _ = portal.update(cx, |p, cx| {
                                            p.act(Action::ChooseSetting(i, value), w, cx)
                                        });
                                    }
                                })
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
            .child(
                Self::step_button(50_001 + i * 2, "+", Action::Change(i, 1.), cx)
                    .h(px(32.))
                    .bg(rgb(BUTTON))
                    .border_1()
                    .border_color(rgb(CONTROL_BORDER)),
            )
            .child(
                div()
                    .min_w(px(46.))
                    .h(px(28.))
                    .px_1()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(0x15171a))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.5))
                    .font_family(MONO_FONT)
                    .text_color(rgb(MUTED))
                    .child(
                        value
                            .to_string()
                            .replace('.', &i18n::current().decimal.to_string()),
                    ),
            )
    }

    fn quiet_button(
        id: usize,
        label: &'static str,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        Self::quiet_button_base(id, action, cx).child(label)
    }

    fn quiet_button_base(id: usize, action: Action, cx: &Context<Self>) -> Stateful<Div> {
        Self::action_target(id, action, cx)
            .flex()
            .items_center()
            .gap_2()
            .px(px(12.))
            .py(px(8.))
            .rounded_md()
            .text_size(px(15.))
            .line_height(relative(1.15))
            .font_weight(FontWeight(620.))
            .hover(|d| d.bg(rgb(BUTTON)))
    }

    fn tab(
        id: usize,
        label: impl Into<SharedString>,
        active: bool,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        Self::action_target(id, action, cx)
            .pb(px(10.))
            .pt(px(6.))
            .border_b_2()
            .focus(|d| d.shadow(chrome::focus_ring()))
            .border_color(if active {
                rgb(ACCENT).into()
            } else {
                rgba(0x00000000)
            })
            .text_size(px(14.5))
            .text_color(rgb(if active { TEXT } else { MUTED }))
            .font_weight(if active {
                FontWeight(660.)
            } else {
                FontWeight(560.)
            })
            .child(label.into())
    }

    fn section_heading(title: &'static str) -> Div {
        div()
            .font_family(DISPLAY_FONT)
            .text_size(px(20.))
            .line_height(relative(1.12))
            .font_weight(FontWeight::BOLD)
            .child(TrackedText::new(title, -0.025))
    }

    fn flow_lead(
        title: &'static str,
        description: &'static str,
        master: Option<Stateful<Div>>,
    ) -> Div {
        div()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(Self::section_heading(title))
                    .when_some(master, |d, control| d.child(control)),
            )
            .child(
                div()
                    .mt_2()
                    .text_size(px(14.5))
                    .line_height(relative(1.5))
                    .text_color(rgb(MUTED))
                    .child(description),
            )
    }

    fn flow_layout(lead: Div, controls: Div, split: bool, divider: bool) -> Div {
        panel_surface()
            .w_full()
            .flex()
            .flex_shrink_0()
            .items_start()
            .when(!split, |d| d.flex_col())
            .gap(px(if split { 24. } else { 16. }))
            .p_4()
            .when(divider, |d| d.mt_3())
            .child(if split {
                lead.w(relative(0.31)).flex_shrink_0()
            } else {
                lead.w_full()
            })
            .child(if split {
                controls.min_w_0().flex_1()
            } else {
                controls.min_w_0().w_full()
            })
    }

    fn master(&self, key: &str, cx: &Context<Self>) -> Stateful<Div> {
        let i = self
            .fields
            .iter()
            .position(|field| field.path == key)
            .unwrap();
        let enabled = if key == "multiplier" {
            self.values[i] > 1.
        } else {
            self.values[i] != 0.
        };
        Self::switch(
            41_000 + i,
            enabled,
            if key == "multiplier" {
                Action::ToggleFg
            } else {
                Action::Change(i, if enabled { -1. } else { 1. })
            },
            Some(&self.chrome),
            cx,
        )
    }

    fn dim_controls(body: Div, enabled: bool) -> Div {
        if enabled {
            body
        } else {
            body.opacity(0.52).hover(|d| d.opacity(0.88))
        }
    }

    fn advanced(
        &self,
        id: usize,
        key: &'static str,
        label: &'static str,
        body: impl FnOnce() -> Div,
        cx: &Context<Self>,
    ) -> Div {
        let expanded = self.expanded_effects.contains(key);
        div()
            .pt(px(4.))
            .child(
                Self::quiet_button(id, label, Action::ToggleEffectGroup(key), cx)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(if expanded { "⌃" } else { "⌄" }),
            )
            .when(expanded, |d| d.child(body()))
    }

    pub(super) fn filters_page(&self, split: bool, cx: &Context<Self>) -> Div {
        const UPSCALE: &[&str] = &["srTarget", "videoSrQuality", "srMotion"];
        let mut body = div().flex().flex_col()
            .when(self.hardware.sr != 0, |d| d.child(Self::flow_layout(
                Self::flow_lead(tr("Super resolution"),
                    tr("Upscale the PS5 stream to 1440p or 4K using AI or fast filters. This improves sharpness without using more network bandwidth."),
                    Some(self.master("sr", cx))),
                Self::dim_controls(
                    self.effect_fields("Super resolution", |f| UPSCALE.contains(&f.path), cx)
                        .child(self.advanced(42_000, "upscale", tr("Advanced upscaling settings"),
                            || self.effect_fields("Super resolution", |f| f.path != "sr" && !UPSCALE.contains(&f.path), cx), cx)),
                    self.setting_value("sr") != 0.),
                split, false)))
            .child(Self::flow_layout(
                Self::flow_lead(tr("Noise reduction"),
                    tr("Reduce grain and compression artifacts while preserving fine detail."),
                    Some(self.master("videoDenoiseEnabled", cx))),
                Self::dim_controls(self.effect_fields("Noise reduction", |f| f.path != "videoDenoiseEnabled", cx),
                    self.setting_value("videoDenoiseEnabled") != 0.),
                split, true))
            .child(Self::flow_layout(
                Self::flow_lead(tr("Anti-aliasing"),
                    tr("Smooth jagged edges on thin lines, foliage and moving objects."),
                    Some(self.master("antiAlias.enabled", cx))),
                Self::dim_controls(self.effect_fields("Anti-aliasing", |f| f.path != "antiAlias.enabled", cx),
                    self.setting_value("antiAlias.enabled") != 0.),
                split, true));
        let tabs = [
            (
                tr("Video HDR"),
                "HDR",
                "videoHdr.enabled",
                tr("Adjust the dynamic range and brightness of the image."),
            ),
            (
                tr("Face retouching"),
                "Face retouching",
                "beauty.enabled",
                tr("Adjust face restoration and skin smoothing."),
            ),
            (
                tr("Protected areas"),
                "NR protection",
                "protection.enabled",
                tr("Protect selected areas from neural reconstruction."),
            ),
            (
                tr("Effect exclusion"),
                "Effect exclusion",
                "exclusion.enabled",
                tr("Exclude selected areas from image processing."),
            ),
        ];
        let mut strip = div()
            .flex()
            .flex_wrap()
            .gap_5()
            .border_b_1()
            .border_color(rgb(BORDER));
        for (i, &(label, _, key, _)) in tabs.iter().enumerate() {
            if key == "videoHdr.enabled" && !self.hardware.has_hdr()
                || key == "protection.enabled" && self.hardware.nr == 0
            {
                continue;
            }
            strip = strip.child(Self::tab(
                42_010 + i,
                label,
                self.filter_tab == i,
                Action::ShowFilterTab(i),
                cx,
            ));
        }
        let (title, group, key, help) = tabs[self.filter_tab];
        body = body.child(
            div()
                .border_t_1()
                .border_color(rgb(BORDER))
                .pt(px(28.))
                .child(Self::flow_lead(
                    tr("Other effects"),
                    tr("Adjust HDR, face smoothing and the areas protected from processing."),
                    None,
                ))
                .child(strip.mt_4())
                .child(
                    Self::flow_layout(
                        Self::flow_lead(title, help, Some(self.master(key, cx))),
                        Self::dim_controls(
                            self.effect_fields(group, |f| f.path != key, cx),
                            self.setting_value(key) != 0.,
                        ),
                        split,
                        false,
                    )
                    .mt_4(),
                ),
        );
        body
    }

    pub(super) fn dlss_page(&self, split: bool, cx: &Context<Self>) -> Div {
        let primary = self
            .effect_fields("DLSS NR", |f| f.path == "lowLatency", cx)
            .child(self.effect_fields("NR layer 1", |f| NR_PRIMARY.contains(&f.path), cx));
        let advanced = self
            .effect_fields(
                "DLSS NR",
                |f| !matches!(f.path, "nr" | "lowLatency" | "nrRuntime"),
                cx,
            )
            .child(self.advanced(
                42_040,
                "dlss",
                tr("Additional DLSS settings"),
                || self.effect_fields("DLSS NR", |f| f.path == "nrRuntime", cx),
                cx,
            ));
        let layers = ["NR layer 1", "NR layer 2", "NR layer 3", "NR layer 4"];
        let count = (self.setting_value("nrLayerCount") as usize).clamp(1, layers.len());
        let active = self.nr_layer.min(count - 1);
        let mut tabs = div()
            .flex()
            .flex_wrap()
            .gap_5()
            .border_b_1()
            .border_color(rgb(BORDER));
        for i in 0..count {
            tabs = tabs.child(Self::tab(
                42_050 + i,
                msg!("Layer {layer}", layer = i + 1),
                i == active,
                Action::ShowNrLayer(i),
                cx,
            ));
        }
        div().flex().flex_col()
            .child(self.effect_health(false))
            .child(Self::flow_layout(
                Self::flow_lead(tr("Neural reconstruction"),
                    tr("Recover fine detail in the stream. Process before upscaling to reduce GPU load."),
                    Some(self.master("nr", cx))),
                Self::dim_controls(primary, self.setting_value("nr") != 0.), split, false))
            .child(Self::flow_layout(
                Self::flow_lead(tr("Advanced processing"),
                    tr("Set the number of neural passes, motion source, temporal stabilization and frame reuse."), None),
                advanced, split, true))
            .child(div().border_t_1().border_color(rgb(BORDER)).pt(px(30.))
                .child(Self::flow_lead(tr("Layer details"), tr("Adjust the model, flicker reduction, residual effect and color correction for each active layer."), None))
                .child(tabs.mt_4())
                .child(self.effect_fields(layers[active], |f| !NR_PRIMARY.contains(&f.path), cx)))
    }

    pub(super) fn fg_page(&self, cx: &Context<Self>) -> Div {
        const PRIMARY: &[&str] = &["frameGenerationBackend", "multiplier"];
        let backend = self.setting_value("frameGenerationBackend") as u32;
        let enabled = self.setting_value("multiplier") > 1.;
        let master = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .pb_3()
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .font_family(DISPLAY_FONT)
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(tr("Generate intermediate frames")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child(if enabled { tr("On") } else { tr("Off") })
                    .child(self.master("multiplier", cx)),
            );
        let external = backend >= next_boost_fg::FIRST_EXTERNAL;
        let panel = panel_surface()
            .p_4()
            .when(self.hardware.fg != 0, |d| d.child(master))
            .child(self.effect_fields("Frame Generation", |f| PRIMARY.contains(&f.path), cx))
            .when(backend == 4, |d| {
                d.child(div().py_2().text_sm().text_color(rgb(MUTED)).child(tr(
                    "6× to 8× is experimental. The frame rate depends on your hardware.",
                )))
            })
            .child(self.advanced(
                42_060,
                "fg",
                if external {
                    tr("Capture options")
                } else {
                    tr("Generator settings")
                },
                || self.effect_fields("Frame Generation", |f| !PRIMARY.contains(&f.path), cx),
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .child(self.effect_health(true))
            .child(panel)
    }

    pub(super) fn search_results(&self, page: Page, cx: &Context<Self>) -> Div {
        let query = self.quality_query.trim().to_lowercase();
        let scope = match page {
            Page::Dlss => ResetScope::Dlss,
            Page::FrameGen => ResetScope::FrameGen,
            _ => ResetScope::Filters,
        };
        let backend = self.setting_value("frameGenerationBackend") as u32;
        let aa_method = self.setting_value("antiAlias.method") as u32;
        let matches = |f: &quality::Field| {
            if !self.hardware.visible(f) {
                return false;
            }
            if page == Page::FrameGen && !fg_field_visible(f.path, backend) {
                return false;
            }
            let (label, _) = field_options(f, false, backend, aa_method);
            tr(label).to_lowercase().contains(&query)
                || tr(f.label).to_lowercase().contains(&query)
                || (f.path == "frameGenerationBackend"
                    && tr("generation mode generator").contains(&query))
                || (f.path == "nextBoostLowDelay" && tr("low-latency queue").contains(&query))
                || f.path.to_lowercase().contains(&query)
                || tr(f.group).to_lowercase().contains(&query)
                || self.field_hint(f.path).to_lowercase().contains(&query)
        };
        let mut result = div().flex().flex_col().gap_3();
        let mut found = std::collections::BTreeSet::new();
        for f in &self.fields {
            if scope.contains(f) && matches(f) && found.insert(f.group) {
                result = result.child(
                    div()
                        .child(Self::heading(tr(f.group)))
                        .child(self.effect_fields(f.group, matches, cx)),
                );
            }
        }
        if found.is_empty() {
            result = result.child(
                div()
                    .text_color(rgb(MUTED))
                    .child(tr("No matching settings.")),
            );
        }
        result
    }

    pub(super) fn heading(title: &'static str) -> Div {
        div()
            .text_xl()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title)
    }

    pub(super) fn card(title: &'static str, body: Div) -> Div {
        div()
            .min_w_0()
            .flex_shrink_0()
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_xl()
            .shadow_md()
            .bg(rgb(PANEL))
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(body.p_3())
    }

    fn nav_item(
        &self,
        id: usize,
        label: &'static str,
        destination: Page,
        current: Page,
        glyph: &'static str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let active = destination == current;
        let nested = matches!(destination, Page::Quality | Page::Dlss | Page::FrameGen);
        Self::action_target(id, Action::Page(destination), cx)
            .border_1()
            .border_color(rgba(0x00000000))
            .focus(|d| {
                if self.chrome.pointer_input() {
                    d
                } else {
                    d.border_color(rgb(FOCUS))
                }
            })
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .min_h(px(if nested { 36. } else { 40. }))
            .rounded_lg()
            .text_size(px(if nested { 14.5 } else { 15. }))
            .font_weight(if active {
                FontWeight(650.)
            } else if nested {
                FontWeight(520.)
            } else {
                FontWeight(560.)
            })
            .text_color(rgb(if active { TEXT } else { 0xd0d1d7 }))
            .hover(|d| d.bg(rgb(0x1b1d22)))
            .child(
                div()
                    .size(px(27.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, if active { ACCENT } else { MUTED })),
            )
            .child(div().flex_1().child(label))
    }

    pub(super) fn connection_status(&self) -> (&'static str, u32) {
        match self.status {
            1 if self.session_chrome == chrome::Session::Reopening => (tr("Reconnecting…"), FOCUS),
            1 => (tr("Connecting…"), FOCUS),
            2 => (tr("Playing"), 0xb4e199),
            3 => (tr("Playback paused"), 0xffca71),
            5 => (tr("Disconnecting…"), MUTED),
            6 => (tr("Session failed"), 0xff8799),
            _ if self.profile.is_file() => (tr("Paired"), 0xb4e199),
            _ => (tr("Unpaired"), SUBTLE),
        }
    }

    pub(super) fn navigation(&self, page: Page, compact: bool, cx: &Context<Self>) -> Div {
        let current = match page {
            Page::About => Page::Network,
            Page::Stream | Page::Login | Page::Pair => Page::Session,
            other => other,
        };
        let effect_count = [
            "sr",
            "videoDenoiseEnabled",
            "antiAlias.enabled",
            "videoHdr.enabled",
            "beauty.enabled",
            "protection.enabled",
            "exclusion.enabled",
        ]
        .iter()
        .filter(|key| self.setting_value(key) != 0.)
        .count();
        let mut nested = div().ml_3().my(px(5.)).flex().flex_col().gap_1();
        for (i, (label, dest, glyph, badge)) in [
            (
                tr("Filters & Upscaling"),
                Page::Quality,
                "SlidersHorizontal.svg",
                (effect_count > 0).then(|| effect_count.to_string()),
            ),
            (
                "DLSS 5",
                Page::Dlss,
                "Sparkles.svg",
                (self.setting_value("nr") != 0.).then(|| tr("Active").to_owned()),
            ),
            (
                tr("Frame Generation"),
                Page::FrameGen,
                "Layers3.svg",
                (self.setting_value("multiplier") > 1.)
                    .then(|| format!("{}×", self.setting_value("multiplier"))),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if dest == Page::Dlss && self.hardware.nr == 0 {
                continue;
            }
            nested = nested.child(
                self.nav_item(40_010 + i, label, dest, current, glyph, cx)
                    .when_some(badge, |d, badge| {
                        d.child(
                            div()
                                .px(px(7.))
                                .rounded_full()
                                .bg(rgb(0x25272e))
                                .text_color(rgb(0xf5f5f7))
                                .text_size(px(11.))
                                .child(badge),
                        )
                    }),
            );
        }
        let nav = div()
            .flex()
            .flex_col()
            .gap_1()
            .mx_3()
            .mt(px(20.))
            .child(self.nav_item(
                40_000,
                tr("Overview"),
                Page::Session,
                current,
                "House.svg",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .min_h(px(40.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(MUTED))
                    .child(tr("Image quality")),
            )
            .child(nested)
            .child(self.nav_item(
                40_002,
                tr("Settings"),
                Page::Network,
                current,
                "Settings2.svg",
                cx,
            ));
        let mut rail = div()
            .w(px(if compact {
                COMPACT_SIDEBAR
            } else {
                DESKTOP_SIDEBAR
            }))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(0x131417))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                Self::action_target(40_003, Action::Page(Page::Session), cx)
                    .mx(px(if compact { 12. } else { 16. }))
                    .px_3()
                    .mt_6()
                    .pt_1()
                    .pb(px(28.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(brand_mark(48.))
                    .child(
                        div()
                            .child(
                                div()
                                    .font_family(DISPLAY_FONT)
                                    .text_size(px(22.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight(780.))
                                    .child(TrackedText::new("PSFlow", -0.04)),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(px(13.))
                                    .line_height(relative(1.2))
                                    .text_color(rgb(MUTED))
                                    .child("Remote Play · PS5"),
                            ),
                    ),
            )
            .child(nav);
        if page == Page::Stream && matches!(self.status, 1..=3) {
            if self.setting_value("frameGenerationBackend") as u32 >= next_boost_fg::FIRST_EXTERNAL
            {
                rail = rail
                    .child(div().p_2().child(Self::button(
                        801,
                        if self.setting_value("multiplier") > 1. {
                            tr("Turn off Next Boost")
                        } else {
                            tr("Turn on Next Boost")
                        },
                        Action::ToggleFg,
                        cx,
                    )))
                    .child(div().px_2().child(self.effect_health(true)));
            }
            rail = rail.child(div().p_2().child(Self::button(
                800,
                tr("Disconnect"),
                Action::Stop,
                cx,
            )));
        }
        let (status, color) = self.connection_status();
        rail.child(div().flex_1()).child(
            div()
                .mx_3()
                .pt(px(14.))
                .pb(px(14.))
                .border_t_1()
                .border_color(rgb(BORDER))
                .child(Self::inline_status(status, color).px_2())
                .child(
                    div()
                        .mt(px(10.))
                        .px(px(6.))
                        .flex()
                        .justify_between()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .child("PSFlow Desktop")
                        .child(
                            div()
                                .font_family(MONO_FONT)
                                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                        ),
                ),
        )
    }

    fn inline_status(label: &'static str, color: u32) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(24.))
            .text_size(px(14.))
            .font_weight(if color == SUBTLE {
                FontWeight(520.)
            } else {
                FontWeight::SEMIBOLD
            })
            .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
            .child(label)
    }

    pub(super) fn console_card(&self, width: f32, cx: &Context<Self>) -> Div {
        let paired = self.profile.is_file();
        let live = matches!(self.status, 1..=3);
        let (status, color) = self.connection_status();
        let (primary, glyph, action, secondary) = if live {
            (
                tr("Return to game"),
                "Play.svg",
                Action::Page(Page::Stream),
                Some((tr("Disconnect"), Action::Stop)),
            )
        } else if paired {
            (
                tr("Connect"),
                "Play.svg",
                Action::Connect,
                Some((tr("Wake console"), Action::Wake)),
            )
        } else {
            (
                tr("Pair console"),
                "Gamepad2.svg",
                Action::Page(Page::Pair),
                None,
            )
        };
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                Self::button_base(0, action, cx)
                    .h(px(40.))
                    .gap_2()
                    .text_color(rgb(ACCENT_INK))
                    .bg(rgb(ACCENT))
                    .child(icon(glyph, ACCENT_INK))
                    .child(primary),
            )
            .when_some(secondary, |d, (label, action)| {
                d.child(
                    Self::button_base(1, action, cx)
                        .h(px(40.))
                        .gap_2()
                        .child(icon("Power.svg", TEXT))
                        .child(label),
                )
            })
            .when(!live && !paired, |d| {
                d.child(Self::quiet_button(
                    8011,
                    tr("+ Add IP address"),
                    Action::PairStep(PairStep::Address),
                    cx,
                ))
            });
        let video = self.stream_video;
        let codec = stream_video::Control::Codec;
        let range = stream_video::Control::Range;
        let summary = format!(
            "{}p · {} · {} · {} Mbps",
            video.height,
            codec.choices()[video.selected(codec)],
            range.choices()[video.selected(range)],
            self.bitrate
        );
        panel_surface()
            .flex()
            .flex_col()
            .child(
                div().p_4().child(Self::inline_status(status, color)).child(
                    div()
                        .font_family(DISPLAY_FONT)
                        .text_size(px((width * 0.03).clamp(30., 42.)))
                        .font_weight(FontWeight(740.))
                        .child(TrackedText::new("PlayStation 5", -0.035)),
                ),
            )
            .child(self.stream_controls(cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .p_4()
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_size(px(12.))
                            .text_color(rgb(SUBTLE))
                            .child(summary),
                    )
                    .child(actions),
            )
    }

    pub(super) fn overview_footer(&self, cx: &Context<Self>) -> Div {
        let live = matches!(self.status, 1..=3);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .justify_between()
            .pt_4()
            .border_t_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        Self::quiet_button_base(8012, Action::ScanNetwork, cx)
                            .child(icon("Search.svg", MUTED))
                            .child(tr("Search network")),
                    )
                    .when(!live, |d| {
                        d.child(
                            Self::quiet_button_base(8013, Action::LocalVideo, cx)
                                .child(icon("Film.svg", MUTED))
                                .child(tr("Test local video")),
                        )
                    }),
            )
            .when(!live, |d| {
                d.child(Self::quiet_button(
                    8014,
                    if self.profile.is_file() {
                        tr("Pair another console")
                    } else {
                        tr("Add console")
                    },
                    Action::Page(Page::Pair),
                    cx,
                ))
            })
    }

    fn bitrate_control(&self, quick: bool, cx: &Context<Self>) -> AnyElement {
        let trigger = Self::button_base(6, Action::OpenMenu(chrome::MenuSpec::Bitrate), cx)
            .font_family(MONO_FONT)
            .text_size(px(13.))
            .child(format!("{} Mbps", self.bitrate))
            .on_key_down(cx.listener(|p, event: &KeyDownEvent, w, cx| {
                if matches!(event.keystroke.key.as_str(), "up" | "down") {
                    p.chrome.input(false);
                    p.act(Action::OpenMenu(chrome::MenuSpec::Bitrate), w, cx);
                    cx.stop_propagation();
                }
            }))
            .when(!quick, |d| d.w_full().track_focus(&self.bitrate_focus))
            .focus(|d| d.shadow(chrome::focus_ring()))
            .min_w(px(120.))
            .min_h(px(40.))
            .px_3()
            .justify_between();
        let selected = BITRATES
            .iter()
            .position(|value| *value == self.bitrate)
            .unwrap_or(0);
        self.select_menu(
            trigger,
            chrome::MenuSpec::Bitrate,
            selected,
            BITRATES.into_iter().map(|value| format!("{value} Mbps")),
            quick,
            cx,
        )
    }

    fn stream_controls(&self, cx: &Context<Self>) -> Div {
        use stream_video::Control;
        let field = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .flex_1()
                .min_w(px(146.))
                .child(
                    div()
                        .font_family(BODY_FONT)
                        .text_size(px(15.5))
                        .line_height(relative(1.28))
                        .font_weight(FontWeight(650.))
                        .text_color(rgb(TEXT))
                        .child(label),
                )
        };
        let group = |control: Control, label, base| {
            let disabled = control == Control::Range && self.stream_video.codec == 0;
            let mut segments = div()
                .flex()
                .w_full()
                .p(px(3.))
                .gap(px(2.))
                .rounded_md()
                .bg(rgb(PANEL))
                .border_1()
                .border_color(rgb(CONTROL_BORDER));
            for (option, value) in control.choices().into_iter().enumerate() {
                let selected = self.stream_video.selected(control) == option;
                let face = div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .items_center()
                    .h(px(32.))
                    .rounded_md()
                    .font_family(MONO_FONT)
                    .text_size(px(13.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgb(if selected { ACCENT } else { MUTED }))
                    .when(selected, |d| {
                        d.bg(rgb(BUTTON)).border_1().border_color(rgb(ACCENT))
                    })
                    .child(value);
                segments = if disabled {
                    segments.child(div().flex_1().opacity(0.55).child(face))
                } else {
                    segments.child(
                        Self::action_target(
                            base + option,
                            Action::StreamVideo(control, option),
                            cx,
                        )
                        .flex_1()
                        .rounded_md()
                        .hover(|d| d.bg(rgb(BUTTON_HOVER)))
                        .child(face),
                    )
                };
            }
            field(label).child(segments).when(disabled, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(rgb(ACCENT))
                        .child(tr("HDR requires H.265.")),
                )
            })
        };
        let row = || div().flex().flex_wrap().gap_4().w_full();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .border_t_1()
            .border_color(rgb(BORDER))
            .p_4()
            .child(Self::section_heading(tr("Stream settings")))
            .child(
                row()
                    .child(group(Control::Resolution, tr("Stream resolution"), 48100))
                    .child(group(Control::Codec, tr("Video codec"), 48102)),
            )
            .child(
                row()
                    .child(group(Control::Range, tr("Dynamic range"), 48104))
                    .child(field(tr("Bitrate")).child(self.bitrate_control(false, cx))),
            )
    }

    pub(super) fn streaming_card(&self, cx: &Context<Self>) -> Div {
        let controls = [
            (
                "DLSS 5",
                tr("Improve sharpness and neural image reconstruction."),
                "nr",
                Page::Dlss,
            ),
            (
                tr("Frame Generation"),
                tr("Generate intermediate frames for smoother motion."),
                "multiplier",
                Page::FrameGen,
            ),
        ]
        .into_iter()
        .enumerate()
        .fold(
            div().flex().flex_col(),
            |body, (i, (label, detail, key, dest))| {
                if dest == Page::Dlss && self.hardware.nr == 0
                    || key == "multiplier" && self.hardware.fg == 0
                {
                    return body;
                }
                body.child(
                    Self::setting_row(label, detail).child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                Self::quiet_button_base(43_100 + i, Action::Page(dest), cx)
                                    .p_2()
                                    .child(icon("ChevronRight.svg", MUTED)),
                            )
                            .child(self.master(key, cx)),
                    ),
                )
            },
        );

        panel_surface()
            .mt_3()
            .p_4()
            .child(Self::section_heading(tr("Image quality")))
            .child(controls.w_full().mt_1())
    }

    fn discovery_list(&self, cx: &Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap_2().flex_1();
        match &self.discovery {
            discovery::State::Searching => {
                list = list.child(tr("Searching the local network for PS5 consoles…"))
            }
            discovery::State::Found(consoles) => {
                for (index, console) in consoles.iter().enumerate() {
                    let state = if console.standby {
                        tr("In rest mode")
                    } else {
                        tr("On")
                    };
                    list = list.child(Self::button(
                        20 + index,
                        format!("{}  ·  {state}", console.address),
                        Action::SelectConsole(index),
                        cx,
                    ));
                }
            }
            discovery::State::Empty => {
                list = list.child(tr("No PlayStation 5 found on this network."))
            }
            discovery::State::Failed(code) => {
                list = list.child(msg!("Network search failed ({code}).", code = code))
            }
        }
        list.p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(0x131417))
            .text_size(px(14.))
            .text_color(rgb(MUTED))
    }

    pub(super) fn discovery_controls(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.discovery_list(cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .when(
                        self.page != Page::Pair || self.pair_step != PairStep::Address,
                        |d| {
                            d.child(Self::button(
                                3,
                                tr("Add by IP"),
                                Action::PairStep(PairStep::Address),
                                cx,
                            ))
                        },
                    )
                    .when(
                        !matches!(self.discovery, discovery::State::Searching),
                        |d| d.child(Self::button(5, tr("Search again"), Action::Scan, cx)),
                    ),
            )
    }

    pub(super) fn network_page(&self, split: bool, cx: &Context<Self>) -> Div {
        let language_menu = chrome::MenuSpec::Language;
        let language = Self::setting_row(tr("Language"), "").child(
            self.select_menu(
                Self::button_base(36_014, Action::OpenMenu(language_menu), cx)
                    .child(i18n::current().name.as_str())
                    .min_w(px(154.))
                    .justify_between(),
                language_menu,
                i18n::selected(),
                i18n::LANGUAGES
                    .iter()
                    .map(|language| language.name.as_str()),
                false,
                cx,
            ),
        );
        let paired = self.profile.is_file();
        let summary = if paired && self.can_unlink() {
            tr("PSFlow saved this profile on this PC.")
        } else if paired {
            tr("End the session or finish pairing to unlink.")
        } else {
            tr("No PS5 profile is saved on this PC.")
        };
        let console = Self::setting_row(tr("Local PS5 profile"), summary).when(
            paired && self.can_unlink(),
            |row| {
                row.child(
                    Self::button(36_011, tr("Unlink PS5"), Action::AskUnlink, cx)
                        .text_color(rgb(0xe4e5ea)),
                )
            },
        );
        let reset = Self::setting_row(
            tr("Reset all video settings"),
            tr("Restore video effects and the bandwidth limit. Your presets and pairing are kept."),
        )
        .child(Self::button(
            36_012,
            tr("Reset all"),
            Action::AskReset(ResetScope::All),
            cx,
        ));
        let about = Self::setting_row(
            tr("Application"),
            tr("Version and information about PSFlow Desktop."),
        )
        .child(Self::quiet_button(
            36_000,
            tr("About ›"),
            Action::Page(Page::About),
            cx,
        ));
        let updates = Self::setting_row(tr("Software updates"), self.update_setting_detail()).when(
            self.launcher_can_update(cx),
            |row| {
                row.child(Self::button(
                    36_030,
                    self.update_setting_button(),
                    Action::Update(updates::Command::Open),
                    cx,
                ))
            },
        );
        let feedback = Self::setting_row(
            tr("Feedback"),
            tr("Review and submit an issue on GitHub with your app version included."),
        )
        .child(Self::button(
            36_031,
            tr("Give feedback on GitHub"),
            Action::GithubFeedback,
            cx,
        ));
        let consoles_lead = Self::flow_lead(
            tr("Consoles on the network"),
            tr("Select a PlayStation 5 on your local network to pair it."),
            None,
        )
        .when(
            !matches!(self.discovery, discovery::State::Searching),
            |d| {
                d.child(
                    Self::button(36_002, tr("Search again"), Action::Scan, cx)
                        .mt_4()
                        .w(px(134.))
                        .min_h(px(32.)),
                )
            },
        )
        .when(matches!(self.discovery, discovery::State::Searching), |d| {
            d.child(
                div()
                    .mt_4()
                    .text_size(px(13.))
                    .text_color(rgb(SUBTLE))
                    .child(tr("Searching…")),
            )
        });
        let network = div()
            .flex()
            .flex_col()
            .items_start()
            .child(self.discovery_list(cx).w_full())
            .child(
                div().mt_4().child(
                    Self::button(
                        36_003,
                        tr("+ Add by IP"),
                        Action::PairStep(PairStep::Address),
                        cx,
                    )
                    .min_h(px(32.))
                    .bg(rgb(BACKGROUND))
                    .border_color(rgb(BORDER)),
                ),
            );
        div()
            .flex()
            .flex_col()
            .child(Self::flow_layout(consoles_lead, network, split, true))
            .child(Self::flow_layout(
                Self::flow_lead(
                    tr("Console and preferences"),
                    tr("Manage the saved PS5 profile, video settings and app preferences."),
                    None,
                ),
                div()
                    .flex()
                    .flex_col()
                    .child(language)
                    .child(console)
                    .child(reset)
                    .child(updates)
                    .child(feedback)
                    .child(about),
                split,
                true,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{fg_field_visible, range_value};

    #[test]
    fn frame_generation_search_and_sections_show_only_applicable_controls() {
        let capture = crate::next_boost_fg::FIRST_EXTERNAL;
        for path in [
            "frameGenerationBackend",
            "multiplier",
            "nvidiaReflex",
            "amdAntiLag",
        ] {
            assert!(fg_field_visible(path, 4) && fg_field_visible(path, capture));
        }
        for path in ["nextBoostHud", "nextBoostLowDelay", "finalFpsOnly"] {
            assert!(fg_field_visible(path, capture) && !fg_field_visible(path, 4));
        }
        assert!(fg_field_visible("vfgQuality", 4) && !fg_field_visible("vfgQuality", capture));
        assert!(fg_field_visible("fgMotion", 1) && !fg_field_visible("fgMotion", 4));
    }

    #[test]
    fn range_pointer_respects_field_steps_and_bounds() {
        assert_eq!(range_value(0., 1., 0.05, -0.4), 0.);
        assert!((range_value(0., 1., 0.05, 0.62) - 0.6).abs() < 1e-6);
        assert_eq!(range_value(0., 1., 0.05, 1.3), 1.);
    }
}
