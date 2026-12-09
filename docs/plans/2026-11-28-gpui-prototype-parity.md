# PSFlow GPUI parity plan

This historical plan records the initial port of the approved interface. Its checklist reflects the verification performed at the time.

**Goal.** Bring the approved navigation, overview, pairing flow and video settings into the existing Rust UI. `src/dashboard.rs` owns layout, navigation, cards and settings groups. `src/main.rs` coordinates pairing steps and actions. `src/pairing.rs` reuses pure validation logic and preserves the FFI contract. The target is Windows x64 with Rust MSVC and GPUI. The reference was a separately supplied copy of `remote-play.html`.

The scope covered a local worktree. The original plan excluded changes to `develop`, Veyra Qt, the video pipeline and publication. Preserve the bitrate contract, per-layer controls, DLL selection, FG/ANR/Next Boost, and existing states and telemetry. The approved native PiP extension is opt-in and keeps the legacy contract. Restore selected categories only and unlink only the specified local profile.

## Verification focus

Empty or failed discovery offers retry and manual IP entry. Selecting a console opens credentials. Manual entry accepts supported hostnames. Pairing succeeds only after native registration. The console login passcode remains separate and masked. Narrow layouts and keyboard navigation must keep bitrate and all generators accessible.

## 1. Navigation and session

- [x] Group Filters & Upscaling, DLSS 5 and Frame Generation under Image quality. Keep the screens accessible and display real status in the footer.
- [x] Build the console card, quick settings and shortcuts using actual session and address data.
- [x] Verify Windows navigation, states and bitrate persistence in an isolated profile.

## 2. Pairing

- [x] Test manual address validation and the fields available at each step.
- [x] Reuse discovery, selection and registration for automatic and manual addresses, credentials and confirmation. Keep the login passcode separate.
- [x] Open the wizard, exercise the empty-address error, advance to credentials and go back without registering a console.
- [ ] Check discovery, first pairing, login passcode, wake and controller input on a real PS5.

## 3. Settings

- [x] Group fields with headings and indicators driven by actual values. Retain schema controls and existing actions.
- [x] Check group coverage and verify the native contract in the diff.
- [x] Run formatting, `cargo check --locked --offline --all-targets` and isolated pairing and quality tests.
- [x] Run the native build and nine tests, render the interface and exercise `--test-video` with the compatible bridge. The bridge source, 219 fields and timing header match the local Ninja inputs. The x64 pair exports the 20 expected symbols.
- [ ] Verify active DLSS and FG on a compatible GPU and PS5. Local playback used effects disabled.

## 4. Approved HTML layout

- [x] Compare the external HTML and app client area at 1280×900 and 860×720 with a 1/96 DPI factor. Use real state and omit the reference’s fixed hosts from captures.
- [x] Align navigation indicators, palette, hierarchy and spacing. Use two-column flows above 880 px. Check Tab in the pairing form.
- [x] Add switches, selectors, sliders and advanced sections. Check DLSS DLL selection and slider input by click and arrow keys.
- [x] Compare Overview, Filters, DLSS, Frame Generation, Settings and manual pairing at both sizes. Use a documentation IP in the form.
- [x] Verify the Windows build and tests with the approved local bridge. Record differences in the FIL-6 capture index.

## 5. Player and picture-in-picture

- [x] Align the in-game panel with the approved HTML. Show the real source and state, available HUD data, image and FG settings, full screen and end-session controls. Preserve pinning, shortcuts and frame timing capture.
- [x] With the normal binary and local video, resize and toggle full screen on the same HWND while retaining the source and isolated profile.
- [x] Render the panel in an isolated QA binary with the same GPUI method and test video. Windows withheld foreground from the normal instance in that session.
- [ ] Check the overlay and shortcuts with video in an active window, then check controller input on a real PS5.
- [x] Separate presentation from dashboard navigation, resolve `portal_tick_rect` at runtime and preserve the 20 existing exports. Show PiP availability for the old bridge. GPUI buttons stay outside the video HWND rectangle.
- [x] With the normal executable, enter PiP, navigate, resize, expand, use F11, minimize, restore and close. Frames advanced on the same HWND after a single source open. The older DLL ran the same executable and kept the player visible when F9 was pressed.
- [x] With the same PID and WGC target, the external engine’s output window followed the video position at 286×161 yet retained a 1024×640 output. Its presenter lives in `framegen/engine/nvngx.dll`. The available contract passes startup configuration, telemetry and `stop`. It provides no output resize operation.
- [x] Apply the approved restriction. F9 stays unavailable during external capture or pending startup with an installed runtime. In PiP, trying external FG leaves the current settings in place and prompts the user to expand.
- [x] Check both directions with a moving clip. During real Next Boost FG 2× (`@fps 32 62`), F9 preserved the PID, WGC target, size and source. Attempting external FG in PiP showed the prompt, kept 1× and created no process or config file. The old bridge used the same executable.

## 6. Restore settings and unlink a local profile

- [x] Classify the 219 native fields into Filters (85), DLSS (124) and FG (10). A full reset includes the Rust default bitrate of 15 Mbps. Page resets keep the current bitrate.
- [x] Stage files before submitting the complete settings to the bridge. Preserve unknown keys and presets. On write failure, resubmit the previous settings and restore bitrate. Report any incomplete rollback.
- [x] Ask for confirmation before removing the selected `console.dat`. Do not read or decrypt credentials. Block removal during a session, PIN prompt or pairing, and reject a file that changed after confirmation.
- [x] Check reset scopes, simulated engine rejection, rollback with a locked Windows file, Escape, replaced fixtures and neighboring files. Repeat with local video and real Next Boost. [Disposable-profile test procedure](../local-playback.md)
- [ ] After deliberate unlinking, test first pairing, login passcode, wake, controller input and reconnection on a real PS5. Verify visual DLSS and FG results on hardware.
