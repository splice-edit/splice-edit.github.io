# Architecture
src/app.rs owns Win32 messages, dialogs, native actions and worker results. Both Open folder controls use SHOpenFolderAndSelectItems with the full export path. src/editor.rs owns source-space edits, sorted ranges, history and the timeline viewport. src/paint.rs uses a reusable GDI back buffer and Windows GDI+ for antialiased curves and polygons. Settings stores the accent name or #RRGGBB code, text size adjustment, theme and optional quiet export flag in ffmpeg_lib/appearance.txt. Auto follows AppsUseLightTheme at startup and on Windows settings or theme notifications. Existing two-field preferences retain Dark. The UI embeds hinted Inter 4.1 Regular and SemiBold subsets from rsms/inter v4.1 extras/ttf under the private names Splice Text and Splice Strong. FontTools retained Latin characters and UI punctuation. The OFL is available in About. GDI uses ClearType and system DPI awareness. Changes rebuild the cached fonts and tinted icon atlas. src/icons.rs loads 37 Lucide 1.94.0 masks from lucide.bin in enum order, each 20 by 20 pixels with 4-bit coverage, low nibble first. About exposes LUCIDE-LICENSE. build.rs invokes the Windows SDK resource compiler for the icon and file metadata derived from the Cargo package version.
src/preview.rs decodes FFmpeg BGRA frames and PCM audio through pipes. WinMM buffers audio. A generation counter discards stale preview work. src/main.rs probes files, obtains frame timestamps and exports MP4 using the edit list. MoveFileExW publishes the completed file without replacement. src/engine.rs compares installed and published FFmpeg versions using PyPI metadata and the Windows wheel directory, then verifies the downloaded archive before replacement.







## Website and releases
The Pages workflow deploys static assets from main on pushes and release publication or edits. Both download buttons use the latest stable asset URL rendered into index.html. Attach the tested Windows x64 binary as Splice-Edit-v<version>.exe to each stable version tag on main and mark the release as latest. The workflow reads the latest stable release with its GitHub token and renders version and size into the deployed HTML. Local previews use generic labels. Rerun the workflow after replacing an asset without publishing a release. Verify the download and update the version and SHA-256 in README.md.

## Website analytics
On splice-edit.github.io only, analytics.js loads GA4 after opt-in. The footer reopens preferences. The download_click event records button location and release version. Use the GitHub release asset download_count for downloads. The Windows app has no analytics integration.
