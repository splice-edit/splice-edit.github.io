use super::*;
pub(super) fn engine() -> Result<PathBuf> {
    let p = side();
    if !p.is_file() {
        return Err("Download FFmpeg or select a local build first.".into());
    }
    Ok(p)
}
pub(super) fn download() -> Result<()> {
    install_release(None)
}
pub(super) fn install_release(expected: Option<&str>) -> Result<()> {
    let dst = side();
    let dir = dst.parent().unwrap();
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("download-{}", std::process::id()));
    fs::create_dir(&tmp)?;
    let result = install(&tmp, &dst, expected);
    for name in ["engine.zip", "ffmpeg.exe"] {
        let _ = fs::remove_file(tmp.join(name));
    }
    let _ = fs::remove_dir(tmp);
    result
}
pub(super) fn version(p: &Path) -> Result<String> {
    let out = cmd(p).arg("-version").output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let raw = text
        .strip_prefix("ffmpeg version ")
        .and_then(|s| s.split_whitespace().next())
        .ok_or("Could not identify this FFmpeg build.")?;
    Ok(raw.to_string())
}
fn numeric(raw: &str) -> Result<[u32; 3]> {
    let value = raw
        .trim_start_matches(['n', 'v'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    let mut parts = [0; 3];
    if !value.contains('.') {
        return Err("Custom build detected. Automatic version comparison is unavailable.".into());
    }
    for (i, num) in value.split('.').take(3).enumerate() {
        parts[i] = num
            .parse()
            .map_err(|_| "Unable to compare this build's version.")?;
    }
    Ok(parts)
}
fn curl(url: &str) -> Command {
    let mut c = cmd("curl.exe");
    c.args([
        "-q",
        "-fsS",
        "--connect-timeout",
        "10",
        "--max-time",
        "25",
        url,
    ]);
    c
}
pub(super) fn check() -> Result<V> {
    let installed = version(&engine()?)?;
    let file = release()?;
    // The package version differs from the FFmpeg version. Only request the ZIP directory.
    let tail = curl(file["url"].as_str().unwrap())
        .args(["--range", "-8192", "--max-filesize", "16384"])
        .output()?;
    if !tail.status.success() {
        return Err("Cannot read version metadata. Check your connection and retry.".into());
    }
    let bytes = String::from_utf8_lossy(&tail.stdout);
    let latest = bytes
        .split("imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v")
        .nth(1)
        .and_then(|s| s.split_once(".exe"))
        .map(|p| p.0)
        .ok_or("The publisher did not include a recognizable FFmpeg version.")?;
    let current = numeric(&installed)?;
    let available = numeric(latest)?;
    Ok(
        json!({"installed":installed,"latest":latest,"newer":available>current,"ahead":current>available}),
    )
}
fn release() -> Result<V> {
    let index = curl("https://pypi.org/pypi/imageio-ffmpeg/json").output()?;
    if !index.status.success() {
        return Err(String::from_utf8_lossy(&index.stderr).into_owned().into());
    }
    let meta: V = serde_json::from_slice(&index.stdout)?;
    let file = meta["urls"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|x| {
                x["filename"]
                    .as_str()
                    .unwrap_or("")
                    .ends_with("win_amd64.whl")
            })
        })
        .ok_or("No Windows x64 build available")?;
    let url = file["url"].as_str().ok_or("Missing URL")?;
    if !url.starts_with("https://files.pythonhosted.org/") {
        return Err("Unexpected download host".into());
    }
    Ok(file.clone())
}
fn install(dir: &Path, dst: &Path, expected: Option<&str>) -> Result<()> {
    let file = release()?;
    let url = file["url"].as_str().unwrap();
    let out = curl(url)
        .args(["--max-time", "180", "--retry", "2"])
        .current_dir(dir)
        .args(["-o", "engine.zip"])
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    let out=cmd("powershell.exe").current_dir(dir).env("EXPECTED",file["digests"]["sha256"].as_str().ok_or("Missing checksum")?).args(["-NoProfile","-NonInteractive","-Command",r#"
 $ErrorActionPreference='Stop'
  $sha=[Security.Cryptography.SHA256]::Create(); $stream=[IO.File]::OpenRead([IO.Path]::GetFullPath("engine.zip")); try {$hash=[BitConverter]::ToString($sha.ComputeHash($stream)).Replace("-","")} finally {$stream.Dispose();$sha.Dispose()}; if($hash -ne $env:EXPECTED){throw 'Checksum mismatch'}
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $z=[IO.Compression.ZipFile]::OpenRead((Resolve-Path engine.zip).Path)
 try {
 $e=$z.Entries | Where-Object {$_.FullName -like 'imageio_ffmpeg/binaries/ffmpeg*.exe'} | Select-Object -First 1
 [IO.Compression.ZipFileExtensions]::ExtractToFile($e,(Join-Path $PWD 'ffmpeg.exe'))
 } finally {$z.Dispose()}
 "#]).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    let p = dir.join("ffmpeg.exe");
    let new = version(&p)?;
    if let Some(target) = expected {
        if numeric(&new)? != numeric(target)? || numeric(&new)? <= numeric(&version(dst)?)? {
            return Err("Release changed. Check for updates again.".into());
        }
        fs::rename(p, dst)?;
    } else {
        // A first-run download must never overwrite a concurrently installed engine.
        if dst.exists() {
            return Err("FFmpeg already installed.".into());
        }
        fs::rename(p, dst)?;
    }
    Ok(())
}
