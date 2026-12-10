# Next Boost frame generation

**English** · [Português (Brasil)](frame-gen-next-boost.pt-BR.md)

Under **Frame Generation → External · Next Boost**, you can enable **HUD protection** or the **Low-latency queue**. Both controls also appear in the player’s quick settings. Changing either restarts capture. Selecting an internal generator stops external capture before applying the new mode. Entering picture-in-picture pauses Next Boost. Expanding the playing video resumes capture with the selected generator and multiplier.

PSFlow requests VSync on every monitor refresh (`sync=2`). Engine 1.1.1 handles queue depth independently. In a 240 Hz monitor test with 3× WGC capture, Next Boost FG and NVIDIA DLSS MFG confirmed VSync, a cap of 232 presentations/s and at most one queued frame with the low-latency option enabled.

- **HUD protection** requests `hud_ai=1`. The shared compositor detects HUD elements across a captured pair and can copy matching pixels from the nearest real frame into synthetic frames. The panel reports **Applied** only after the engine confirms the expected WGC window, generation above 1× and a positive composition count. After 25 seconds without confirmation it reports **Requested · composition unconfirmed**. A later positive report can still confirm it. An unrecognized engine hash, missing dependencies or an engine error can make protection unavailable. The count describes compositions and cannot establish their visual quality.
- **Low-latency queue** requests `queue=0` in place of the balanced `queue=1`. Output scheduling uses the median recent cost. If at least a quarter of 100 or more pairs arrive late in one engine report, PSFlow restarts capture with the balanced queue. Toggling low latency off and on retries the short queue. The panel confirms Queue 0 only when the engine reports the active phase target. This setting measures neither controller latency nor a new synthetic-only deadline policy.

## Engine protocol

PSFlow launches `framegen/engine/nvngx.dll` with `--config` and its own video window handle. It sets `capture_api=1` (WGC), `source=0` (window) and `window_mode=2` (keep source size). Generator IDs are Next Boost FG `2`, NVIDIA DLSS MFG `0` and Intel XeSS MFG `1`. The bridge presents the source at 1×. The Next Boost process owns capture, textures, compositing and output Presents. On the reviewed engine, `link=0` prevents a DLSS 5 Manager session from replacing the source. Reporting another HWND or API via `@source` stops capture. Recreating the video window requires a restart. `@mfg` reports the multiplier and `@fps` reports engine frame rates.

The reviewed engine is **1.1.1**, SHA-256 `966998205b6e90e298badf6610b64f8eb345652d588a0b7fbcd3a2a779484375`. It has no capability query. PSFlow sends the extra options to that binary, checks local HUD dependencies and reads the current process’s diagnostics with `--verbose`. Other binaries receive the established parameters. A future versioned capability protocol could report per-generator applied state and counts of real, synthetic and dropped frames by reason and session. PSFlow sends no speculative deadline parameters.

Engine messages include `[hud] SMHUD:`, `[hud] SMHUD is not available` and `[hud] SMHUD off`. The expected model path is `ai/smhud.onnx`.

For DLSS MFG, `--cards` parses `generator=0` and lists adapters. It does not start WGC or evaluate HUD composition. Engine 1.1.1 may change its NVIDIA driver profile when a DLSS MFG session starts, even with a disposable PSFlow profile. Use a test environment where this is authorized and keep the generator the same in both runs.

## Quick settings geometry

With the rebuilt bridge in `PORTAL_NATIVE_DIR` and its dependencies on `PATH`, run `cargo run --locked --example panel_geometry_check`. The fixture checks the HWND, viewport and first GPUI layout for two expansions from 100×48 to the full panel, including narrow layouts and 1080-pixel height. It checks hit-testing of compact notifications and verifies that pinning preserves the external video window and rectangle. It uses hidden windows at the machine’s actual DPI.

## Compare captures

1. Open a synthetic file in a disposable profile with `psflow.exe --test-video "C:/QA/30fps-hud.mp4"`. Use a dedicated desktop session because Next Boost can bring the captured window forward. Start with **Next Boost FG** to exercise the path independent of DLSS MFG’s NVIDIA profile management.
2. Hold clip, generator, output, refresh rate, geometry and filters constant. Compare A, external 2× with HUD and low latency off, against B, A with HUD on, and C, A with low latency on. Use 1× as a separate reference. Restart the clip and alternate order over three repetitions. Verify the captured HWND, `@mfg 2` and each condition’s applied state.
3. For HUD comparisons, align synthetic frames from the same clip position using `made` and the source ID where available. Inspect fixed and moving HUD elements, edges and an unrelated background area. Leave `SM_HUD_SHOW` and `SM_HUD_NOSHOW` unset for the comparison.
4. For cadence, set `SM_FRAME_LOG=1` on every run. The engine’s `frames.log` identifies `REAL` and `made` presentations. Compare base rate, interval P50/P95/P99 and counts in the same segment. Record late pairs and advanced frames separately. Internal ETW can corroborate intervals by PID and HWND. Scanout and controller-to-display latency require physical instrumentation.

## DLSS SR with Next Boost FG

Select **Super resolution → DLSS** and **Motion source → Automatic**. At 4K, 6K and 8K the player requests the faster NVIDIA optical flow profile for single-pass DLSS SR with NR, DLAA and internal generation off. The selected DLSS model stays active. Moving edges can differ. **Optical flow** retains the balanced profile. At 5K, ready time was 16.24–16.30 ms with the fast profile and 15.96–15.97 ms with balanced, so PSFlow keeps balanced at that target.

With Next Boost FG, 8K DLSS and automatic motion, the balanced queue requests normal GPU priority for the 1.1.1 capture engine, leaving more GPU time for real frames. The low-latency option keeps generator priority and requests the short queue. Priority applies to that session’s capture process.

### RTX 3070 measurements

The test used a local 1080p60 file, DLSS model K, Next Boost FG 2× and a 1150×680 capture window. DLSS target refers to processing resolution before presentation in that window. Each range covers two runs. Output FPS counts real and synthetic presentation calls.

| Target and metric | Previous | Updated |
|---|---:|---:|
| 4K · P95 frame ready time | 12.17–12.25 ms | 11.55–11.73 ms |
| 6K · P95 frame ready time | 25.37–27.04 ms | 18.56–19.45 ms |
| 8K · output FPS under load | 95.48–96.16 | 101.09–101.50 |
| 8K · median lateness against generator schedule | 11.77–12.64 ms | 20.45–20.89 ms |

4K and 6K output stayed near 120 FPS. The 8K sequence was previous, flow-only, both changes twice, flow-only, previous. A reverse-order check of the final package measured 109.59 and 111.10 FPS, with phase lateness of 9.01 and 17.17 ms respectively. Runs in which a window obscured the generator were discarded. These figures apply to that local clip and GPU.

To reproduce, keep the clip, window, profile settings and segment the same, keep the player in front and start each run with `SM_FRAME_LOG=1` and a fresh profile. Before starting another session, copy the profile’s `stream.log` and `%LOCALAPPDATA%/MFG SUPER MOTION/Engine/frames.log` into the same directory. Run `python scripts/medir-dlss-next-boost.py run-A run-B` to generate CSV. It checks the HWNDs, DLSS creation, NVIDIA flow and 2× generator, takes median `gpuReadyP95Ms` samples from frames 240–1100, and counts presentations between seconds 5 and 17. Phase lateness comes from the engine clock.
