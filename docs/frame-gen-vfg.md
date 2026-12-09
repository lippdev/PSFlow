# Internal NVIDIA VFG on Windows

**English** · [Português (Brasil)](frame-gen-vfg.pt-BR.md)

PSFlow builds `portal_media` against the D3D12 renderer from Veyra 2.2.2, commit `52481824847b6ad20c9872af1fa3575ff8b74141`. The corresponding source archive contains the engine, VFG adapter and shaders. NVIDIA supplies the binary SDK and models separately. PSFlow builds its own launcher and bridge. [Veyra 2.2.2](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2) · [Matching source](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources)

## What the player runs

- **HUD protection.** With internal VFG above 1×, the option enables four engine passes for the stationary HUD, moving HUD, center reticle and embedded subtitles. The passes detect elements in the real A/B pair, then recompose matching pixels on synthetic frames before presentation. Subtle HUDs, subtitles outside the detection area and off-center reticles can escape detection. Real frames retain their original colors. The upstream manual region editor is outside the PSFlow interface.
- **Remote Play deadlines.** Scheduling preserves the phase of real frame B. A synthetic frame expires at the end of its window or one millisecond before B, whichever comes first. The engine skips another VFG submission while earlier work is on the GPU or when the prediction would consume the real frame’s reserve. Queue order, revision and epoch survive expiry. Textures remain alive until their fences complete, and submitted GPU work runs to completion. Local files use their original playback schedule.
- **Warm-up.** Engine 2.2.2 measures the first real A/B pair separately from resets and steady-state cost. The HDMI 60→30 phase heuristic is specific to that input. This integration uses the existing PSFlow network and polling settings and adds no Reflex, AL2 or driver options.
- **Applied state.** Per-revision `vfg-state` records the applied multiplier, synthetic submissions, initialized passes, real and synthetic Presents and expirations in `stream.log`. An initialized pass may have no match in a given frame. Physical presentation and input latency require separate measurements.

Engine 2.2.2 retired the earlier bridge’s ID 8 (`XeFG XMX`). Loading that preference disables frame generation. Standard Intel XeSS FG has its own ID. The bridge uses two SDL controller files from Veyra 2.2.1, commit `b9cc86aa9f68462ea740afe6104db4d5ce227aeb`. The PIN adapter passes the prompt ID required by the new ABI. Engine changes still need regression testing on a real console. [Controller sources](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.1-sources)

## Build the bridge without Qt

Use an x64 Visual Studio 2022 developer shell with the Windows SDK and DXC, CMake 3.24 or later, Ninja, Python 3, Git and Rust MSVC. Set the prefix variables below to the x64 development dependencies.

```powershell
$work = 'C:/build/psflow-vfg'
$engine = ./native/prepare-engine.ps1 -Destination "$work/engine"
cmake -S native -B "$work/native" -G Ninja -DCMAKE_BUILD_TYPE=Release `
  "-DVEYRA_SOURCE_DIR=$engine" `
  "-DVEYRA_FFMPEG_ROOT=$ffmpeg" "-DVEYRA_LIBDOVI_ROOT=$dovi" `
  "-DVEYRA_RP_CHIAKI_SOURCE_DIR=$chiakiStage" "-DVEYRA_RP_CHIAKI_VERIFY_DIR=$chiakiClean" `
  "-DCMAKE_PREFIX_PATH=$nativePrefixes" "-DPKG_CONFIG_EXECUTABLE=$pkgconf" `
  "-DOPENSSL_ROOT_DIR=$openssl" "-DSDL3_DIR=$sdlConfig" `
  "-DVEYRA_CUDA_DRIVER_INCLUDE_DIR=$cudaHeaders" "-DVEYRA_NVENC_HEADERS_ROOT=$nvencHeaders" `
  "-DVEYRA_DLSS_SDK_ROOT=$dlssSdk" "-DVEYRA_NVOF_SDK_ROOT=$opticalFlowSdk" `
  -DVEYRA_ENABLE_D3D12_DEBUG=OFF -DVEYRA_ENABLE_EXPERIMENTAL_DLSSNR=ON
cmake --build "$work/native" --target portal_media remote_vfg_policy_test remote_connection_test
ctest --test-dir "$work/native" -R '^remote_(vfg_policy|connection)$' --output-on-failure
$env:PORTAL_NATIVE_DIR = "$work/native"
cargo build --locked
```

When Remote Play starts super resolution from an effects-free chain, the player keeps presenting the original video while it prepares the new pipeline. External frame generation continues to see the same video surface. In `stream.log`, `present-cost` breaks CPU preparation time into client and window queries, scale and HDR preparation, surface reads, and size or metadata updates. A presentation taking at least 80 ms records an immediate sample.

