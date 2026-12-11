# AMD runtimes on Windows

PSFlow builds against the FidelityFX SDK 2.4.0 headers. To test an upscaling provider, select **Filters & Upscale → Super resolution → FSR**. The stream log records the provider version reported by the engine when available. Check this on the test GPU before recording an FSR version as supported.

The launcher only offers FSR when the installed upscaler can create a context on the selected adapter. The selector uses the provider version returned by that context. DLSS 5 remains hidden on Radeon while a replacement noise-reduction model is being evaluated.

## Packaging a supplied bundle

Pass `--amd-runtimes <directory>` to `scripts/ci/package-windows.py` when building a test package. Place one or more of the following directories inside that directory. Include the bundle's dependencies, model assets and notices alongside its entry points. The packager preserves their relative paths under `runtime_local` in the Windows installer.

| Directory | Contents |
| --- | --- |
| `amd/fidelityfx/` | Matching DirectX 12 FidelityFX loader and upscaler provider. Package the official and experimental providers in separate test builds because they use the same filenames. |
| `amd-nr/` | lmxxf Small and Original runtime DLLs, their dependencies and populated `assets/` directory. |
| `amd-nr-rdna3/` | RDNA 3 worker, network DLL, ZLUDA runtime, kernels and translation cache. |

The packager checks bundle structure. To validate playback, compare the same 1080p clip at 1440p output with frame generation off. Record the adapter, driver, reported provider, frame times and dropped frames, and inspect the HUD during motion. Cross-vendor FSR and Radeon model testing are tracked in [issue #32](https://github.com/lippdev/PSFlow/issues/32).
