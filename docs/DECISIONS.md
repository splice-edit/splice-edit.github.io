# DECISIONS
## D-001 Portable runtime
The user prefers an immediate download when FFmpeg must live beside the GUI. Fetch the Windows x64 imageio-ffmpeg binary on first launch. Subsequent offline launches reuse ffmpeg_lib/ffmpeg.exe. The update action follows the package release channel. Keep a manual local replacement option.
## D-002 One engine
Use FFmpeg for inspection, native preview and export to avoid a second binary. Metadata comes from diagnostic output, so changes in FFmpeg formatting can require parser adjustments.
## D-003 Native runtime and update preferences
Use Win32, GDI and WinMM to avoid the memory cost and profile directory of a browser runtime. Keep the portable folder limited to Splice-Edit-v<version>.exe and ffmpeg_lib. Install missing FFmpeg on first use. Existing engines get no startup check unless the user opts in under Settings > Updates. Store opt-in as ffmpeg_lib/auto-update.enabled. About shows the installed version and offers a manual check before installation.
## D-004 Single export command
Keep codec selection out of the interface. Copy compatible unedited streams, retry with H.264/AAC if remuxing fails, and encode edited or joined media. Keep ranges in source order, with transforms shared by all ranges of a clip.


## D-005 Public distribution
Keep the Rust source and website on main in splice-edit/splice-edit.github.io. Publish Splice-Edit-v<version>.exe as a GitHub Release asset in the same repository. Keep local settings, FFmpeg and build caches out of Git.