Build `remote_sr_replay_test` and place it beside the package dependencies. Run `remote_sr_replay_test.exe <1080p60-clip> <log-file>` with at least 20 seconds of video and a GPU that supports RTX Video SR. The test exercises live scheduling at 2560×1440, counts original presentations during setup, waits for the first upscaled frame, and tests canceling and reopening.

| Component | Development dependencies |
|---|---|
| FFmpeg and libdovi | An FFmpeg 9 prefix with headers, import libraries and `share/ffmpeg/FindFFMPEG.cmake` for avcodec, avformat, avutil, avfilter, swresample and swscale. Use matching ABI DLLs and include dav1d. [Patched FFmpeg 9.0.2 and libdovi](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources) |
| Chiaki and SDL | Use the pinned engine’s `scripts/remoteplay/dependency-lock.json` and `verify-chiaki-stage.py` for Chiaki `0e16950165f06e5c3291537c2eeba6e852be7120`, its patches and submodules. The MSVC prefix includes static SDL 3.4.14, Opus, OpenSSL, libevent, miniupnpc and json-c. Nanopb requires `protoc` and Python `protobuf`. Veyra 2.2.2 reuses the 2.2.1 Remote Play source archive. |
| GPU APIs | CUDA Driver headers 12.9, NVENC headers `n13.0.19.1`, DLSS/NGX 310.7 and Optical Flow 5.0.7. The driver provides `nvcuda.dll`. Other upstream SDKs are optional. |

Pass `-NativeBuild "$work/native"`, `-RuntimeAssets` and a fresh `-Destination` to the packager. Include the bridge dependencies and the matching shaders from `$work/native/veyra/shaders`. For VFG, extract the Maxine Windows wheel with SHA-256 `5aaf6a42bc6b6dbbf52fcb714194c994a6893cbbf7ada38bc2165a1f83e4a6fc`. From `nvvfx/libs`, copy `NVVideoEffects.dll`, `NVCVImage.dll`, `nvVFXVideoFrameGeneration.dll`, `nvngxruntime.dll` and `cudart64_12.dll` into `runtime/nvidia-vfg`. Keep the wheel notices in `licenses/nvidia-vfg`. Initialization depends on the adapter, driver, model, resolution and available memory. RTX 30 (SM86) uses upstream’s experimental compatibility path. [Maxine wheel](https://pypi.nvidia.com/nvidia-vfx/nvidia_vfx-0.2.0.0-cp311-cp311-win_amd64.whl)

The engine and HUD passes are GPL-3.0. The upstream notices credit PushFPS under GPL-3.0-or-later. The separate Maxine sample is MIT. The binary SDK, model weights and CUDA runtime carry NVIDIA’s software, AI product, model and third-party terms. Permission to use a model or assemble a local QA package does not itself grant permission to redistribute the SDK. [Maxine sample](https://github.com/NVIDIA-Maxine/VFX-SDK-Samples/tree/52011f89c1741d06b40ea312af1f20be8be9ec62) · [Source and notices](provenance.md)

## Compare runs with the same video

Build `veyra_present_scaling_tests` and run `veyra_present_scaling_tests.exe --shader-dir dist/shaders`. It measures GPU time and validates upscaling, downscaling, rotation and HDR. The 4K-to-720p presenter skips zero-weight rows and the SR reduction pass evaluates only weights used by each pixel. Keep adapter, dimensions and content constant and alternate the run order.

For a player comparison, use the same 1080p60 clip, 1440p output and 2× generation. Run previous, new, new, previous. In `stream.log`, confirm the generator, upscaler and optical-flow provider. Compare median samples of `gpuFlowP95Ms`, `gpuFgBatchP95Ms` and `gpuSrP95Ms` over frames 240–660. Check submissions and expirations at session end.

On an RTX 3070, FSR 3.1 used NVIDIA optical flow and submitted 119–120 frames/s across four `FlowFill` runs. Flow P95 ranged from 7.30–7.61 ms before and 7.15–7.65 ms after. Early termination helped regions of repeated color. Both `FlowFill` modes and FidelityFX `FlowClaim` produced matching results in five D3D12 test scenes. Radeon performance requires a separate run with the FidelityFX flow provider on that hardware.

Open `psflow.exe --test-video "C:/QA/30fps-hud.mp4"`. In **Frame Generation**, select **Internal → NVIDIA VFG (internal)**. Compare 1× off, 2× with automatic HUD protection off and 2× with it on. Set the condition, reopen the clip and keep the monitor, window and other filters fixed. Confirm `vfgPresented=true` on the 2× runs in `%LOCALAPPDATA%/VeloraNR-test-video/stream.log`. Use a HUD-free track as a visual reference. Check Remote Play deadlines and cadence separately on the network and decoder path.
