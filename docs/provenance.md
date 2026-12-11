# Credits and corresponding source

**English** · [Português (Brasil)](proveniencia.md)

PSFlow derives from Veyra-NRVideo by Likely7 and contributors. Its immediate base is the VeloraNR snapshot at `4b95f2b9c23d09114e49365e701fa6b42d33add9`, tree `4e1c65e95de2289e2237527f6c7aa840e3f10d0e`. It includes the Rust/GPUI interface, C++ bridge and engine patch. PSFlow started a separate commit history when the project changed its name and documentation. Contributor history is available upstream. [Veyra-NRVideo](https://github.com/Likely7/Veyra-NRVideo) · [VeloraNR snapshot](https://github.com/lippdev/veloranr/tree/4b95f2b9c23d09114e49365e701fa6b42d33add9)

- The D3D12 renderer, engine and shaders come from Veyra 2.2.2 at `52481824847b6ad20c9872af1fa3575ff8b74141`. The build also uses two SDL controller files from Veyra 2.2.1 at `b9cc86aa9f68462ea740afe6104db4d5ce227aeb`. [Engine](https://github.com/Likely7/Veyra-NRVideo/tree/52481824847b6ad20c9872af1fa3575ff8b74141) · [Controller source](https://github.com/Likely7/Veyra-NRVideo/tree/b9cc86aa9f68462ea740afe6104db4d5ce227aeb) · [Upstream notices](https://github.com/Likely7/Veyra-NRVideo/blob/52481824847b6ad20c9872af1fa3575ff8b74141/THIRD_PARTY_NOTICES.md)
- The HUD passes in Veyra include work by DosukaSOL and PushFPS contributors, copyright © 2026, GPL-3.0-or-later as documented in the upstream notices. [PushFPS source](https://github.com/DosukaSOL/PushFPS/tree/3be641ca70f8179838cef4a8ff6cc3117664d185)
- Chiaki supplies the Remote Play protocol and session under AGPL-3.0-only with the upstream OpenSSL exception. SDL 3.4.14 provides controller support. FFmpeg, libdovi and the other libraries in the build recipe provide media processing. [chiaki-ng](https://github.com/streetpea/chiaki-ng/tree/0e16950165f06e5c3291537c2eeba6e852be7120) · [SDL](https://github.com/libsdl-org/SDL/tree/release-3.4.14) · [FFmpeg](https://github.com/FFmpeg/FFmpeg) · [Build recipe](frame-gen-vfg.md)
- The Windows installer includes the PSFlow executable, media bridge, compiled shaders and playback libraries. The `licenses/` directory contains build notices. Setup also includes the reviewed Next Boost 1.1.1 runtime and its component notices in `framegen/engine/`. The installer builder verifies the runtime archive by SHA-256. [Next Boost package](https://github.com/lippdev/nextboost-updates/releases/tag/psflow-runtime-1.1.1)

## Reproduce a Windows build

The player integrates AMD Radeon Anti-Lag 2 through AMD's MIT-licensed Direct3D 12 SDK header at commit `390aa4a8c8655d0ae6e90079db2c85e103a96da3`. The Windows package includes the upstream copyright and license under `licenses/AMD-Anti-Lag-2.txt`. [AMD SDK source](https://github.com/GPUOpen-LibrariesAndSDKs/AntiLag2-SDK/blob/390aa4a8c8655d0ae6e90079db2c85e103a96da3/ffx_antilag2_dx12.h)

The README in the installation folder points to its exact PSFlow commit. At that revision, the Windows build script pins vcpkg, the SDKs and libdovi. Engine preparation verifies the source archives and applies local patches. To retrieve the Rust dependencies for that revision, run `cargo vendor --locked`. [Windows build](../scripts/ci/windows-native.py) · [Engine preparation](../native/prepare-engine.ps1) · [Cargo lockfile](../Cargo.lock)

Veyra publishes the engine, patched FFmpeg, Remote Play and Dolby Vision source archives. The two SDL controller files come from the 2.2.1 archives. Inside the engine, `scripts/remoteplay/dependency-lock.json` identifies the Chiaki revision and Remote Play dependency sources. [Veyra 2.2.2 source archives](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.2-sources) · [Veyra 2.2.1 source archives](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.1-sources)

## Interface

The interface uses GPUI. The PSFlow mark and app icon come from its original design. Instrument Sans and its OFL notice are in `assets/`. Setup links to Pyrosoft’s external PSN account ID tool. [GPUI](https://docs.rs/gpui/0.2.2/gpui/) · [Instrument Sans](https://github.com/Instrument/instrument-sans) · [Font license](../assets/OFL-Instrument-Sans.txt) · [Account ID lookup](https://pyrosoft.pro/psnid/)

Technical values use the original JetBrains Mono Regular 2.304 TTF. Interface icons come from Lucide. The app embeds static instances of Bricolage Grotesque and Source Sans 3. [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono/tree/v2.304) · [JetBrains Mono OFL](../assets/OFL-JetBrainsMono.txt) · [Lucide license](../assets/LICENSE-Lucide.txt) · [Bricolage Grotesque OFL](../assets/OFL-BricolageGrotesque.txt) · [Source Sans 3 OFL](../assets/OFL-SourceSans3.txt)

The instances derive from the Latin `wght-normal.woff2` files in `@fontsource-variable/bricolage-grotesque@5.3.0` and `@fontsource-variable/source-sans-3@5.3.1`. The internal `PSFlow Bricolage` family uses the 14 pt optical size and width 100. The instances record the shared family in legacy and typographic names and the weight in `OS/2`. Removing `STAT` keeps DirectWrite from grouping families by the fixed optical-size axis.
