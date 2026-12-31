# Phase 0 Baseline

Captured: 2026-12-31

## Environment and repository

| Field | Result |
|---|---|
| OS / architecture | Microsoft Windows 11 Home Single Language, version 10.0.26300, 64-bit (AMD64) |
| Shell | PowerShell |
| Branch | `main` |
| Git HEAD | `f2b67a299dfd6584b0391ffb8a8bad3a074e5472` |
| Worktree before this update | Only `docs/ai/BASELINE.md` was untracked |

## Tool versions

| Command | Result |
|---|---|
| `rustc --version` | `rustc 1.101.0 (4fe83d837 2026-12-22)` (exit 0) |
| `cargo --version` | `cargo 1.101.0 (6b5fa4792 2026-12-16)` (exit 0) |

`ffmpeg -version` (exit 0):

```text
ffmpeg version 9.1-full_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers
built with gcc 16.2.0 (Rev6, Built by MSYS2 project)
configuration: --enable-gpl --enable-version3 --enable-static --disable-w32threads --disable-autodetect --enable-cairo --enable-fontconfig --enable-iconv --enable-gnutls --enable-lcms2 --enable-libxml2 --enable-gmp --enable-bzlib --enable-lzma --enable-libsnappy --enable-zlib --enable-libcurl --enable-librabbitmq --enable-librist --enable-libsrt --enable-libssh --enable-libzmq --enable-avisynth --enable-libbluray --enable-libcaca --enable-libdvdnav --enable-libdvdread --enable-sdl2 --enable-vapoursynth --enable-libaribb24 --enable-libaribcaption --enable-libdav1d --enable-libdavs2 --enable-liblcevc-dec --enable-libopenjpeg --enable-libquirc --enable-libuavs3d --enable-libxevd --enable-libzvbi --enable-libastcenc --enable-liboapv --enable-libqrencode --enable-librav1e --enable-libsvtav1 --enable-libvvenc --enable-libwebp --enable-libx264 --enable-libx265 --enable-libxavs2 --enable-libxeve --enable-libxvid --enable-libaom --enable-libjxl --enable-libsvtjpegxs --enable-libvpx --enable-mediafoundation --enable-libass --enable-frei0r --enable-libfreetype --enable-libfribidi --enable-libharfbuzz --enable-liblensfun --enable-libopencolorio --enable-libvidstab --enable-libvmaf --enable-libzimg --enable-amf --enable-cuda-llvm --enable-cuvid --enable-dxva2 --enable-d3d11va --enable-d3d12va --enable-ffnvcodec --enable-libvpl --enable-nvdec --enable-nvenc --enable-vaapi --enable-vulkan --enable-libplacebo --enable-opencl --enable-libcdio --enable-openal --enable-libgme --enable-libmodplug --enable-libopenmpt --enable-libopencore-amrwb --enable-libmp3lame --enable-libshine --enable-libtheora --enable-libtwolame --enable-libvo-amrwbenc --enable-libcodec2 --enable-libilbc --enable-libgsm --enable-liblc3 --enable-libopencore-amrnb --enable-libopus --enable-libspeex --enable-libvorbis --enable-ladspa --enable-libbs2b --enable-libflite --enable-libmysofa --enable-librubberband --enable-libsoxr --enable-chromaprint --enable-whisper
libavutil      61. 19.100
libavcodec     63. 24.100
libavformat    63. 16.100
libavdevice    63.  5.100
libavfilter    12.  8.100
libswscale     10.  5.100
libswresample   7.  6.100

Exiting with exit code 0
```

## Baseline checks

| Command | Result |
|---|---|
| `cargo xtask layers` | **FAIL** (exit 101); build stopped because the MSVC linker `link.exe` is not available. |
| `cargo check --workspace` | **FAIL** (exit 101); build stopped because the MSVC linker `link.exe` is not available. |

Both checks emitted this linker diagnostic:

```text
error: linker `link.exe` not found
  |
  = note: program not found

note: the msvc targets depend on the msvc linker but `link.exe` was not found

note: please ensure that Visual Studio 2017 or later, or Build Tools for Visual Studio were installed with the Visual C++ option

note: VS Code is a different product, and is not sufficient
```

`cargo xtask layers` also reported that it could not compile the build scripts for `serde_json`, `num-traits`, `getrandom`, `zmij`, `crc32fast`, and `serde_core` because of the linker failure.

`cargo check --workspace` also reported that it could not compile the build scripts for `num-traits`, `quote`, `libm`, `getrandom`, `proc-macro2`, `serde_core`, `thiserror`, `serde`, `crc32fast`, and `zerocopy` because of the linker failure.

Warnings:

- Both commands reported five workspace-manifest warnings: unused workspace dependencies `craft-font-catalog`, `craft-theme`, `craft-update`, and `egui_extras`, and unused `workspace.package.repository`.
- `cargo check --workspace` additionally reported that the workspace manifest generated 5 warnings, and that these patched packages were not used in the crate graph: `egui_demo_lib`, `egui_extras`, `egui_inspection`, `egui_system_font_provider`, `hayro`, `hayro-cmap`, `hayro-interpret`, `hayro-postscript`, `krilla`, `vello_common`, and `vello_cpu`.

The checks did not pass; no source or build configuration was changed to work around the missing MSVC linker.
