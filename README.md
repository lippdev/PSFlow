# PSFlow

**English** · [Português (Brasil)](README.pt-BR.md) · [Español](README.es.md)

Play your PlayStation 5 on a Windows PC over your local network. PSFlow uses your GPU to process the video. Open the player sidebar during a game to adjust the image or check how much video is arriving from the console.

[**Download for Windows x64**](https://github.com/lippdev/PSFlow/releases/latest/download/PSFlow-Setup.exe) · [Release notes](docs/releases/0.1.0-beta.7.md) · [![Tests on main](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml?query=branch%3Amain)

![PSFlow overview with PS5 pairing and video settings](docs/images/overview.png)

## Connect your PS5

1. On a Windows x64 PC with a Direct3D 12 GPU and driver, run `PSFlow-Setup.exe`. It installs PSFlow for your Windows account, adds it to Start and opens the launcher. If Windows reports a missing `VCRUNTIME` or `MSVCP` DLL, install the x64 Visual C++ Redistributable. [Microsoft download](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)
2. Connect the PC and PS5 to the same network. On PS5, open **Settings → System → Remote Play**, enable Remote Play and choose **Pair Device** to see the temporary code. [PlayStation guide](https://www.playstation.com/en-us/support/games/remote-play-settings/)
3. In PSFlow, select **Pair console**. Pick the discovered PS5 or enter its IP address, then enter your PSN account ID and the eight digits shown on the TV. Select **Connect** to start playing. Windows protects the saved profile in `%LOCALAPPDATA%\PortalPS5`.

**Local pairing.** If you know the active user's account ID, skip the online lookup. Enter it in decimal, Chiaki Base64 (keep the final `=`) or hexadecimal with the `0x` prefix. Digits alone are always decimal. PSFlow converts the ID locally. The PS5 must still allow Remote Play for that user and issue a valid code. This also applies to modified consoles. Compatibility depends on the console and firmware.

PSFlow opens in English. Under **Settings → Language**, select **Português (Brasil)** or **Español** to switch immediately. PSFlow remembers your choice for the next launch and for local video tests. [Help translate PSFlow](https://github.com/lippdev/PSFlow/issues/19)

To try the player with a file, select **Overview → Test local video** or run `psflow.exe --test-video "C:/videos/test.mp4"`. This mode keeps its own video settings and logs. [Local playback guide](docs/local-playback.md)

Before connecting, choose the incoming stream resolution (720p or 1080p), video codec (H.265 or H.264), dynamic range and bitrate. HDR requires H.265. PSFlow remembers the settings for your next connection.

## Updates and feedback

When a new version is available, the launcher shows a notification. Select **View update → Download update** to download it inside PSFlow. Choose **Install and restart** when you are ready. PSFlow verifies the installer, reopens after installation and keeps your pairing and settings. You can also check under **Settings → Software updates**.

Select **Settings → Give feedback on GitHub** to open a new issue in your browser. The draft includes the PSFlow version, platform and interface language. Edit the title and description, then submit it with your GitHub account.

## During a game

| Control | What it does |
|---|---|
| **F10** or the left edge of the video | Opens **Quick settings**. Pin the sidebar to keep it visible while playing. |
| **Stream** | Shows bitrate received over the past second, the current limit, incoming and decoded frame rates, and frames lost in this session. Changing the limit applies to the next connection. |
| **Unstable connection** | Appears over the game when the receiver detects losses or gaps. Clears after three seconds of stable reception. |
| **F11** | Toggles borderless full screen. |
| **F9** | Returns to the dashboard with picture-in-picture and pauses external capture until you expand. Select **Expand** to return to the player. |
| **Space** | Pauses or resumes supported playback. The current frame stays visible while paused. |

In the sidebar, **Tab** moves between controls and **Page Up/Down** scrolls. **Esc** closes the open menu first, then the sidebar.

### Image processing and frame generation

The Windows installer includes the player, Remote Play bridge, media libraries and shaders. Features that use vendor models or runtimes require a compatible GPU and those components installed locally.

| Feature | Where to find it |
|---|---|
| Super resolution and anti-aliasing | **Filters & Upscaling** or **Quick settings**. The original stream keeps playing while a supported session prepares super resolution. Select **AMD FSR Native AA** or **NVIDIA DLAA** for anti-aliasing at the original frame size. Each requires its GPU runtime. |
| Neural noise reduction | Under **DLSS 5**, choose the optimized runtime for RTX 20/30/40 or the original runtime for RTX 50. The DLSS 5 page is hidden on Radeon pending a compatible model. [AMD runtime setup](docs/amd-runtimes.md) |
| Internal NVIDIA VFG | **Frame Generation → Internal**. Optional HUD protection preserves detected interface elements in generated frames. [VFG setup and verification](docs/frame-gen-vfg.md) |
| Next Boost capture | The Windows installer includes the engine. Under **Frame Generation → External · Next Boost**, choose 2×–6×, HUD protection, a low-latency queue or final FPS. Pinning the sidebar preserves capture dimensions. [Next Boost setup and measurements](docs/frame-gen-next-boost.md) |

<details>
<summary>Measure frame timing during a session</summary>

Select **Quick settings → Measure frame timing · 15 s**. PSFlow uses ETW to record presentations submitted to Windows by the renderer and Next Boost. **Open report** opens the folder containing `apresentacoes.csv`, `resumo.csv` and `sessao.log`. The summary gives median, P95 and maximum intervals per process and window. The log records applied settings, FPS and the video window handle (`videoHwnd`). PSFlow reports lost trace events and insufficient tracing permissions.

To compare two runs, put the matching `stream.log` and `frames.log` in each run directory and execute `python scripts/medir-dlss-next-boost.py run-A run-B`. Use the same clip, GPU, output resolution and multiplier. These measurements describe presentation timing on the PC. Controller-to-display latency requires a physical measurement. [1440p comparison procedure](docs/frame-gen-vfg.md)

</details>

## Development

The interface uses Rust and GPUI. The C++ `portal_media` bridge connects the player to the D3D12 engine, Chiaki, FFmpeg and SDL. The Windows workflow rebuilds the bridge and shaders with MSVC. [Pinned dependencies and build instructions](docs/frame-gen-vfg.md)

From an x64 Visual Studio developer shell with the matching `portal_media.lib`, DLL and media libraries available, run the following commands.

```powershell
$env:PORTAL_NATIVE_DIR = 'C:/build/portal-native'
$env:PATH = "$env:PORTAL_NATIVE_DIR;C:/build/media-assets;$env:PATH"
cargo test --locked --release
cargo build --locked --release
```

To bundle models and runtimes you have locally, run `./package.ps1 -NativeBuild 'C:/build/portal-native' -RuntimeAssets 'C:/build/media-assets'`. Add `-NextBoostEngine 'C:/path/framegen/engine'` for the external generator. Keep the DLLs, models and shaders beside `dist/psflow.exe`. [Runtime layout](docs/frame-gen-vfg.md)

### Tests and releases

- CI runs on pushes and pull requests to both `develop` and `main`. Linux tests the receiver with controlled inputs. Windows runs the Rust and native suites, builds the release and installs the setup executable, checks the player and bridge, repeats the installation and tests uninstallation.
- Each run records JSON, JUnit and logs by commit. The GitHub summary includes test counts, failures, duration and download size. A synthetic 1440p capture checks the measurement calculations. GPU performance and PS5 behavior require hardware tests. [CI runs and artifacts](https://github.com/lippdev/PSFlow/actions/workflows/ci.yml)
- Branch from `develop` into `feature/<name>` and open a PR back to `develop`. For a release, prepare `release/<version>` from `develop`, update `Cargo.toml`, `Cargo.lock` and `docs/releases/<version>.md`, merge into `develop`, then open **develop → main**. Start urgent fixes on `hotfix/<name>` and merge into both branches. Use Conventional Commits.
- After the merge, CI tests the commit on `main` and publishes the tag, release notes, tested installer and `SHA256SUMS.txt`. Beta tags default to prereleases. To publish a beta as **Latest** and have its users follow regular releases, add its version to the [regular release list](docs/releases/regular-versions.txt). Repeated runs preserve the published download. [Release workflow](.github/workflows/release.yml)

## Credits

PSFlow derives from **Veyra-NRVideo** by Likely7 and contributors. Chiaki provides the Remote Play protocol. PSFlow source is available under GPLv3. Distributed components retain their own notices and licenses. [Sources and acknowledgments](docs/provenance.md) · [PSFlow license](LICENSE)
