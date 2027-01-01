//! 저장 폴더의 WAV 목록과 다시 듣기, 휴지통으로 보내기. 듣기는 윈도에 있는 기능(MCI)에 맡긴다.

use crate::{lang::t, wide};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Media::Multimedia::mciSendStringW;
use windows_sys::Win32::Storage::FileSystem::{GetShortPathNameW, MoveFileW};
use windows_sys::Win32::UI::Shell::*;

const MOST: usize = 300;

pub struct Item { pub path: PathBuf, pub secs: f64 }

impl Item { pub fn name(&self) -> String { self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned() } }

/// WAV 의 길이(초). 읽지 못하면 `None`.
fn seconds(p: &Path) -> Option<f64> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = [0u8; 12];
    f.read_exact(&mut h).ok()?;
    if &h[..4] != b"RIFF" || &h[8..] != b"WAVE" { return None }
    let mut rate = 0u32;
    for _ in 0..50 {
        let mut c = [0u8; 8];
        f.read_exact(&mut c).ok()?;
        let len = u32::from_le_bytes(c[4..].try_into().unwrap());
        if &c[..4] == b"data" { return (rate > 0).then(|| len as f64 / rate as f64) }
        let mut skip = len as i64 + (len & 1) as i64;
        if &c[..4] == b"fmt " && len >= 16 {
            let mut b = [0u8; 16];
            f.read_exact(&mut b).ok()?;
            rate = u32::from_le_bytes(b[8..12].try_into().unwrap());
            skip -= 16;
        }
        f.seek(SeekFrom::Current(skip)).ok()?;
    }
    None
}

/// 새것부터. `but` 은 지금 녹음하고 있는 파일.
pub fn list(folder: &Path, but: Option<&Path>) -> Vec<Item> {
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) && Some(e.path().as_path()) != but)
        .filter_map(|e| Some((e.metadata().ok().filter(|m| m.is_file())?.modified().ok()?, e.path())))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.truncate(MOST);
    all.into_iter().filter_map(|(_, path)| Some(Item { secs: seconds(&path)?, path })).collect()
}

fn mci(s: &str, notify: HWND) -> Option<String> {
    let mut b = [0u16; 128];
    let ok = unsafe { mciSendStringW(wide(s).as_ptr(), b.as_mut_ptr(), 128, notify) } == 0;
    ok.then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
}

/// MCI 는 128자부터 열지 못한다. 그보다 긴 경로는 윈도가 붙여 둔 짧은 이름으로 바꾼다(짧은 이름이 없는 드라이브면 그대로).
fn brief(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if s.encode_utf16().count() < 128 { return s }
    let mut b = [0u16; 600];
    let n = unsafe { GetShortPathNameW(wide(&s).as_ptr(), b.as_mut_ptr(), b.len() as u32) } as usize;
    if n == 0 || n >= b.len() { s } else { String::from_utf16_lossy(&b[..n]) }
}

/// 휴지통으로 보낸다. 너무 크거나 휴지통이 없는 드라이브라 아주 지워지는 때에는 윈도가 먼저 묻는다.
/// 지웠으면 `Some(true)`, 묻는 창에서 그만두면 `Some(false)`, 지우지 못하면 `None`.
pub fn trash(p: &Path, window: HWND) -> Option<bool> {
    let mut from = wide(&p.to_string_lossy());
    from.push(0); // 목록이라 끝에 0 이 둘 있어야 한다
    unsafe {
        let mut o: SHFILEOPSTRUCTW = std::mem::zeroed();
        (o.hwnd, o.wFunc, o.pFrom) = (window, FO_DELETE, from.as_ptr());
        o.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT) as u16;
        let r = SHFileOperationW(&mut o);
        if !p.exists() { return Some(true) }
        (r == 1223 || o.fAnyOperationsAborted != 0).then_some(false) // ERROR_CANCELLED
    }
}

/// 이름을 바꾼다. 이미 있는 파일은 덮지 않는다. 안 되면 이유를 돌려준다.
pub fn rename(p: &Path, name: &str) -> Result<PathBuf, &'static str> {
    let name = name.trim().trim_end_matches('.').trim_end();
    if name.is_empty() || name.chars().any(|c| "\\/:*?\"<>|".contains(c) || (c as u32) < 32) { return Err(t("이름에 쓸 수 없는 글자가 있습니다  \\ / : * ? \" < > |", "These characters cannot be used in a name  \\ / : * ? \" < > |")) }
    let to = p.with_file_name(format!("{name}.{}", p.extension().unwrap_or_default().to_string_lossy()));
    if to == p { return Ok(to) }
    if unsafe { MoveFileW(wide(&p.to_string_lossy()).as_ptr(), wide(&to.to_string_lossy()).as_ptr()) } != 0 { return Ok(to) }
    Err(if to.exists() { t("같은 이름의 파일이 이미 있습니다", "A file with that name already exists") } else { t("이름을 바꾸지 못했습니다. 다른 프로그램이 쓰고 있는지 보세요", "Could not rename it. Another program may be using it") })
}

/// 듣고 있는 파일. 놓으면 멈춘다.
pub struct Play { pub path: PathBuf, pub len: f64, pub paused: bool, window: HWND }

impl Play {
    /// `secs` 는 파일 머리에 적힌 길이. MCI 는 2GB 가 넘는 파일의 길이를 틀리게 알려 준다. 끝나면 `window` 에 `MM_MCINOTIFY` 가 온다.
    pub fn new(path: &Path, secs: f64, window: HWND) -> Option<Play> {
        mci("close take", null_mut());
        mci(&format!("open \"{}\" type waveaudio alias take", brief(path)), null_mut())?;
        let p = Play { path: path.into(), len: secs, paused: false, window }; // 아래에서 실패해도 닫히게 먼저 만든다
        mci("set take time format milliseconds", null_mut())?;
        mci("play take notify", window)?;
        Some(p)
    }
    /// 잠깐 멈추거나, 멈춘 곳부터 계속 듣는다.
    pub fn pause(&mut self) {
        if mci(if self.paused { "play take notify" } else { "pause take" }, if self.paused { self.window } else { null_mut() }).is_some() { self.paused = !self.paused }
    }
    /// `t` 초로 간다. 멈춘 채면 멈춘 채로 둔다.
    pub fn go(&self, t: f64) {
        let t = (t.clamp(0., (self.len - 0.05).max(0.)) * 1000.) as u64;
        if self.paused { mci(&format!("seek take to {t}"), null_mut()); } else { mci(&format!("play take from {t} notify"), self.window); }
    }
    pub fn at(&self) -> f64 { mci("status take position", null_mut()).and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.) / 1000. }
}

impl Drop for Play { fn drop(&mut self) { mci("close take", null_mut()); } }
