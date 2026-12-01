# GPUI chrome feedback implementation plan

**Goal:** Make the existing Windows interface respond visibly without moving its controls or changing the video path.

**Architecture:** Keep visual state separate from transport and preferences. Sample only in-flight chrome transitions and let GPUI lay out and dispatch input to the new page or menu immediately.

**Tech stack:** GPUI 0.2.2, DirectWrite and the Windows client-area animation preference.

**Spec:** FIL-29; Console Mode `v2-config@215f951` is a technical reference only.

## Constraints and checks

- Preserve layout, art, palette and routes. Keep Instrument Sans and measure the embedded face and Segoe UI on the native text system before changing how supporting labels read.
- Check a rapid pointer reversal, keyboard and reduced-motion paths, and stable focus geometry. Keep the quick-panel HWND, reveal and input out of this slice.
- Open a select on the checked item, move focus without committing, and verify Escape, Tab, click outside, and the nine vertical bitrate options at narrower dimensions.
- Drive opening, playback, retry and failure with synthetic transport values. Motion must not participate in the native tick, visibility, capture or input rules.
- Run the Windows build, Rust tests and package checks with no external runtime; describe separately what the fixtures and package actually verify.
