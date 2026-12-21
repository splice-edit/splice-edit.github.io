# Context
Splice Edit is a portable Rust video editor for Windows x64. The dist directory contains Splice-Edit-v<version>.exe and ffmpeg_lib. Keep the previous Python project read-only. Prioritize executable size, resource use, performance and direct visual editing. Use native Windows rendering. PowerShell and curl are needed by the downloader. FFmpeg is the only media engine.
One Export MP4 command covers unchanged conversion, cropping, rotation, flipping and ordered ranges across multiple clips. Input support depends on the codecs and containers understood by FFmpeg.
