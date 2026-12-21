#![windows_subsystem = "windows"]

use app::EventLoopProxy;
use serde_json::{Value as V, json};
use std::{
    fs::{self},
    io::{self, BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
mod editor;
mod icons;
mod paint;
mod preview;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
static FILES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CANCEL: AtomicBool = AtomicBool::new(false);
fn cmd(p: impl AsRef<Path>) -> Command {
    let mut c = Command::new(p.as_ref());
    c.env_remove("PSModulePath");
    c.creation_flags(0x08000000);
    c
}
fn side() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name("ffmpeg_lib")
        .join("ffmpeg.exe")
}
mod engine;
use engine::{download, engine};
mod app;
fn main() {
    app::start()
}
fn probe(path: &str) -> Result<V> {
    let out = cmd(engine()?)
        .args([
            "-hide_banner",
            "-i",
            path,
            "-map",
            "0:V:0",
            "-frames:v",
            "1",
            "-f",
            "null",
            "-",
        ])
        .output()?;
    let log = String::from_utf8_lossy(&out.stderr);
    let info = log.split("Stream mapping").next().unwrap();
    let v = info
        .lines()
        .find(|s| s.contains("Video:") && !s.contains("attached pic"))
        .ok_or("No video stream")?;
    let (mut w, mut h) = v
        .split_whitespace()
        .find_map(|s| {
            let (a, b) = s.trim_end_matches(',').split_once('x')?;
            Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))
        })
        .ok_or("Unknown resolution")?;
    if info
        .lines()
        .any(|s| s.contains("rotation of") && s.contains("90.00"))
    {
        std::mem::swap(&mut w, &mut h)
    }
    let fps = v
        .split(" fps")
        .next()
        .and_then(|s| s.split_whitespace().last()?.parse::<f64>().ok())
        .unwrap_or(30.);
    let d = info
        .split("Duration: ")
        .nth(1)
        .ok_or("Unknown duration")?
        .split(',')
        .next()
        .unwrap()
        .split(':')
        .try_fold(0., |a, s| s.parse::<f64>().map(|n| a * 60. + n))?;
    if !d.is_finite() || d <= 0. || !out.status.success() || w == 0 || h == 0 {
        return Err("Cannot decode clip".into());
    }
    let copyable = ["Video: h264", "Video: hevc", "Video: av1", "Video: mpeg4"]
        .iter()
        .any(|k| v.contains(k))
        && info
            .lines()
            .find(|s| s.contains("Audio:"))
            .is_none_or(|s| s.contains("Audio: aac") || s.contains("Audio: mp3"));
    let mut files = FILES.lock().unwrap();
    let id = files.len();
    files.push(path.into());
    Ok(
        json!({"id":id,"copyable":copyable,"name":Path::new(path).file_name().unwrap().to_string_lossy(),"w":w,"h":h,"fps":fps,"d":d,"audio":info.contains("Audio:")}),
    )
}
fn source(c: &V) -> String {
    FILES.lock().unwrap()[c["id"].as_u64().unwrap() as usize].clone()
}
fn send(tx: &EventLoopProxy<V>, v: V) {
    let _ = tx.send(v);
}
// Both files share a directory. Never request MOVEFILE_REPLACE_EXISTING,
// even if another writer claims the name while FFmpeg is running.
fn publish_export(tmp: &Path, dest: &str) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    if unsafe {
        MoveFileExW(
            app::wide(&tmp.to_string_lossy()).as_ptr(),
            app::wide(dest).as_ptr(),
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn export(clips: &[V], dest: &str, tx: Option<&EventLoopProxy<V>>) -> Result<()> {
    if Path::new(dest).exists() {
        return Err("Choose a new filename to protect existing files.".into());
    }
    let mut c = cmd(engine()?);
    c.args(["-n", "-loglevel", "error", "-progress", "pipe:2"]);
    let mut copying = false;
    let mut graph = String::new();
    let mut pads = String::new();
    let mut total = 0.;
    let max = |key: &str| {
        clips
            .iter()
            .map(|v| v[key].as_u64().unwrap())
            .max()
            .unwrap()
            .next_multiple_of(2)
    };
    let (w, h) = (max("ow"), max("oh"));
    let fps = clips
        .iter()
        .map(|v| v["fps"].as_f64().unwrap())
        .fold(1., f64::max);
    let join = clips.len() > 1;
    let same_source = clips.iter().all(|v| v["id"] == clips[0]["id"]);
    let audio = clips.iter().any(|v| v["audio"] == true);
    for (i, v) in clips.iter().enumerate() {
        let a = v["a"].as_f64().unwrap();
        let b = v["b"].as_f64().unwrap();
        let t = b - a;
        total += t;
        if a > 0. {
            c.arg("-ss").arg(a.to_string());
        }
        if b != v["d"].as_f64().unwrap() || a > 0. {
            c.arg("-t").arg(t.to_string());
        }
        if join {
            c.args(["-threads", if clips.len() > 3 { "1" } else { "2" }]);
        }
        c.arg("-i").arg(source(v));
        let mut filters = vec![];
        if v["crop"] == true {
            filters.push(format!(
                "crop={}:{}:{}:{}:exact=1",
                v["cw"], v["ch"], v["x"], v["y"]
            ))
        }
        for _ in 0..v["r"].as_u64().unwrap() {
            filters.push("transpose=clock".into())
        }
        for k in ["hflip", "vflip"] {
            if v[k] == true {
                filters.push(k.into())
            }
        }
        if join {
            if same_source && v["ow"] == w && v["oh"] == h {
                filters.push("setsar=1,format=yuv420p,setpts=PTS-STARTPTS".into());
            } else {
                filters.push(format!("scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p,setpts=PTS-STARTPTS"));
            }
            graph += &format!("[{i}:V:0]{}[v{i}];", filters.join(","));
            pads += &format!("[v{i}]");
            if audio {
                let src = if v["audio"] == true {
                    format!("[{i}:a:0]aresample=48000,aformat=channel_layouts=stereo,apad")
                } else {
                    "anullsrc=r=48000:cl=stereo".into()
                };
                graph += &format!("{src},atrim=duration={t},asetpts=PTS-STARTPTS[a{i}];");
                pads += &format!("[a{i}]");
            }
        } else {
            c.args(["-map", "0:V:0", "-map", "0:a:0?"]);
            if filters.is_empty()
                && a == 0.
                && b == v["d"].as_f64().unwrap()
                && v["copyable"] != false
            {
                copying = true;
                c.args(["-c", "copy"]);
            } else {
                filters.push("pad=ceil(iw/2)*2:ceil(ih/2)*2".into());
                c.arg("-vf").arg(filters.join(","));
                encode(&mut c);
            }
        }
    }
    if join {
        graph += &format!(
            "{pads}concat=n={}:v=1:a={}[video]{}",
            clips.len(),
            audio as u8,
            if audio { "[audio]" } else { "" }
        );
        c.args(["-filter_complex", &graph, "-map", "[video]"]);
        if audio {
            c.args(["-map", "[audio]"]);
        }
        encode(&mut c);
    }
    let tmp = Path::new(dest).with_extension(format!("{}.part.mp4", std::process::id()));
    if tmp.exists() {
        return Err("Temporary export already exists".into());
    }
    let mut child = c.arg(&tmp).stderr(Stdio::piped()).spawn()?;
    let err = child.stderr.take().unwrap();
    let reader = thread::spawn({
        let tx = tx.cloned();
        move || {
            let mut log = String::new();
            for line in BufReader::new(err).lines().map_while(|l| l.ok()) {
                if let (Some(tx), Some(n)) = (tx.as_ref(), line.strip_prefix("out_time_us=")) {
                    send(
                        &tx,
                        json!({"progress":n.parse::<f64>().unwrap_or_default()/1e6/total}),
                    )
                } else if !line.contains('=') && log.len() < 1200 {
                    log += &line;
                    log.push('\n')
                }
            }
            log
        }
    });
    loop {
        if CANCEL.load(Ordering::Relaxed) {
            let _ = child.kill();
        }
        if let Some(status) = child.try_wait()? {
            let log = reader.join().unwrap_or_default();
            if !status.success() || CANCEL.load(Ordering::Relaxed) {
                let _ = fs::remove_file(tmp);
                if copying && !CANCEL.load(Ordering::Relaxed) {
                    let mut retry = clips[0].clone();
                    retry["copyable"] = json!(false);
                    return export(&[retry], dest, tx);
                }
                return Err(if CANCEL.load(Ordering::Relaxed) {
                    "Cancelled".into()
                } else {
                    format!("Export failed. {log}").into()
                });
            }
            let result = publish_export(&tmp, dest);
            if result.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            return result.map_err(Into::into);
        }
        thread::sleep(std::time::Duration::from_millis(100))
    }
}
fn encode(c: &mut Command) {
    c.args([
        "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a",
        "aac", "-b:a", "192k",
    ]);
}
#[test]
#[ignore = "Downloads FFmpeg and runs generated media through the release engine"]
fn media_roundtrip() -> Result<()> {
    test_engine()?;
    let mut clips = vec![];
    for (i, size) in ["320x240", "240x320"].iter().enumerate() {
        let path = side().with_file_name(format!("test{i}.mp4"));
        let mut proc = cmd(engine()?);
        proc.args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc2=s={size}:r={}", if i == 0 { 24 } else { 30 }),
        ]);
        if i == 0 {
            proc.args(["-f", "lavfi", "-i", "sine"]);
        }
        assert!(
            proc.args(["-t", "1", "-loglevel", "error"])
                .arg(&path)
                .status()?
                .success()
        );
        let mut v = probe(path.to_str().unwrap())?;
        for(k,val) in json!({"a":0.1,"b":0.9,"crop":true,"cw":200,"ch":160,"x":6,"y":12,"r":1,"hflip":true,"ow":160,"oh":200}).as_object().unwrap(){v[k]=val.clone();}
        clips.push(v);
    }
    for n in 1..=2 {
        let out = side().with_file_name(format!("out-{n}.mp4"));
        export(&clips[..n], out.to_str().unwrap(), None)?;
        let v = probe(out.to_str().unwrap())?;
        assert_eq!(v["w"], 160);
        assert_eq!(v["h"], 200);
        assert_eq!(v["audio"], true);
        assert!((v["d"].as_f64().unwrap() - 0.8 * n as f64).abs() < 0.12);
        fs::remove_file(out)?;
    }
    for v in &mut clips {
        v["crop"] = json!(false);
        v["a"] = json!(0);
        v["b"] = v["d"].clone();
        v["r"] = json!(0);
        v["hflip"] = json!(false);
        v["ow"] = v["w"].clone();
        v["oh"] = v["h"].clone();
    }
    for n in 1..=2 {
        let out = side().with_file_name(format!("plain-{n}.mp4"));
        export(&clips[..n], out.to_str().unwrap(), None)?;
        let result = probe(out.to_str().unwrap())?;
        assert_eq!(result["w"], 320);
        assert_eq!(result["h"], if n == 1 { 240 } else { 320 });
        assert_eq!(result["fps"].as_f64(), Some(if n == 1 { 24. } else { 30. }));
        fs::remove_file(out)?;
    }
    for v in clips {
        fs::remove_file(source(&v))?;
    }
    Ok(())
}

