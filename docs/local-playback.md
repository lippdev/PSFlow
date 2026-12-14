# Test local playback on Windows

**English** · [Português (Brasil)](teste-local-windows.md)

Build a local package and copy it to a disposable directory such as `target\qa-pip\native`. Place a synthetic clip named `qa-motion.mp4` next to `psflow.exe` and `portal_media.dll`. To compare a compatible older bridge, put it in a second directory with the same executable. Use separate copies for testing. [Build instructions](../README.md#development) · [Asset credits](provenance.md)

Run these commands from the worktree root in PowerShell.

```powershell
$pkg = (Resolve-Path '.\target\qa-pip\native').Path
$qa = Join-Path ([IO.Path]::GetTempPath()) ('PSFlow-review-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $qa | Out-Null
$original = $env:PSFLOW_PROFILE_DIR
try {
    $env:PSFLOW_PROFILE_DIR = $qa
    Start-Process -FilePath (Join-Path $pkg 'psflow.exe') -WorkingDirectory $pkg -ArgumentList @(
        '--test-video', ('"' + (Join-Path $pkg 'qa-motion.mp4') + '"')
    )
} finally {
    $env:PSFLOW_PROFILE_DIR = $original
}
Join-Path $qa 'test-video'
```

`PSFLOW_PROFILE_DIR` redirects the console profile and preferences to the selected directory. Local video uses the `test-video` subdirectory for its own video settings and logs. The language preference is shared with the launcher in `language.txt` at the profile root. Without the override the launcher uses `%LOCALAPPDATA%\PortalPS5` and the video test uses `%LOCALAPPDATA%\VeloraNR-test-video`.

- Open **Settings → Language**, select a language and reopen the app. Check the pairing dialog and quick settings. Changes to the language should leave `quality.json`, `bitrate.txt` and any paired profile intact.
- With Next Boost running, press **F9** to open picture-in-picture and navigate the dashboard. Cancel or confirm a settings reset and check the files in the temporary directory. A saved bandwidth limit applies to the next PS5 connection.
- Press **Space** to pause. Check for **Playback paused** and two `session-sample` entries with the same frame count. Press **Space** again and verify that frames advance on the same `videoHwnd`.
- To exercise unlinking, start with a new temporary directory. In its `test-video` subdirectory, create a dummy `console.dat` and pass a nonexistent video path to the launcher. In **Settings**, canceling should preserve the file. Confirming should remove only the dummy file. Keep the fixture offline throughout this test.

## AMD Radeon Anti-Lag 2 and tearing checks

For Radeon hardware, select **AMD Radeon Anti-Lag 2** under **Frame Generation** or in quick settings. It defaults to off. In a local replay, check for `[anti-lag2] source pacing active` after enabling it. The player submits source-frame pacing and tags its own generated presents. External Next Boost owns the output of its separate process. The player disables Anti-Lag 2 on unsupported adapters, when XeSS owns presentation, or after a driver error.

To check tearing policy in Windows, capture both processes with PresentMon during the same replay. Compare Next Boost off, balanced, and lower-latency queue using the same 1440p surface. Group by process ID because the generator can restart in balanced mode after a late-frame warning. Check `AllowsTearing`, `SyncInterval` and `PresentFlags` in the CSV, and match `@source`, `@fps` and `queueRequested` in the player log. A physical scanout capture is needed to check for visible tear lines on a particular display.

For a synchronized Next Boost session, save PresentMon's `present.csv` alongside `stream.log` and run `python scripts/medir-dlss-next-boost.py --presentmon <directory>`. Use one generator process per recording. The report measures the time between display events using `TimeInMs + MsUntilDisplayed`. It includes synchronized flips that PresentMon attributes to the generator without a swap chain ID and excludes auxiliary events with an unknown sync interval. Compare the 99th percentile, maximum and count of intervals longer than 1.5 times the median alongside average FPS.

## NVIDIA Reflex Low Latency at 1440p

Use **Quick settings → Frame Generation → NVIDIA Reflex Low Latency** during playback. The preference starts off and applies to the PSFlow renderer with either internal or external frame generation. Next Boost controls its own capture queue. When changing Reflex during playback, the confirmation uses the effective state reported by the engine.

The following local replay used an RTX 3070 (Windows driver 32.0.16.2114), a 2560×1440 HEVC file at 60 fps and a 2560×1440 player surface. Super resolution and noise reduction were off. Each combination ran twice, with the second pass in reverse order. The capture window was partially outside the physical desktop to exercise the full-sized render and capture surfaces. For every external run, the Next Boost WGC source reported 2560×1440 and matched the player's video window handle.

| Next Boost | Reflex | Player FPS | Output FPS | GPU-ready p95, first / second run |
| --- | --- | ---: | ---: | ---: |
| Off | Off | 60 | 60 | 8.62 / 7.63 ms |
| Off | On | 60 | 60 | 8.45 / 7.02 ms |
| 2× | Off | 60 | 120 | 7.21 / 8.62 ms |
| 2× | On | 60 | 120 | 3.61 / 3.12 ms |

To repeat the comparison, use a separate test profile per run. Set `nvidiaReflex` to 0 or 1 in `test-video/quality.json`. For Next Boost 2×, set `frameGenerationBackend` to 9 and `multiplier` to 2. For baseline playback, use backend 4 and multiplier 1. Confirm `video=2560x1440` in `stream.log` and check for `[reflex] enable status=0` with successful sleep and marker counts on close in the enabled runs.

The table uses eight seconds after four seconds of warm-up. GPU-ready is the median of the player's one-second `gpuReadyP95Ms` samples in each run. Player FPS comes from the change in `displaySubmits` over time. External output FPS comes from Next Boost's reported `@fps`. These values cover local processing and presentation submissions. Measuring controller-to-screen latency requires a live console and a physical input/display measurement.
