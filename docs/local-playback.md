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
