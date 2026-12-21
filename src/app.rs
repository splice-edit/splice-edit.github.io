use super::*;
fn run(v: V, tx: &EventLoopProxy<V>) -> Result<V> {
    let pref = side().with_file_name("auto-update.enabled");
    let mut notice = None::<String>;
    match v["op"].as_str().unwrap_or("") {
        "drop" => {
            for p in v["paths"].as_array().unwrap() {
                send(tx, json!({"clip":probe(p.as_str().unwrap())?}));
            }
        }
        "open" => {
            for path in dialog("open", None)? {
                send(tx, json!({"clip":probe(&path)?}))
            }
        }
        "save" => {
            let clips = v["clips"].as_array().unwrap();
            let first = clips.first().ok_or("No video to export.")?;
            let suggested = edited_path(Path::new(&source(first)))?;
            if let Some(dest) = dialog("save", Some(&suggested))?.first() {
                export(clips, dest, Some(tx))?;
                return Ok(json!({"exported":dest}));
            }
        }
        "update" => {
            if let Some(p) = dialog("update", None)?.first() {
                let out = cmd(p).arg("-version").output()?;
                if !out.stdout.starts_with(b"ffmpeg version") {
                    return Err("Invalid FFmpeg".into());
                }
                let dst = side();
                fs::create_dir_all(dst.parent().unwrap())?;
                let tmp = dst.with_extension("new");
                fs::copy(p, &tmp)?;
                fs::rename(tmp, dst)?;
            }
        }
        "preference" => {
            if v["enabled"] == true {
                fs::create_dir_all(pref.parent().unwrap())?;
                fs::write(
                    &pref,
                    b"Check and install newer FFmpeg releases on startup.",
                )?;
            } else if pref.is_file() {
                fs::remove_file(&pref)?;
            }
            return Ok(json!({"auto":pref.is_file()}));
        }
        "about" => {
            return Ok(
                json!({"auto":pref.is_file(),"installed":engine::version(&side()).unwrap_or_default(),"appVersion":env!("CARGO_PKG_VERSION")}),
            );
        }
        "check" => return engine::check(),
        "install" => engine::install_release(Some(
            v["version"].as_str().ok_or("Check for updates first.")?,
        ))?,
        "download" if !side().exists() => download()?,
        "init" => {
            if !side().is_file() {
                download()?
            } else if pref.is_file() {
                let result = engine::check().and_then(|info| {
                    if info["newer"] == true {
                        let latest = info["latest"].as_str().ok_or("Missing release version")?;
                        engine::install_release(Some(latest))?;
                        notice = Some(format!("Updated FFmpeg to {latest}"));
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    notice = Some(format!("Using installed FFmpeg. Update unavailable • {e}"))
                }
            }
            for p in std::env::args_os()
                .skip(1)
                .map(PathBuf::from)
                .filter(|p| p.is_file())
            {
                send(tx, json!({"clip":probe(&p.to_string_lossy())?}));
            }
        }
        "timestamps" => {
            let center = v["time"].as_f64().ok_or("Missing time")?;
            let radius = v["radius"].as_f64().unwrap_or(0.5).clamp(0.1, 8.);
            let times = frame_times(&source(&v), center, radius)?;
            return Ok(json!({"times":times,"seq":v["seq"]}));
        }
        _ => {}
    }
    Ok(
        json!({"mode":if side().is_file(){"Ready"}else{"Missing"},"message":notice,"auto":pref.is_file()}),
    )
}

use crate::editor::{Clip, Rect, fmt, parse_time, r};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    sync::atomic::AtomicUsize,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use windows_sys::core::w;
static WINDOW: AtomicUsize = AtomicUsize::new(0);
const RESULT: u32 = WM_APP + 1;
static EVENTS: Mutex<std::collections::VecDeque<V>> = Mutex::new(std::collections::VecDeque::new());
#[derive(Clone, Copy)]
pub struct EventLoopProxy<T>(usize, std::marker::PhantomData<T>);
impl EventLoopProxy<V> {
    pub fn send(&self, v: V) -> bool {
        EVENTS.lock().unwrap().push_back(v);
        unsafe { PostMessageW(self.0 as _, RESULT, 0, 0) != 0 }
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn reveal_export(path: &str) -> bool {
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
    };
    unsafe {
        if CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return false;
        }
        let item = ILCreateFromPathW(wide(path).as_ptr());
        let shown = if item.is_null() {
            false
        } else {
            // With zero child IDs, the shell selects the absolute item in its parent.
            let result = SHOpenFolderAndSelectItems(item, 0, null(), 0);
            ILFree(item);
            result >= 0
        };
        CoUninitialize();
        shown
    }
}
fn edited_path(input: &Path) -> Result<PathBuf> {
    let mut name = input
        .file_stem()
        .ok_or("Missing video filename.")?
        .to_owned();
    name.push("_edited");
    let mut path = input.with_file_name(&name);
    path.as_mut_os_string().push(".mp4");
    let mut number = 2u64;
    while path.try_exists()? {
        path = input.with_file_name(&name);
        path.as_mut_os_string().push(format!("_{number}.mp4"));
        number += 1;
    }
    Ok(path)
}

fn dialog(mode: &str, suggested: Option<&Path>) -> Result<Vec<String>> {
    let save = mode == "save";
    let filter = wide(match mode {
        "save" => "MP4 video\0*.mp4\0",
        "update" => "Trusted FFmpeg build\0*.exe\0",
        _ => {
            "Videos\0*.mp4;*.mov;*.mkv;*.avi;*.flv;*.webm;*.wmv;*.m4v;*.mpeg;*.mpg;*.ts;*.mts;*.m2ts;*.vob;*.ogv;*.3gp;*.asf;*.mxf;*.f4v;*.divx;*.rmvb;*.m2v;*.hevc;*.h264;*.y4m;*.gif\0All files\0*.*\0"
        }
    });
    let mut data = vec![0u16; 65536];
    if let Some(path) = suggested {
        // A full path in lpstrFile sets both the starting folder and the name.
        let initial = wide(&path.to_string_lossy());
        data[..initial.len()].copy_from_slice(&initial);
    }
    unsafe {
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        o.lStructSize = std::mem::size_of_val(&o) as u32;
        o.hwndOwner = WINDOW.load(Ordering::Relaxed) as _;
        o.lpstrFilter = filter.as_ptr();
        o.lpstrFile = data.as_mut_ptr();
        o.nMaxFile = data.len() as u32;
        o.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        let ok = if save {
            o.lpstrDefExt = w!("mp4");
            GetSaveFileNameW(&mut o)
        } else {
            o.Flags |= OFN_FILEMUSTEXIST;
            if mode == "open" {
                o.Flags |= OFN_ALLOWMULTISELECT
            }
            GetOpenFileNameW(&mut o)
        };
        if ok == 0 {
            let err = CommDlgExtendedError();
            if err != 0 {
                return Err(format!("File dialog failed ({err})").into());
            }
            return Ok(vec![]);
        }
    }
    let list: Vec<String> = data
        .split(|n| *n == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    if save {
        let mut p = PathBuf::from(&list[0]);
        p.set_extension("mp4");
        return Ok(vec![p.to_string_lossy().into()]);
    }
    if list.len() < 2 {
        return Ok(list);
    }
    Ok(list[1..]
        .iter()
        .map(|name| {
            Path::new(&list[0])
                .join(name)
                .to_string_lossy()
                .into_owned()
        })
        .collect())
}
pub type Action = (&'static str, usize);
pub struct Drag {
    kind: Action,
    x: i32,
    y: i32,
    old: Rect,
    center: (f64, f64),
    origin: f64,
}
pub fn parse_hex(text: &str) -> Option<u32> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}
fn copy_color(hwnd: HWND, color: u32) {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        let text = wide(&format!("#{color:06X}"));
        let data = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        if data.is_null() {
            return;
        }
        let dest = GlobalLock(data) as *mut u16;
        if !dest.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), dest, text.len());
            GlobalUnlock(data);
            if OpenClipboard(hwnd) != 0 {
                let ok = EmptyClipboard() != 0 && !SetClipboardData(13, data).is_null();
                CloseClipboard();
                if ok {
                    return;
                }
            }
        }
        windows_sys::Win32::Foundation::GlobalFree(data);
    }
}
fn paste_color(hwnd: HWND) -> Option<u32> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let data = GetClipboardData(13); // CF_UNICODETEXT
        let mut result = None;
        if !data.is_null() {
            let len = (GlobalSize(data) / 2).min(32);
            let ptr = GlobalLock(data) as *const u16;
            if !ptr.is_null() {
                let chars = std::slice::from_raw_parts(ptr, len);
                if let Some(end) = chars.iter().position(|v| *v == 0) {
                    result = parse_hex(&String::from_utf16_lossy(&chars[..end]));
                }
                GlobalUnlock(data);
            }
        }
        CloseClipboard();
        result
    }
}
pub const THEMES: [&str; 3] = ["Auto", "Light", "Dark"];
fn windows_light() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let mut value = 0u32;
    let mut size = 4;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        ) == 0
            && value != 0
    }
}
#[derive(Default)]
pub struct App {
    pub surface: Option<paint::Surface>,
    pub hwnd: usize,
    pub clips: Vec<Clip>,
    pub index: usize,
    pub first: usize,
    pub playing: bool,
    pub mute: bool,
    pub full: bool,
    pub frame: Option<preview::Frame>,
    pub status: String,
    pub exported: Option<String>,
    pub quiet_export: bool,
    pub busy: String,
    pub progress: f64,
    pub theme: usize,
    pub light: bool,
    pub accent: usize,
    pub custom: Option<u32>,
    pub hex: Option<String>,
    pub hex_error: bool,
    pub appearance_error: bool,
    pub font_delta: i32,
    pub auto: bool,
    pub version: String,
    pub candidate: String,
    pub modal: &'static str,
    pub input: String,
    pub replace: bool,
    pub hits: Vec<(Rect, Action)>,
    pub hover: Action,
    pub rail: Rect,
    pub stage: Rect,
    pub overview: Rect,
    pub drag: Option<Drag>,
    pub cursor: (i32, i32),
    pub step: Option<(usize, i32)>,
}
pub const HELP: &str = "Space   Play     •     I / O   Mark in / out     •     G   Jump     •     Scroll to zoom     •     Ctrl+Z   Undo";
impl App {
    fn request(&mut self, v: V) {
        if !self.busy.is_empty() {
            return;
        }
        self.busy = v["op"].as_str().unwrap().into();
        self.progress = 0.;
        self.status = match self.busy.as_str() {
            "init" if !side().exists() => "Downloading FFmpeg for first use…",
            "save" => "Choose a new MP4 filename…",
            "check" => "Checking available releases…",
            "install" | "download" => "Installing FFmpeg…",
            "timestamps" => "Reading frame times…",
            "about" => "Reading installed version…",
            _ => "Working…",
        }
        .into();
        CANCEL.store(false, Ordering::Relaxed);
        let tx = EventLoopProxy(self.hwnd, std::marker::PhantomData);
        thread::spawn(move || {
            let result = run(v, &tx).unwrap_or_else(|e| json!({"message":e.to_string()}));
            send(&tx, result)
        });
    }
    fn result(&mut self, v: V) {
        if let Some(n) = v["progress"].as_f64() {
            self.progress = n.clamp(0., 1.);
            self.status = format!("Exporting MP4   {:.0}%", self.progress * 100.);
            return;
        }
        if v["clip"].is_object() {
            self.clips.push(Clip::new(v["clip"].clone()));
            self.select(self.clips.len() - 1);
            return;
        }
        let op = std::mem::take(&mut self.busy);
        if let Some(b) = v["auto"].as_bool() {
            self.auto = b
        }
        self.status = HELP.into();
        if let Some(dest) = v["exported"].as_str() {
            self.exported = Some(dest.to_owned());
            if !self.quiet_export {
                self.status = format!("Saved to {dest}");
                self.modal = "message";
            }
            self.step = None;
            return;
        }
        if let Some(s) = v["message"].as_str() {
            self.status = s.into();
            if op == "save" && s != "Cancelled" {
                self.exported = None;
                self.modal = "message"
            }
            self.step = None;
            return;
        }
        if let Some(s) = v["installed"].as_str() {
            self.version = s.into()
        }
        match op.as_str() {
            "timestamps" => {
                if let Some((k, dir)) = self.step.take() {
                    if let Some(c) = self.clips.get_mut(self.index) {
                        c.times = v["times"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter_map(V::as_f64)
                            .collect();
                        self.nudge(k, dir, false)
                    }
                }
            }
            "check" => {
                self.candidate.clear();
                self.status = if v["newer"] == true {
                    self.candidate = v["latest"].as_str().unwrap().into();
                    format!("FFmpeg {} is available.", self.candidate)
                } else if v["ahead"] == true {
                    "Your build is newer than the published version.".into()
                } else {
                    "FFmpeg is up to date.".into()
                }
            }
            "about" => self.status = "Windows x64 releases via imageio-ffmpeg".into(),
            "install" | "download" | "update" => {
                self.candidate.clear();
                self.request(json!({"op":"about"}))
            }
            _ => {}
        }
    }
    fn pause(&mut self) {
        self.playing = false;
        preview::stop()
    }
    fn refresh(&mut self) {
        self.pause();
        if let Some(c) = self.clips.get(self.index) {
            preview::start(self.hwnd, c, false, self.mute)
        }
    }
    fn select(&mut self, i: usize) {
        self.index = i;
        self.first = i.saturating_sub(2);
        self.frame = None;
        self.refresh()
    }
    fn play(&mut self) {
        if self.playing {
            self.pause();
            return;
        }
        if let Some(c) = self.clips.get_mut(self.index) {
            let (a, b) = c.range();
            if c.time >= b && c.edit.active + 1 == c.edit.parts.len() {
                c.select(0)
            } else if c.time < a || c.time >= b {
                c.seek(a)
            }
            self.playing = true;
            preview::start(self.hwnd, c, true, self.mute)
        }
    }
    fn nudge(&mut self, k: usize, dir: i32, load: bool) {
        self.pause();
        let c = &mut self.clips[self.index];
        let (a, b) = c.range();
        let t = match k {
            0 => a,
            1 => b,
            _ => c.time,
        };
        if dir < 0 && t <= 0. || dir > 0 && t >= c.d {
            return;
        }
        let mut next = None;
        if !load
            || c.times.first().is_some_and(|n| *n <= t) && c.times.last().is_some_and(|n| *n >= t)
        {
            next = if dir < 0 {
                c.times.iter().rev().find(|&&n| n < t - 1e-6)
            } else {
                c.times.iter().find(|&&n| n > t + 1e-6)
            }
            .copied()
        }
        if next.is_none() && load {
            let v =
                json!({"op":"timestamps","id":c.meta["id"],"time":t,"radius":(3./c.fps).max(0.5)});
            self.step = Some((k, dir));
            self.request(v);
            return;
        }
        let t = match next {
            Some(n) => n,
            None if dir > 0 && c.d - t <= (3. / c.fps).max(0.5) => c.d,
            None if dir < 0 && t <= (3. / c.fps).max(0.5) => 0.,
            _ => {
                self.status = "No adjacent timestamp found. Zoom in to seek manually.".into();
                return;
            }
        };
        if k == 2 {
            c.seek(t)
        } else {
            c.checkpoint();
            if !c.trim(k, t) {
                self.status = "Ranges cannot overlap or be empty.".into();
                return;
            }
        }
        self.refresh()
    }
    fn apply_input(&mut self) {
        let Some(c) = self.clips.get_mut(self.index) else {
            return;
        };
        let Some(t) = parse_time(self.input.trim()) else {
            self.status = "Enter seconds or HH:MM:SS.mmm".into();
            return;
        };
        if matches!(self.modal, "Width" | "Height" | "X" | "Y") {
            let mut p = c.edit.crop;
            let v = t.min(c.w.max(c.h) as f64) as i32;
            match self.modal {
                "Width" => p.w = v,
                "Height" => p.h = v,
                "X" => p.x = v,
                _ => p.y = v,
            }
            c.checkpoint();
            c.resize(p, self.modal == "Height")
        } else if t > c.d {
            self.status = "Time exceeds the clip duration.".into();
            return;
        } else if self.modal == "Jump to time" {
            c.seek(t)
        } else {
            c.checkpoint();
            if !c.trim((self.modal == "Out") as usize, t) {
                self.status = "Keep In before Out and avoid overlaps.".into();
                return;
            }
        }
        self.modal = "";
        self.status = HELP.into();
        self.refresh()
    }
    fn apply_theme(&mut self) {
        self.light = match self.theme {
            1 => true,
            2 => false,
            _ => windows_light(),
        };
        self.surface = None;
        let dark = (!self.light) as i32;
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                self.hwnd as _,
                20,
                (&dark as *const i32).cast(),
                4,
            );
        }
    }
    fn load_appearance(&mut self, name: &str) {
        let mut prefs = name.split_whitespace();
        let color = prefs.next().unwrap_or_default();
        self.font_delta = match prefs.next() {
            Some("-2") => -2,
            Some("2") => 2,
            _ => 0,
        };
        // Files written by 0.5.0 used a fixed dark theme.
        self.theme = match prefs.next() {
            None => 2,
            Some(mode) => THEMES.iter().position(|t| *t == mode).unwrap_or_default(),
        };
        self.quiet_export = prefs.next() == Some("quiet");
        self.custom = parse_hex(color);
        self.accent = paint::ACCENTS
            .iter()
            .position(|c| c.0 == color)
            .unwrap_or_default();
    }
    pub fn color(&self) -> u32 {
        self.custom.unwrap_or(paint::ACCENTS[self.accent].1)
    }
    fn save_appearance(&mut self) {
        let name = self
            .custom
            .map(|c| format!("#{c:06X}"))
            .unwrap_or_else(|| paint::ACCENTS[self.accent].0.into());
        let file = side().with_file_name("appearance.txt");
        self.appearance_error = std::fs::create_dir_all(file.parent().unwrap())
            .and_then(|_| {
                std::fs::write(
                    file,
                    format!(
                        "{name} {} {}{}",
                        self.font_delta,
                        THEMES[self.theme],
                        if self.quiet_export { " quiet" } else { "" }
                    ),
                )
            })
            .is_err();
        self.surface = None;
    }
    fn action(&mut self, (a, k): Action) {
        if a == "license" {
            unsafe {
                MessageBoxW(
                    self.hwnd as _,
                    wide(if k == 0 {
                        include_str!("LUCIDE-LICENSE")
                    } else {
                        include_str!("INTER-LICENSE")
                    })
                    .as_ptr(),
                    if k == 0 {
                        w!("Lucide icons")
                    } else {
                        w!("Inter 4.1 — SIL Open Font License")
                    },
                    MB_OK,
                );
            }
            return;
        }
        if a == "cancel" {
            CANCEL.store(true, Ordering::Relaxed);
            return;
        }
        if !self.busy.is_empty() {
            return;
        }
        if self.modal == "settings" {
            if a == "close" && k == 1 {
                self.hex = None;
            }
            match a {
                "hex" => {
                    if self.hex.is_none() {
                        self.hex = Some(format!("{:06X}", self.color()));
                    }
                    self.replace = true;
                    self.hex_error = false;
                    return;
                }
                "picker" => {
                    let mut colors = [0xffffff; 16];
                    let mut cc = CHOOSECOLORW {
                        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
                        hwndOwner: self.hwnd as _,
                        rgbResult: paint::rgb(
                            self.hex
                                .as_deref()
                                .and_then(parse_hex)
                                .unwrap_or_else(|| self.color()),
                        ),
                        lpCustColors: colors.as_mut_ptr(),
                        Flags: CC_FULLOPEN | CC_RGBINIT,
                        ..Default::default()
                    };
                    if unsafe { ChooseColorW(&mut cc) } != 0 {
                        self.custom = Some(paint::rgb(cc.rgbResult));
                        self.hex = None;
                        self.save_appearance();
                    }
                    return;
                }
                "applyhex" | "close" if self.hex.is_some() => {
                    if let Some(color) = self.hex.as_deref().and_then(parse_hex) {
                        self.custom = Some(color);
                        self.hex = None;
                        self.save_appearance();
                    } else {
                        self.hex_error = true;
                        self.replace = true;
                        return;
                    }
                    if a == "applyhex" {
                        return;
                    }
                }
                _ => {}
            }
        }
        if a == "close" {
            self.modal = "";
            self.status = HELP.into();
            return;
        }
        if a == "ok" {
            self.apply_input();
            return;
        }
        if a == "export_popup" {
            self.quiet_export = !self.quiet_export;
            self.save_appearance();
            return;
        }
        if a == "folder" {
            if let Some(dest) = self.exported.as_deref() {
                self.modal = "";
                self.status = if reveal_export(dest) {
                    HELP.into()
                } else {
                    format!("Could not show {dest} in File Explorer.")
                };
            }
            return;
        }
        if a == "settings" || a == "about" {
            self.pause();
            self.modal = a;
            self.candidate.clear();
            self.status = HELP.into();
            if a == "about" {
                self.request(json!({"op":"about"}))
            }
            return;
        }
        if matches!(a, "accent" | "font" | "theme") {
            if a == "theme" {
                self.theme = k;
                self.apply_theme();
            } else if a == "font" {
                self.font_delta = (k as i32 - 1) * 2;
            } else {
                self.accent = k;
                self.custom = None;
                self.hex = None;
            }
            self.save_appearance();
            return;
        }
        if a == "preference" {
            self.request(json!({"op":"preference","enabled":!self.auto}));
            return;
        }
        if a == "check" {
            self.request(if self.version.is_empty() {
                json!({"op":"download"})
            } else if self.candidate.is_empty() {
                json!({"op":"check"})
            } else {
                json!({"op":"install","version":self.candidate})
            });
            return;
        }
        if a == "update" {
            self.modal = "trust";
            return;
        }
        if a == "trusted" {
            self.modal = "about";
            self.request(json!({"op":"update"}));
            return;
        }
        if a == "open" {
            self.pause();
            if !side().exists() {
                self.action(("about", 0))
            } else {
                self.request(json!({"op":"open"}))
            }
            return;
        }
        if self.clips.is_empty() {
            return;
        }
        if a == "save" {
            self.pause();
            let parts: Vec<_> = self.clips.iter().flat_map(Clip::output).collect();
            self.request(json!({"op":"save","clips":parts}));
            return;
        }
        if a == "play" {
            self.play();
            return;
        }
        if a == "mute" {
            self.mute = !self.mute;
            if self.playing {
                self.pause();
                self.play()
            }
            return;
        }
        if a == "full" {
            self.full = !self.full;
            return;
        }
        if a == "clip" && k >= self.clips.len() {
            return;
        }
        if a == "clip" {
            self.select(k);
            return;
        }
        if a == "earlier" || a == "later" {
            let dst = if a == "earlier" {
                self.index.saturating_sub(1)
            } else {
                (self.index + 1).min(self.clips.len() - 1)
            };
            self.clips.swap(self.index, dst);
            self.index = dst;
            self.first = dst.saturating_sub(2);
            return;
        }
        if a == "remove" {
            self.clips.remove(self.index);
            self.select(self.index.min(self.clips.len().saturating_sub(1)));
            return;
        }
        if a == "prev" || a == "next" {
            self.nudge(k, if a == "prev" { -1 } else { 1 }, true);
            return;
        }
        let c = &mut self.clips[self.index];
        let (a0, b0) = c.range();
        match a {
            "z+" | "z-" => {
                let pos = c.view.rel(c.time);
                c.view.zoom(
                    if a == "z+" { 0.5 } else { 2. },
                    if (0.0..=1.0).contains(&pos) { pos } else { 0.5 },
                );
                return;
            }
            "fit" => {
                c.view.set(0., c.d);
                return;
            }
            "fitrange" => {
                c.view.fit(c.range());
                return;
            }
            "zoom+" | "zoom-" | "zoom" => {
                c.focus(match a {
                    "zoom+" => c.zoom * 1.5,
                    "zoom-" => c.zoom / 1.5,
                    _ => 1.,
                });
                return;
            }
            "Jump to time" | "In" | "Out" | "Width" | "Height" | "X" | "Y" => {
                self.input = match a {
                    "Jump to time" => fmt(c.time),
                    "In" => format!("{a0:.3}"),
                    "Out" => format!("{b0:.3}"),
                    "Width" => c.edit.crop.w.to_string(),
                    "Height" => c.edit.crop.h.to_string(),
                    "X" => c.edit.crop.x.to_string(),
                    _ => c.edit.crop.y.to_string(),
                };
                self.modal = a;
                self.replace = true;
                self.pause();
                return;
            }
            "undo" | "redo" => c.history(a == "undo"),
            "stop" => c.seek(0.),
            "end" => c.seek(c.d),
            "part" if k < c.edit.parts.len() => c.select(k),
            "partprev" | "partnext" => {
                let n = c.edit.parts.len();
                c.select((c.edit.active + if a == "partprev" { n - 1 } else { 1 }) % n)
            }
            "add" => {
                if !c.add() {
                    self.status =
                        "Set Out before the end, then move the playhead and add a range.".into();
                    return;
                }
            }
            "delete" => c.remove(),
            "mark" => {
                c.checkpoint();
                if !c.trim(k, c.time) {
                    self.status = "Ranges cannot overlap or be empty.".into();
                    return;
                }
            }
            "reset" => {
                c.checkpoint();
                c.edit = Clip::new(c.meta.clone()).edit;
                c.focus(1.);
                c.view.set(0., c.d)
            }
            "ratio" | "clear" => {
                c.checkpoint();
                if a == "clear" {
                    c.edit.crop = r(0, 0, c.w, c.h);
                    c.focus(1.)
                }
                c.ratio(k);
                return;
            }
            "left" | "right" | "flipx" | "flipy" => {
                c.checkpoint();
                match a {
                    "left" => c.edit.rot = (c.edit.rot + 3) % 4,
                    "right" => c.edit.rot = (c.edit.rot + 1) % 4,
                    "flipx" => c.edit.fx = !c.edit.fx,
                    _ => c.edit.fy = !c.edit.fy,
                }
                c.focus(c.zoom)
            }
            _ => return,
        }
        self.refresh()
    }

    fn hit(&self, x: i32, y: i32) -> Action {
        self.hits
            .iter()
            .rev()
            .find(|(p, _)| p.inside(x, y))
            .map_or(("", 0), |p| p.1)
    }
    fn down(&mut self, x: i32, y: i32, right: bool) {
        let (mut a, mut k) = self.hit(x, y);
        if self.clips.is_empty() && matches!(a, "rail" | "handle" | "overview" | "picture") {
            return;
        }
        if !matches!(a, "rail" | "handle" | "overview" | "picture") {
            if !right {
                self.action((a, k))
            }
            return;
        }
        if !self.busy.is_empty() {
            return;
        }
        self.pause();
        let c = &mut self.clips[self.index];
        let mut old = c.edit.crop;
        let (mut dx, mut dy) = (x, y);
        let mut origin = c.view.start;
        if a == "picture" {
            let p = c.picture(self.stage);
            if right {
                a = "pan"
            } else {
                (dx, dy) = c.inverse(p, x, y);
                let m = (10. * c.w as f64 / (if c.edit.rot % 2 == 0 { p.w } else { p.h }) as f64)
                    .ceil() as i32;
                if (dx - old.x).abs() <= m {
                    k |= 1
                } else if (dx - old.x - old.w).abs() <= m {
                    k |= 2
                }
                if (dy - old.y).abs() <= m {
                    k |= 4
                } else if (dy - old.y - old.h).abs() <= m {
                    k |= 8
                }
                if k == 0 && (!old.inside(dx, dy) || old.w == c.w && old.h == c.h) {
                    old = r(dx, dy, 0, 0);
                    k = 3 * 4 + 3;
                }
                c.checkpoint();
            }
        } else if a == "handle" {
            c.checkpoint()
        } else if a == "overview" {
            let t = self.overview.frac(x) * c.d;
            if c.view.span == c.d {
                a = "rail"
            } else {
                origin = if (0.0..=1.).contains(&c.view.rel(t)) {
                    t - c.view.start
                } else {
                    c.view.span / 2.
                }
            }
        }
        self.drag = Some(Drag {
            kind: (a, k),
            x: dx,
            y: dy,
            old,
            center: c.center,
            origin,
        });
        unsafe {
            SetCapture(self.hwnd as _);
        }
        if matches!(a, "rail" | "overview") {
            self.motion(x, y)
        }
    }
    fn motion(&mut self, x: i32, y: i32) {
        let Some(d) = &self.drag else { return };
        let c = &mut self.clips[self.index];
        let (a, k) = d.kind;
        match a {
            "overview" => c
                .view
                .set(self.overview.frac(x) * c.d - d.origin, c.view.span),
            "pan" => {
                let p = c.picture(self.stage);
                if c.zoom > 1. {
                    c.center = (
                        (d.center.0 - (x - d.x) as f64 / p.w as f64).clamp(0., 1.),
                        (d.center.1 - (y - d.y) as f64 / p.h as f64).clamp(0., 1.),
                    )
                }
            }
            "picture" => {
                let (u, v) = c.inverse(c.picture(self.stage), x, y);
                let p = d.old;
                let mut q = p;
                if k == 0 {
                    q.x += u - d.x;
                    q.y += v - d.y
                } else if k == 15 {
                    q = r(u.min(d.x), v.min(d.y), (u - d.x).abs(), (v - d.y).abs())
                } else {
                    if k & 1 != 0 {
                        q.x = u.min(p.x + p.w - 1);
                        q.w = p.x + p.w - q.x
                    }
                    if k & 2 != 0 {
                        q.w = (u - p.x).max(1)
                    }
                    if k & 4 != 0 {
                        q.y = v.min(p.y + p.h - 1);
                        q.h = p.y + p.h - q.y
                    }
                    if k & 8 != 0 {
                        q.h = (v - p.y).max(1)
                    }
                }
                c.resize(q, k & 3 == 0 && k != 0)
            }
            _ => {
                let t = c.view.time(self.rail.frac(x));
                if a == "handle" {
                    let snap = if t >= c.d - 1e-7 {
                        c.d
                    } else {
                        (t * c.fps).round() / c.fps
                    };
                    if !c.trim(k, snap) {
                        return;
                    }
                } else {
                    c.seek(t)
                }
                self.refresh()
            }
        }
    }
    fn wheel(&mut self, x: i32, y: i32, up: bool, shift: bool) {
        if !self.modal.is_empty() || self.clips.is_empty() || self.drag.is_some() {
            return;
        }
        let c = &mut self.clips[self.index];
        if self.stage.inside(x, y) {
            let p = c.picture(self.stage);
            let u = p.frac(x);
            let v = ((y - p.y) as f64 / p.h as f64).clamp(0., 1.);
            let old = c.zoom;
            c.zoom = (old * if up { 1.25 } else { 0.8 }).clamp(1., 16.);
            c.center = if c.zoom == 1. {
                (0.5, 0.5)
            } else {
                (
                    u + (c.center.0 - u) * old / c.zoom,
                    v + (c.center.1 - v) * old / c.zoom,
                )
            }
        } else if y > self.overview.y + self.overview.h {
            self.first = if up {
                self.first.saturating_sub(1)
            } else {
                (self.first + 1).min(self.clips.len() - 1)
            }
        } else if shift {
            c.view.set(
                c.view.start + c.view.span * if up { -0.15 } else { 0.15 },
                c.view.span,
            )
        } else {
            c.view
                .zoom(if up { 1. / 1.4 } else { 1.4 }, self.rail.frac(x))
        }
    }
    fn key(&mut self, key: usize) {
        if self.drag.is_some() {
            return;
        }
        if self.modal == "settings" && self.hex.is_some() {
            let ctrl = unsafe { GetKeyState(17) < 0 };
            self.hex_error = false;
            match key {
                27 => self.hex = None,
                13 => self.action(("applyhex", 0)),
                65 if ctrl => self.replace = true,
                67 if ctrl => {
                    if let Some(c) = self.hex.as_deref().and_then(parse_hex) {
                        copy_color(self.hwnd as _, c);
                    }
                }
                86 if ctrl => {
                    if let Some(c) = paste_color(self.hwnd as _) {
                        self.hex = Some(format!("{c:06X}"));
                        self.replace = false;
                    } else {
                        self.hex_error = true;
                    }
                }
                8 | 46 => {
                    let text = self.hex.as_mut().unwrap();
                    if self.replace || key == 46 {
                        text.clear()
                    } else {
                        text.pop();
                    }
                    self.replace = false;
                }
                _ => {}
            }
            return;
        }
        if key == 27 {
            if self.full {
                self.full = false
            } else {
                self.action(("close", 0))
            }
            return;
        }
        if !self.modal.is_empty() {
            if !matches!(self.modal, "about" | "settings" | "message" | "trust") {
                if key == 13 {
                    self.apply_input()
                } else if key == 8 {
                    if self.replace {
                        self.input.clear()
                    } else {
                        self.input.pop();
                    }
                    self.replace = false
                }
            }
            return;
        }
        let ctrl = unsafe { GetKeyState(17) < 0 };
        let shift = unsafe { GetKeyState(16) < 0 };
        let k = if shift {
            0
        } else if ctrl {
            1
        } else {
            2
        };
        let a = match key {
            79 if ctrl => "open",
            83 if ctrl => "save",
            90 if ctrl => "undo",
            89 if ctrl => "redo",
            32 => "play",
            71 => "Jump to time",
            73 => return self.action(("mark", 0)),
            79 => return self.action(("mark", 1)),
            37 => "prev",
            39 => "next",
            36 => "stop",
            35 => "end",
            187 | 107 => "z+",
            189 | 109 => "z-",
            48 | 96 => "fit",
            70 => "fitrange",
            77 => "mute",
            122 => "full",
            219 => "partprev",
            221 => "partnext",
            78 => "add",
            _ => return,
        };
        self.action((a, k))
    }
}
thread_local! {static STATE:RefCell<App>=RefCell::new(App::default());}
fn xy(lp: isize) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}
unsafe extern "system" fn wnd(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        if msg == WM_ERASEBKGND {
            return 1;
        }
        if msg == WM_GETMINMAXINFO {
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 946, y: 728 };
            return 0;
        }
        if msg == WM_DESTROY {
            preview::stop();
            PostQuitMessage(0);
            return 0;
        }
        let handled = STATE.with(|cell| {
            let Ok(mut s) = cell.try_borrow_mut() else {
                return false;
            };
            let (x, y) = xy(lp);
            match msg {
                WM_CLOSE => {
                    if s.busy.is_empty() {
                        return false;
                    } else {
                        s.status = "Finish or cancel the current operation before closing.".into()
                    }
                }
                WM_SETTINGCHANGE | WM_THEMECHANGED => {
                    if s.theme == 0 && s.hwnd != 0 {
                        s.apply_theme();
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return false;
                }
                WM_PAINT => {
                    paint::draw(hwnd, &mut s);
                    return true;
                }
                WM_SETCURSOR if lp as u16 == 1 => {
                    let id = match s.hover.0 {
                        "hex" => IDC_IBEAM,
                        "handle" => IDC_SIZEWE,
                        "picture" => IDC_CROSS,
                        "overview" => IDC_SIZEALL,
                        "" => IDC_ARROW,
                        _ => IDC_HAND,
                    };
                    SetCursor(LoadCursorW(null_mut(), id));
                    return true;
                }
                WM_SIZE => {
                    if wp == SIZE_MINIMIZED as usize {
                        s.surface = None;
                    }
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => s.down(x, y, msg == WM_RBUTTONDOWN),
                WM_LBUTTONUP | WM_RBUTTONUP | WM_CAPTURECHANGED => {
                    s.drag = None;
                    if msg != WM_CAPTURECHANGED {
                        ReleaseCapture();
                    }
                }
                WM_MOUSEMOVE => {
                    let hit = s.hit(x, y);
                    let changed = hit != s.hover;
                    s.cursor = (x, y);
                    s.hover = hit;
                    if s.drag.is_some() {
                        s.motion(x, y)
                    } else if !changed && hit.0 != "rail" {
                        return true;
                    }
                }
                WM_MOUSEWHEEL => {
                    let mut p = POINT { x, y };
                    ScreenToClient(hwnd, &mut p);
                    s.wheel(p.x, p.y, (wp >> 16) as i16 > 0, wp & 4 != 0)
                }
                WM_KEYDOWN => s.key(wp),
                WM_CHAR => {
                    if s.modal == "settings" && s.hex.is_some() {
                        let ch = char::from_u32(wp as u32).unwrap_or(' ');
                        if ch.is_ascii_hexdigit() || ch == '#' {
                            if s.replace || ch == '#' {
                                s.hex = Some(String::new());
                                s.replace = false;
                            }
                            let text = s.hex.as_mut().unwrap();
                            if ch != '#' && text.len() < 6 {
                                text.push(ch.to_ascii_uppercase());
                            }
                            s.hex_error = false;
                        }
                    } else if !matches!(s.modal, "" | "about" | "settings" | "message" | "trust") {
                        let ch = char::from_u32(wp as u32).unwrap_or(' ');
                        if ch.is_ascii_digit() || ch == '.' || ch == ':' {
                            if s.replace {
                                s.input.clear();
                                s.replace = false
                            }
                            if s.input.len() < 22 {
                                s.input.push(ch)
                            }
                        }
                    }
                }
                WM_DROPFILES => {
                    let h = wp as HDROP;
                    let mut paths = vec![];
                    for i in 0..DragQueryFileW(h, u32::MAX, null_mut(), 0) {
                        let n = DragQueryFileW(h, i, null_mut(), 0);
                        let mut buf = vec![0; n as usize + 1];
                        DragQueryFileW(h, i, buf.as_mut_ptr(), n + 1);
                        paths.push(String::from_utf16_lossy(&buf[..n as usize]))
                    }
                    DragFinish(h);
                    if s.modal.is_empty() {
                        s.request(json!({"op":"drop","paths":paths}))
                    }
                }
                RESULT => {
                    let event = EVENTS.lock().unwrap().pop_front();
                    if let Some(v) = event {
                        s.result(v)
                    }
                }
                preview::FRAME if preview::valid(wp as u64) => {
                    if let Some((frame, t)) = preview::take() {
                        let idx = s.index;
                        let play = s.playing;
                        if let Some(c) = s.clips.get_mut(idx) {
                            if play {
                                c.seek(t)
                            }
                            if c.thumb.is_none() {
                                c.thumb = Some(frame.thumbnail())
                            }
                        }
                        if let Some(old) = s.frame.replace(frame) {
                            preview::recycle(old)
                        }
                    }
                }
                preview::END if preview::valid(wp as u64) => {
                    let idx = s.index;
                    let playing = s.playing;
                    s.playing = false;
                    if lp != 0 {
                        s.status = "Preview unavailable at this time. Try another frame.".into()
                    } else if playing {
                        let c = &mut s.clips[idx];
                        if c.edit.active + 1 < c.edit.parts.len() {
                            c.select(c.edit.active + 1);
                            s.play()
                        } else {
                            c.seek(c.range().1)
                        }
                    }
                }
                _ => return false,
            }
            InvalidateRect(hwnd, null(), 0);
            true
        });
        if handled {
            0
        } else {
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}
pub fn start() {
    unsafe {
        SetProcessDPIAware();
        let _fonts = paint::Fonts::load();
        let _graphics = paint::Graphics::start();
        let class = w!("SpliceNative");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class,
            hIcon: LoadIconW(GetModuleHandleW(null()), 101usize as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class,
            w!("Splice Edit"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            824,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        WINDOW.store(hwnd as usize, Ordering::Relaxed);
        DragAcceptFiles(hwnd, 1);
        STATE.with(|v| {
            let mut s = v.borrow_mut();
            s.hwnd = hwnd as usize;
            if let Ok(name) = std::fs::read_to_string(side().with_file_name("appearance.txt")) {
                s.load_appearance(&name);
            }
            s.apply_theme();
            s.request(json!({"op":"init"}))
        });
        ShowWindow(hwnd, SW_SHOW);
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

#[test]
fn appearance_preferences() {
    let mut app = App::default();
    for (i, (name, _)) in paint::ACCENTS.iter().enumerate() {
        for delta in [-2, 0, 2] {
            app.load_appearance(&format!("{name} {delta}"));
            assert_eq!(app.theme, 2);
            for (mode, label) in THEMES.iter().enumerate() {
                app.load_appearance(&format!("{name} {delta} {label}"));
                assert_eq!((app.theme, app.accent, app.font_delta), (mode, i, delta));
            }
            assert_eq!((app.accent, app.font_delta), (i, delta));
        }
    }
    app.load_appearance("#00aaFF 2 Light");
    assert_eq!(
        (app.custom, app.font_delta, app.theme),
        (Some(0xaaff), 2, 1)
    );
    for bad in ["#abc", "1234567", "gggggg", "+12345", "##000000"] {
        assert_eq!(parse_hex(bad), None);
    }
    assert_eq!(parse_hex(" 000000 "), Some(0));
    app.load_appearance("unknown 900");
    assert_eq!(app.custom, None);
    assert_eq!((app.accent, app.font_delta), (0, 0));
}

#[test]
fn export_defaults_and_collision() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("splice-export-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let source = dir.join("旅.v2.mov");
    for suffix in ["", "_2", "_3"] {
        let path = edited_path(&source)?;
        assert_eq!(path, dir.join(format!("旅.v2_edited{suffix}.mp4")));
        fs::write(path, b"existing")?;
    }
    let dest = edited_path(&source)?;
    let tmp = dir.join("temp.mp4");
    fs::write(&tmp, b"new")?;
    fs::write(&dest, b"late")?;
    assert!(publish_export(&tmp, dest.to_str().unwrap()).is_err());
    assert_eq!(fs::read(&dest)?, b"late");
    let next = edited_path(&source)?;
    publish_export(&tmp, next.to_str().unwrap())?;
    assert_eq!(fs::read(next)?, b"new");
    fs::remove_dir_all(dir)?;
    let mut app = App::default();
    app.load_appearance("Amber 0 Auto quiet");
    app.busy = "save".into();
    app.result(json!({"exported":"movie.mp4"}));
    assert_eq!(app.modal, "");
    assert_eq!(app.exported.as_deref(), Some("movie.mp4"));
    app.busy = "save".into();
    app.result(json!({"message":"Export failed"}));
    assert_eq!(app.modal, "message");
    assert!(app.exported.is_none());
    app.modal = "";
    app.load_appearance("Amber 0 Auto");
    app.busy = "save".into();
    app.result(json!({"exported":"movie.mp4"}));
    assert_eq!(app.modal, "message");
    Ok(())
}