// Query just the neighborhood of a handle. Integer PTS avoids accumulating
// rounding errors on fractional frame rates and supports variable frame rates.
fn frame_times(path: &str, center: f64, radius: f64) -> Result<Vec<f64>> {
    let start = (center - radius).max(0.);
    let output = cmd(engine()?)
        .args([
            "-hide_banner",
            "-nostats",
            "-copyts",
            "-start_at_zero",
            "-ss",
            &format!("{start:.6}"),
            "-t",
            &format!("{:.6}", radius * 2.),
            "-threads",
            "1",
            "-i",
            path,
            "-map",
            "0:V:0",
            "-an",
            "-vf",
            "showinfo=checksum=0",
            "-f",
            "null",
            "-",
        ])
        .output()?;
    if !output.status.success() {
        return Err("Unable to inspect frame times.".into());
    }
    let mut times = Vec::new();
    let mut scale = 0.;
    for line in String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|s| s.contains("Parsed_showinfo"))
    {
        if let Some((_, raw)) = line.split_once("config in time_base: ") {
            if let Some((a, b)) = raw.split(',').next().unwrap().split_once('/') {
                scale = a.parse::<f64>()? / b.parse::<f64>()?;
            }
        } else if let Some((_, raw)) = line.split_once(" pts:") {
            if let Some(pts) = raw
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok())
            {
                let t = pts * scale;
                if scale > 0. && t >= 0. && t.is_finite() {
                    times.push(t);
                }
            }
        }
    }
    Ok(times)
}

