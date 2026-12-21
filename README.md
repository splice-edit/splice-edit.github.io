# Splice

[Website](https://splice-edit.github.io/) | [Download for Windows x64](https://github.com/splice-edit/splice-edit.github.io/releases/latest/download/Splice.exe) | [Release notes](https://github.com/splice-edit/splice-edit.github.io/releases/latest)

Splice is a portable video editor for Windows x64. Trim multiple ranges, crop, rotate, flip, and join clips in a single MP4 export.

Save Splice.exe in a writable folder. The app downloads FFmpeg on first launch if needed. Keep the ffmpeg_lib folder alongside the executable when moving Splice.

## Build

Use Rust with the MSVC toolchain and Windows SDK. Run the following from PowerShell.

    cargo build --release
    .\target\release\Splice.exe

Splice downloads FFmpeg on first use if needed. See docs/TESTING.md for validation and docs/ARCHITECTURE.md for the release process.

Open index.html for an offline preview of the website. GitHub Pages publishes the repository root from main.

## Release 0.5.6

SHA-256 for Splice.exe

    CEA8561D93AD49C72207B45967E26EFE43FB7FBAF9EB17409E14072FAA923E25

## Credits

[Inter](INTER-LICENSE.txt) and [Lucide](LUCIDE-LICENSE.txt) are distributed under their respective licenses.
