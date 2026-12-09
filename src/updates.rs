use super::*;
use distribution::{Error, Installer, Release};
use semver::Version;

#[derive(Clone, Copy)]
pub(super) enum Command {
    Open,
    Hide,
    Check,
    Download,
    Install,
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading(Version, u8),
    Ready(Installer),
    Installing,
}

#[derive(Default)]
pub(super) struct Updates {
    state: State,
    error: Option<Error>,
    toast: bool,
    pub dialog: bool,
    previous_focus: Option<FocusHandle>,
}

impl Portal {
    pub(super) fn launcher_can_update(&self, cx: &Context<Self>) -> bool {
        !self.local_preview
            && self.can_unlink()
            && !self.page.is_dialog()
            && self.confirmation.is_none()
            && self.connection_wave.read(cx).phase == connection_wave::Phase::Ready
    }

    pub(super) fn show_update_toast(&self, cx: &Context<Self>) -> bool {
        self.updates.toast && self.menu.is_none() && self.launcher_can_update(cx)
    }

    pub(super) fn start_update_checks(&mut self, cx: &mut Context<Self>) {
        self.check_update(cx);
        cx.spawn(async |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(6 * 3600))
                    .await;
                if this
                    .update(cx, |p, cx| {
                        if p.launcher_can_update(cx) && !p.updates.dialog {
                            p.check_update(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn check_update(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.updates.state, State::Idle | State::Current) {
            return;
        }
        self.updates.state = State::Checking;
        self.updates.error = None;
        let work = cx
            .background_executor()
            .spawn(async { distribution::check() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |p, cx| {
                p.updates.state = match result {
                    Ok(Some(release)) => {
                        p.updates.toast = !p.updates.dialog;
                        State::Available(release)
                    }
                    Ok(None) => State::Current,
                    Err(error) => {
                        p.updates.error = Some(error);
                        State::Idle
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let State::Available(release) = &self.updates.state else {
            return;
        };
        let release = release.clone();
        self.updates.state = State::Downloading(release.version.clone(), 0);
        self.updates.error = None;
        let cache = self.profile.with_file_name("updates");
        let (sender, receiver) = async_channel::unbounded();
        let target = release.clone();
        let work = cx.background_executor().spawn(async move {
            distribution::download(target, &cache, |percent| {
                let _ = sender.try_send(percent);
            })
        });
        cx.spawn(async move |this, cx| {
            while let Ok(percent) = receiver.recv().await {
                if this
                    .update(cx, |p, cx| {
                        if let State::Downloading(_, value) = &mut p.updates.state {
                            *value = percent;
                            if p.updates.dialog {
                                cx.notify();
                            }
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = work.await;
            let _ = this.update(cx, |p, cx| {
                p.updates.state = match result {
                    Ok(installer) => State::Ready(installer),
                    Err(error) => {
                        p.updates.error = Some(error);
                        State::Available(release)
                    }
                };
                p.updates.toast = !p.updates.dialog;
                cx.notify();
            });
        })
        .detach();
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.updates.state, State::Ready(_)) {
            return;
        }
        let State::Ready(installer) = std::mem::replace(&mut self.updates.state, State::Installing)
        else {
            unreachable!()
        };
        let release = installer.release.clone();
        let work = cx
            .background_executor()
            .spawn(async move { installer.run() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |p, cx| match result {
                Ok(()) => cx.quit(),
                Err(error) => {
                    p.updates.state = State::Available(release);
                    p.updates.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn update_action(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.updates.state, State::Installing) {
            return;
        }
        match command {
            Command::Hide => {
                self.updates.toast = false;
                self.updates.dialog = false;
                self.updates
                    .previous_focus
                    .take()
                    .unwrap_or_else(|| self.focus.clone())
                    .focus(w);
            }
            _ if !self.launcher_can_update(cx) => return,
            Command::Open => {
                self.updates.previous_focus = w.focused(cx);
                self.updates.dialog = true;
                self.updates.toast = false;
                self.check_update(cx);
                self.cancel_focus.focus(w);
            }
            Command::Check if self.updates.dialog => self.check_update(cx),
            Command::Download if self.updates.dialog => self.download_update(cx),
            Command::Install if self.updates.dialog => self.install_update(cx),
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn update_setting_button(&self) -> &'static str {
        match self.updates.state {
            State::Checking | State::Downloading(..) => tr("View progress"),
            State::Available(_) | State::Ready(_) => tr("View update"),
            _ => tr("Check for updates"),
        }
    }

    pub(super) fn update_setting_detail(&self) -> &'static str {
        if !self.can_unlink() || self.local_preview {
            return tr("Return to the launcher to update PSFlow.");
        }
        tr("PSFlow checks for new versions when you open the launcher.")
    }

    pub(super) fn update_toast(&self, cx: &Context<Self>) -> Div {
        let (title, version) = match &self.updates.state {
            State::Available(release) if self.updates.error.is_some() => {
                (tr("Update needs attention"), &release.version)
            }
            State::Available(release) => (tr("Update available"), &release.version),
            State::Ready(installer) => (tr("Ready to install"), &installer.release.version),
            _ => return div(),
        };
        div()
            .absolute()
            .right_4()
            .bottom_4()
            .occlude()
            .w(px(326.))
            .max_w_full()
            .rounded_xl()
            .border_1()
            .border_color(rgb(CONTROL_BORDER))
            .bg(rgb(PANEL))
            .p_4()
            .shadow_md()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size_2().rounded_full().bg(rgb(ACCENT)))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
            .child(
                div()
                    .mt_1()
                    .font_family(MONO_FONT)
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child(format!("PSFlow {version}")),
            )
            .child(
                div()
                    .mt_3()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(Self::button(
                        36_032,
                        tr("View update"),
                        Action::Update(Command::Open),
                        cx,
                    ))
                    .child(Self::button(
                        36_033,
                        tr("Later"),
                        Action::Update(Command::Hide),
                        cx,
                    )),
            )
    }

    pub(super) fn update_dialog(&self, cx: &Context<Self>) -> AnyElement {
        let (title, detail, primary) = match &self.updates.state {
            State::Idle => (
                tr("Update check failed"),
                String::new(),
                Some((tr("Try again"), Command::Check)),
            ),
            State::Checking => (tr("Checking for updates…"), String::new(), None),
            State::Current => (
                tr("PSFlow is up to date"),
                format!("PSFlow {}", env!("CARGO_PKG_VERSION")),
                None,
            ),
            State::Available(release) => (
                tr("Update available"),
                msg!(
                    "Download PSFlow {version} now. You can keep using the launcher until you restart.",
                    version = release.version
                ),
                Some((tr("Download update"), Command::Download)),
            ),
            State::Downloading(version, percent) => (
                tr("Downloading update"),
                format!("PSFlow {version} · {percent}%"),
                None,
            ),
            State::Ready(installer) => (
                tr("Ready to install"),
                msg!(
                    "PSFlow will close, install version {version} and reopen. Your pairing and settings are kept.",
                    version = installer.release.version
                ),
                Some((tr("Install and restart"), Command::Install)),
            ),
            State::Installing => (tr("Starting the installer…"), String::new(), None),
        };
        let mut body = div().flex().flex_col().gap_3().child(
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
        if !detail.is_empty() {
            body = body.child(div().text_color(rgb(MUTED)).child(detail));
        }
        if let State::Downloading(_, percent) = self.updates.state {
            body = body.child(
                div().h(px(5.)).rounded_full().bg(rgb(BUTTON_HOVER)).child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(rgb(ACCENT))
                        .w(relative(f32::from(percent) / 100.)),
                ),
            );
        }
        if let Some(error) = self.updates.error {
            let message = match error {
                Error::Network => {
                    tr("Could not reach GitHub. Check your connection and try again.")
                }
                Error::Integrity => tr("The installer could not be verified. Try again later."),
                Error::Disk => {
                    tr("Could not save or read the installer. Check your free space and try again.")
                }
                Error::Launch => {
                    tr("Windows could not start the installer. Download it again to retry.")
                }
            };
            body = body.child(div().text_color(rgb(TEXT)).child(message));
        }
        if !matches!(self.updates.state, State::Installing) {
            let dismiss = match self.updates.state {
                State::Checking | State::Downloading(..) => tr("Hide"),
                State::Ready(_) | State::Available(_) => tr("Later"),
                _ => tr("Close"),
            };
            body = body.child(
                div()
                    .mt_2()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(
                        Self::button(36_034, dismiss, Action::Update(Command::Hide), cx)
                            .track_focus(&self.cancel_focus),
                    )
                    .when_some(primary, |row, (label, command)| {
                        row.child(Self::button(36_035, label, Action::Update(command), cx))
                    }),
            );
        }
        self.modal(body)
    }
}