#[test]
#[ignore = "Generates a 91 second fixture and verifies the three kept intervals"]
fn three_ranges() -> Result<()> {
    test_engine()?;
    let path = side().with_file_name("fixture-91.mp4");
    let out = side().with_file_name("joined-30.mp4");
    let status=cmd(engine()?).args(["-y","-loglevel","error","-f","lavfi","-i","color=red:size=160x90:rate=30:duration=91","-f","lavfi","-i","sine=duration=91","-vf","drawbox=c=green:t=fill:enable='between(t,30,39.999)',drawbox=c=blue:t=fill:enable='between(t,80,89.999)'","-preset","ultrafast","-c:v","libx264","-c:a","aac"]).arg(&path).status()?;
    assert!(status.success());
    let src = path.to_str().unwrap();
    let times = frame_times(src, 30., 0.5)?;
    assert!(times.iter().any(|t| (*t - 30. - 1. / 30.).abs() < 1e-7));
    let mut clip = probe(src)?;
    for (k, v) in json!({"ow":160,"oh":90,"r":0}).as_object().unwrap() {
        clip[k] = v.clone();
    }
    let list = [0, 30, 80].map(|t| {
        let mut v = clip.clone();
        v["a"] = json!(t);
        v["b"] = json!(t + 10);
        v
    });
    export(&list, out.to_str().unwrap(), None)?;
    let result = probe(out.to_str().unwrap())?;
    assert!((result["d"].as_f64().unwrap() - 30.).abs() < 0.04);
    let pixels = cmd(engine()?)
        .args(["-loglevel", "error", "-i"])
        .arg(&out)
        .args([
            "-vf",
            "scale=1:1",
            "-pix_fmt",
            "rgb24",
            "-fps_mode",
            "passthrough",
            "-f",
            "rawvideo",
            "-",
        ])
        .output()?
        .stdout;
    assert_eq!(pixels.len(), 900 * 3);
    for (i, p) in pixels.chunks_exact(3).enumerate() {
        assert_eq!(p[i / 300], *p.iter().max().unwrap(), "frame {i}");
    }
    let pcm = cmd(engine()?)
        .args(["-loglevel", "error", "-i"])
        .arg(&out)
        .args(["-vn", "-ac", "1", "-ar", "48000", "-f", "s16le", "-"])
        .output()?
        .stdout;
    assert!((pcm.len() as f64 / 96000. - 30.).abs() < 0.04);
    fs::remove_file(path)?;
    fs::remove_file(out)?;
    Ok(())
}

