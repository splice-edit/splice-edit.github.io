use super::*;
use crate::editor::Clip;
use std::{
    ptr::null_mut,
    sync::{Arc, OnceLock, atomic::AtomicU64},
    time::{Duration, Instant},
};
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
static SPARE: Mutex<Option<Vec<u8>>> = Mutex::new(None);
pub fn recycle(old: Frame) {
    if old.pixels.len() <= 1280 * 1280 * 4 {
        *SPARE.lock().unwrap() = Some(old.pixels)
    }
}
static CURRENT: AtomicU64 = AtomicU64::new(0);
static SLOT: Mutex<Option<(u64, Frame, f64)>> = Mutex::new(None);
pub const FRAME: u32 = 0x8002;
pub const END: u32 = 0x8003;
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u8>,
}
impl Frame {
    pub fn thumbnail(&self) -> Self {
        let mut pixels = Vec::with_capacity(72 * 42 * 4);
        for y in 0..42 {
            for x in 0..72 {
                let p = ((y * self.h / 42 * self.w + x * self.w / 72) * 4) as usize;
                pixels.extend_from_slice(&self.pixels[p..p + 4]);
            }
        }
        Self {
            w: 72,
            h: 42,
            pixels,
        }
    }
}
pub fn take() -> Option<(Frame, f64)> {
    SLOT.lock()
        .ok()?
        .take()
        .filter(|p| valid(p.0))
        .map(|(_, a, b)| (a, b))
}
pub fn stop() {
    CURRENT.fetch_add(1, Ordering::Relaxed);
}
pub fn valid(id: u64) -> bool {
    CURRENT.load(Ordering::Relaxed) == id
}
fn sound(mut pipe: std::process::ChildStderr, id: u64, clock: Arc<OnceLock<Instant>>) {
    // Four 25 ms PCM blocks. Headers and samples remain pinned while WinMM owns them.
    unsafe {
        let fmt = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 192000,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut dev = null_mut();
        if waveOutOpen(&mut dev, WAVE_MAPPER, &fmt, 0, 0, 0) != 0 {
            let _ = io::copy(&mut pipe, &mut io::sink());
            return;
        }
        let mut buf = [[0u8; 4800]; 4];
        let mut hdr: [WAVEHDR; 4] = std::mem::zeroed();
        let size = std::mem::size_of::<WAVEHDR>() as u32;
        let mut i = 0;
        while valid(id) {
            let k = i % 4;
            let h = &raw mut hdr[k];
            if i >= 4 {
                while valid(id) && waveOutUnprepareHeader(dev, h, size) != 0 {
                    thread::sleep(Duration::from_millis(3))
                }
                if !valid(id) {
                    break;
                }
            }
            if pipe.read_exact(&mut buf[k]).is_err() {
                break;
            }
            *h = std::mem::zeroed();
            (*h).lpData = buf[k].as_mut_ptr();
            (*h).dwBufferLength = 4800;
            if waveOutPrepareHeader(dev, h, size) != 0 {
                break;
            }
            clock.get_or_init(Instant::now);
            if waveOutWrite(dev, h, size) != 0 {
                break;
            }
            i += 1;
        }
        if valid(id) {
            thread::sleep(Duration::from_millis(100))
        }
        waveOutReset(dev);
        for h in &mut hdr {
            waveOutUnprepareHeader(dev, h, size);
        }
        waveOutClose(dev);
    }
}
pub fn start(hwnd: usize, c: &Clip, playing: bool, muted: bool) {
    let id = CURRENT.fetch_add(1, Ordering::Relaxed) + 1;
    let path = source(&c.meta);
    let audio = playing && !muted && c.meta["audio"] == true;
    let fps = c.fps.clamp(1., 60.);
    let t = c.time.min((c.d - 1. / c.fps).max(0.));
    let end = c.range().1;
    let limit = if playing { 1280. } else { 1920. };
    let factor = (limit / c.w.max(c.h) as f64).min(1.);
    let (mut w, mut h) = (
        (c.w as f64 * factor).round().max(1.) as i32,
        (c.h as f64 * factor).round().max(1.) as i32,
    );
    let mut filter = format!("scale={w}:{h}:flags=bilinear");
    if playing {
        filter.push_str(&format!(",fps={fps}"))
    }
    for _ in 0..c.edit.rot {
        filter.push_str(",transpose=clock");
        std::mem::swap(&mut w, &mut h)
    }
    if c.edit.fx {
        filter.push_str(",hflip")
    }
    if c.edit.fy {
        filter.push_str(",vflip")
    }
    thread::spawn(move || {
        let mut shown = false;
        let result = (|| -> Result<()> {
            if !playing {
                thread::sleep(Duration::from_millis(35))
            }
            if !valid(id) {
                return Ok(());
            }
            let mut job = cmd(engine()?);
            job.args([
                "-nostdin",
                "-nostats",
                "-loglevel",
                "quiet",
                "-ss",
                &format!("{t:.6}"),
                "-threads",
                "2",
                "-filter_threads",
                "1",
            ]);
            if playing {
                job.args(["-t", &format!("{:.6}", (end - t).max(0.001))]);
            }
            job.args([
                "-i", &path, "-map", "0:V:0", "-vf", &filter, "-pix_fmt", "bgra", "-threads", "1",
            ]);
            if !playing {
                job.args(["-frames:v", "1"]);
            }
            job.args(["-f", "rawvideo", "pipe:1"]);
            if audio {
                job.args([
                    "-map", "0:a:0", "-ac", "2", "-ar", "48000", "-f", "s16le", "pipe:2",
                ]);
                job.stderr(Stdio::piped());
            } else {
                job.stderr(Stdio::null());
            }
            let mut child = job.stdout(Stdio::piped()).spawn()?;
            let clock = Arc::new(OnceLock::<Instant>::new());
            let sound_thread = child.stderr.take().map(|pipe| {
                let clock = clock.clone();
                thread::spawn(move || sound(pipe, id, clock))
            });
            let mut stdout = child.stdout.take().unwrap();
            let mut n = 0;
            while valid(id) {
                let mut pixels = SPARE.lock().unwrap().take().unwrap_or_default();
                pixels.resize((w * h * 4) as usize, 0);
                if stdout.read_exact(&mut pixels).is_err() {
                    break;
                }
                let elapsed = n as f64 / fps;
                let start = clock.get_or_init(Instant::now);
                n += 1;
                while valid(id) && start.elapsed().as_secs_f64() < elapsed {
                    thread::sleep(Duration::from_millis(2))
                }
                if !valid(id) {
                    break;
                }
                if playing && n > 1 && start.elapsed().as_secs_f64() > elapsed + 1. / fps {
                    continue;
                }
                let mut slot = SLOT.lock().unwrap();
                if !valid(id) {
                    break;
                }
                *slot = Some((
                    id,
                    Frame { w, h, pixels },
                    if playing { t + elapsed } else { t },
                ));
                shown = true;
                unsafe {
                    PostMessageW(hwnd as _, FRAME, id as usize, 0);
                }
                if !playing {
                    break;
                }
            }
            if !valid(id) {
                let _ = child.kill();
            }
            drop(stdout);
            let _ = child.wait();
            if let Some(j) = sound_thread {
                let _ = j.join();
            }
            Ok(())
        })();
        if valid(id) && (playing || !shown) {
            unsafe {
                PostMessageW(
                    hwnd as _,
                    END,
                    id as usize,
                    (!shown || result.is_err()) as isize,
                );
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Checks a moving preview with a silent audio stream"]
    fn native_playback() -> Result<()> {
        crate::test_engine()?;
        let src = side().with_file_name("preview.mov");
        assert!(
            cmd(engine()?)
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=320x180:r=30",
                    "-f",
                    "lavfi",
                    "-i",
                    "anullsrc=r=48000",
                    "-t",
                    "1",
                    "-c:v",
                    "libx264",
                    "-c:a",
                    "aac"
                ])
                .arg(&src)
                .status()?
                .success()
        );
        let mut c = Clip::new(probe(src.to_str().unwrap())?);
        c.edit.rot = 1;
        start(0, &c, true, false);
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut seen = 0;
        let mut last = 0.;
        while Instant::now() < deadline {
            if let Some((frame, t)) = take() {
                assert_eq!((frame.w, frame.h), (180, 320));
                last = t;
                seen += 1;
                if last > 0.94 {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(8));
        }
        stop();
        thread::sleep(Duration::from_millis(300));
        assert!(seen > 5 && last > 0.8, "{seen} frames, last {last}");
        fs::remove_file(src)?;
        Ok(())
    }
}
