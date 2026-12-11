# AMD runtimes on Windows

PSFlow builds against the FidelityFX SDK 2.4.0 headers. To test an upscaling provider, select **Filters & Upscale → Super resolution → FSR**. The stream log records the provider version reported by the engine when available. Check this on the test GPU before recording an FSR version as supported.

For neural noise reduction, **DLSS 5 → Noise reduction runtime** includes an experimental Radeon choice. The engine selects its RDNA 3 worker or lmxxf backend according to the active adapter. Inference requires the corresponding model and runtime. Selecting a runtime does not establish that inference succeeded.

## Packaging a supplied bundle

Pass `--amd-runtimes <directory>` to `scripts/ci/package-windows.py` when building a test package. Place one or more of the following directories inside that directory. Include the bundle's dependencies, model assets and notices alongside its entry points. The packager preserves their relative paths under `runtime_local` in the Windows installer.

| Directory | Contents |
| --- | --- |
| `amd/fidelityfx/` | Matching DirectX 12 FidelityFX loader and upscaler provider. Package the official and experimental providers in separate test builds because they use the same filenames. |
| `amd-nr/` | lmxxf Small and Original runtime DLLs, their dependencies and populated `assets/` directory. |
| `amd-nr-rdna3/` | RDNA 3 worker, network DLL, ZLUDA runtime, kernels and translation cache. |

The packager checks bundle structure. To validate playback, compare the same 1080p clip at 1440p output with frame generation off. Record the adapter, driver, reported provider, frame times and dropped frames, and inspect the HUD during motion. Cross-vendor FSR and Radeon model testing are tracked in [issue #32](https://github.com/lippdev/PSFlow/issues/32).
