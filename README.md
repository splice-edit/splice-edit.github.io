# Splice Edit

[Website](https://splice-edit.github.io/) | [Download for Windows x64](https://splice-edit.github.io/#download) | [Release notes](https://github.com/splice-edit/splice-edit.github.io/releases/latest)

Splice Edit is a portable video editor for Windows x64. Trim multiple ranges, crop, rotate, flip, and join clips in a single MP4 export.

Save Splice-Edit-v1.0.0.exe in a writable folder. The app downloads FFmpeg on first launch if needed. Keep the ffmpeg_lib folder alongside the executable when moving Splice Edit.

## Build

Use Rust with the MSVC toolchain and Windows SDK. Run the following from PowerShell.

    cargo build --release
    .\target\release\Splice-Edit.exe

Splice Edit downloads FFmpeg on first use if needed. See docs/TESTING.md for validation and docs/ARCHITECTURE.md for the release process.

Open index.html for an offline preview of the website. GitHub Pages renders the latest stable release details during deployment.

## Release 1.0.0

SHA-256 for Splice-Edit-v1.0.0.exe

    EFA5FAAC4A1FFB300BCFE237C389383F085786238784FF2CD7F4583C246ACC8F

## Credits

[Inter](INTER-LICENSE.txt) and [Lucide](LUCIDE-LICENSE.txt) are distributed under their respective licenses.