#[cfg(test)]
fn test_engine() -> Result<()> {
    if !side().exists() {
        let local = Path::new("dist/ffmpeg_lib/ffmpeg.exe");
        if local.is_file() {
            fs::create_dir_all(side().parent().unwrap())?;
            fs::hard_link(local, side())?;
        } else {
            download()?
        }
    }
    Ok(())
}
#[test]
#[ignore = "Exercises actual Windows media conversion"]
fn convert_formats() -> Result<()> {
    test_engine()?;
    for (ext, codec, sound) in [
        ("flv", "flv", "mp3"),
        ("avi", "mpeg4", "pcm_s16le"),
        ("mov", "libx264", "aac"),
        ("mkv", "ffv1", "flac"),
        ("webm", "libvpx", "libopus"),
    ] {
        let file = side().with_file_name(format!("input.{ext}"));
        let dest = side().with_file_name(format!("converted-{ext}.mp4"));
        assert!(
            cmd(engine()?)
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=160x90:rate=24",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine",
                    "-t",
                    "1",
                    "-c:v",
                    codec,
                    "-c:a",
                    sound
                ])
                .arg(&file)
                .status()?
                .success(),
            "{ext}"
        );
        let clip = editor::Clip::new(probe(file.to_str().unwrap())?);
        export(&clip.output(), dest.to_str().unwrap(), None)?;
        let data = probe(dest.to_str().unwrap())?;
        assert_eq!(data["audio"], true, "{ext}");
        assert_eq!(data["w"], 160);
        assert!(
            cmd(engine()?)
                .args(["-v", "error", "-xerror", "-i"])
                .arg(&dest)
                .args(["-f", "null", "-"])
                .status()?
                .success(),
            "{ext}"
        );
        fs::remove_file(file)?;
        fs::remove_file(dest)?;
    }
    Ok(())
}
