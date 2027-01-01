//! 마이크 — 찾기, 소리 받기, 파일에 쓰기. 받는 일은 따로 도는 스레드가 하고 창은 명령만 보낸다.
//!
//! 창이 떠 있는 동안에는 녹음하지 않아도 소리 크기를 보이려고 마이크를 열어 둔다. 그 소리는 크기만 재고 버린다.

use crate::com::{made, method, ok, start, text, Com, P};
use crate::wav::{mix, Wav};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

const ENUMERATOR: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const I_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const I_CLIENT: GUID = GUID::from_u128(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2);
const I_CLIENT2: GUID = GUID::from_u128(0x726778cd_f60a_4eda_82de_e47610cd78aa);
const I_CAPTURE: GUID = GUID::from_u128(0xc8adbd64_e71e_48a0_a4de_185c395cd317);
const FRIENDLY_NAME: (GUID, u32) = (GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), 14);
/// `eCapture`, `eConsole`, `DEVICE_STATE_ACTIVE`.
const CAPTURE: i32 = 1;
const CONSOLE: i32 = 0;
const ACTIVE: u32 = 1;
/// `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | SRC_DEFAULT_QUALITY`.
const CONVERT: u32 = 0x8800_0000;
/// 윈도가 소리를 모아 두는 시간(100ns 단위). 디스크가 잠깐 느려도 소리를 잃지 않게 넉넉히 잡는다.
const KEEP: i64 = 20_000_000;

/// 이보다 크면 너무 큰 소리로 본다(-1dB).
pub const LOUD: f32 = 0.891;

pub const NO_DEVICE: i32 = 0x80070490u32 as i32; // ERROR_NOT_FOUND
pub const DENIED: i32 = 0x80070005u32 as i32;
pub const BUSY: i32 = 0x8889000Au32 as i32;

#[derive(Clone, PartialEq, Debug)]
pub struct Mic { pub id: String, pub name: String }

/// 시험용 마이크 — 「48000,1,0.5」는 1채널 48000Hz 에 크기 0.5 인 440Hz 소리.
fn fake() -> Option<(u32, u16, f32)> {
    let s = std::env::var("SIMPLERECORDER_FAKE").ok()?;
    let mut p = s.split(',');
    Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
}
/// 시험 폴더에 이 이름의 파일이 있으면 마이크를 뽑은 것으로 친다.
fn unplugged() -> bool { std::env::var_os("SIMPLERECORDER_DATA").is_some_and(|d| PathBuf::from(d).join("unplugged").exists()) }
fn fakes() -> Vec<Mic> {
    if unplugged() { return Vec::new() }
    [("A", "USB Microphone"), ("B", "Headset Microphone")].map(|(n, name)| Mic { id: format!("fake-{n}"), name: name.into() }).to_vec()
}

unsafe fn enumerator() -> Result<Com, i32> {
    start();
    made(|o| CoCreateInstance(&ENUMERATOR, null_mut(), CLSCTX_ALL, &I_ENUMERATOR, o))
}

unsafe fn about(d: &Com) -> Result<Mic, i32> {
    let mut s = null_mut();
    ok(method::<unsafe extern "system" fn(P, *mut *mut u16) -> i32>(d.0, 5)(d.0, &mut s))?;
    let id = text(s);
    let store = made(|o| method::<unsafe extern "system" fn(P, u32, *mut P) -> i32>(d.0, 4)(d.0, 0, o))?;
    // PROPVARIANT — 앞 2바이트가 종류(31 은 글), 8바이트 뒤가 글의 주소.
    let mut v = [0u64; 3];
    ok(method::<unsafe extern "system" fn(P, *const (GUID, u32), *mut [u64; 3]) -> i32>(store.0, 5)(store.0, &FRIENDLY_NAME, &mut v))?;
    let name = if v[0] as u16 == 31 { text(v[1] as *mut u16) } else { String::new() };
    Ok(Mic { id, name })
}

/// 지금 쓸 수 있는 마이크.
pub fn all() -> Vec<Mic> {
    if fake().is_some() { return fakes() }
    let list = || unsafe {
        let e = enumerator()?;
        let c = made(|o| method::<unsafe extern "system" fn(P, i32, u32, *mut P) -> i32>(e.0, 3)(e.0, CAPTURE, ACTIVE, o))?;
        let mut n = 0u32;
        ok(method::<unsafe extern "system" fn(P, *mut u32) -> i32>(c.0, 3)(c.0, &mut n))?;
        let one = |i| about(&made(|o| method::<unsafe extern "system" fn(P, u32, *mut P) -> i32>(c.0, 4)(c.0, i, o))?);
        Ok::<_, i32>((0..n).filter_map(|i| one(i).ok()).collect())
    };
    list().unwrap_or_default()
}

/// 윈도에서 기본으로 정한 마이크.
pub fn default() -> Option<Mic> {
    if fake().is_some() { return fakes().into_iter().next() }
    unsafe {
        let e = enumerator().ok()?;
        about(&made(|o| method::<unsafe extern "system" fn(P, i32, i32, *mut P) -> i32>(e.0, 4)(e.0, CAPTURE, CONSOLE, o)).ok()?).ok()
    }
}

/// 한 번에 받은 소리에 붙은 것.
struct Got { gap: bool }

enum Source {
    Real { client: Com, capture: Com },
    Fake { began: Instant, sent: u64, amp: f32 },
}

struct Open { from: Source, rate: u32, channels: u16, first: bool }

impl Open {
    /// `effects` 가 거짓이면 윈도의 잡음 제거 같은 보정을 거치지 않은 소리를 받는다.
    fn new(id: &str, effects: bool) -> Result<Open, i32> {
        if let Some((rate, channels, amp)) = fake() {
            if unplugged() { return Err(NO_DEVICE) }
            return Ok(Open { from: Source::Fake { began: Instant::now(), sent: 0, amp }, rate, channels, first: true });
        }
        unsafe {
            let e = enumerator()?;
            let wide = crate::wide(id);
            let d = made(|o| method::<unsafe extern "system" fn(P, *const u16, *mut P) -> i32>(e.0, 5)(e.0, wide.as_ptr(), o))?;
            let client = || made(|o| method::<unsafe extern "system" fn(P, *const GUID, u32, *const (), *mut P) -> i32>(d.0, 3)(d.0, &I_CLIENT, CLSCTX_ALL, null(), o));
            let init = |c: &Com, flags: u32, f: *const u8| ok(method::<unsafe extern "system" fn(P, i32, u32, i64, i64, *const u8, *const GUID) -> i32>(c.0, 3)(c.0, 0, flags, KEEP, 0, f, null()));
            // AudioClientProperties — 크기, 오프로드, 종류(0 은 기타), 선택(1 은 `AUDCLNT_STREAMOPTIONS_RAW`). 받아들이지 않는 마이크면 그냥 연다.
            let raw = |c: &Com| if !effects {
                if let Ok(c2) = made(|o| method::<unsafe extern "system" fn(P, *const GUID, *mut P) -> i32>(c.0, 0)(c.0, &I_CLIENT2, o)) {
                    method::<unsafe extern "system" fn(P, *const [i32; 4]) -> i32>(c2.0, 16)(c2.0, &[16, 0, 0, 1]);
                }
            };
            let mut c = client()?;
            raw(&c);
            // WAVEFORMATEX — 종류 2, 채널 2, 초당 표본 4, 초당 바이트 4, 묶음 2, 비트 2, 덧붙은 길이 2. 윈도가 쓰는 표본 수 그대로 32비트 실수로 받는다.
            let mut own: *mut u8 = null_mut();
            ok(method::<unsafe extern "system" fn(P, *mut *mut u8) -> i32>(c.0, 8)(c.0, &mut own))?;
            let mixed = std::slice::from_raw_parts(own, 18 + u16::from_le_bytes([*own.add(16), *own.add(17)]) as usize).to_vec();
            CoTaskMemFree(own as _);
            let (theirs, rate) = (u16::from_le_bytes([mixed[2], mixed[3]]), u32::from_le_bytes(mixed[4..8].try_into().unwrap()));
            let mut channels = theirs.clamp(1, 2);
            let block = channels * 4;
            let mut f = Vec::new();
            for v in [3u16.to_le_bytes(), channels.to_le_bytes()] { f.extend(v) }
            for v in [rate.to_le_bytes(), (rate * block as u32).to_le_bytes()] { f.extend(v) }
            for v in [block, 32, 0] { f.extend(v.to_le_bytes()) }
            if let Err(e) = init(&c, CONVERT, f.as_ptr()) {
                // 채널이 많은 마이크 가운데 바꿔 받지 못하는 것은 윈도가 쓰는 형식 그대로 받는다. 32비트 실수일 때만.
                let float = u16::from_le_bytes([mixed[14], mixed[15]]) == 32 && (mixed[0] == 3 || mixed.len() >= 40 && mixed[24] == 3);
                if !float || e == DENIED || e == BUSY { return Err(e) }
                c = client()?;
                raw(&c);
                init(&c, 0, mixed.as_ptr())?;
                channels = theirs;
            }
            let capture = made(|o| method::<unsafe extern "system" fn(P, *const GUID, *mut P) -> i32>(c.0, 14)(c.0, &I_CAPTURE, o))?;
            ok(method::<unsafe extern "system" fn(P) -> i32>(c.0, 10)(c.0))?;
            Ok(Open { from: Source::Real { client: c, capture }, rate, channels, first: true })
        }
    }

    /// 모인 소리를 하나 꺼내 `x` 에 담는다. 없으면 `None`.
    fn next(&mut self, x: &mut Vec<f32>) -> Result<Option<Got>, i32> {
        x.clear();
        let channels = self.channels as usize;
        let got = match &mut self.from {
            Source::Fake { began, sent, amp } => {
                if unplugged() { return Err(NO_DEVICE) }
                let due = (began.elapsed().as_secs_f64() * self.rate as f64) as u64;
                let n = (due - *sent).min(self.rate as u64 / 100);
                if n < self.rate as u64 / 100 { return Ok(None) }
                for i in *sent..*sent + n {
                    let v = (i as f64 * 440. * std::f64::consts::TAU / self.rate as f64).sin() as f32 * *amp;
                    x.extend(std::iter::repeat_n(v, channels));
                }
                *sent += n;
                Got { gap: false }
            }
            Source::Real { capture, .. } => unsafe {
                let c = capture.0;
                let mut n = 0u32;
                ok(method::<unsafe extern "system" fn(P, *mut u32) -> i32>(c, 5)(c, &mut n))?;
                if n == 0 { return Ok(None) }
                let (mut data, mut frames, mut flags) = (null_mut::<f32>(), 0u32, 0u32);
                ok(method::<unsafe extern "system" fn(P, *mut *mut f32, *mut u32, *mut u32, *mut u64, *mut u64) -> i32>(c, 3)(c, &mut data, &mut frames, &mut flags, null_mut(), null_mut()))?;
                let len = frames as usize * channels;
                if flags & 2 != 0 || data.is_null() { x.resize(len, 0.) } else { x.extend_from_slice(std::slice::from_raw_parts(data, len)) }
                ok(method::<unsafe extern "system" fn(P, u32) -> i32>(c, 4)(c, frames))?;
                Got { gap: flags & 1 != 0 }
            },
        };
        // 처음 받은 것에는 끊겼다는 표시가 늘 붙는다.
        let first = std::mem::replace(&mut self.first, false);
        Ok(Some(Got { gap: got.gap && !first }))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if let Source::Real { client, .. } = &self.from { unsafe { method::<unsafe extern "system" fn(P) -> i32>(client.0, 11)(client.0); } }
    }
}

pub enum Do { Start { folder: PathBuf, stem: String, stereo: bool }, Pause(bool), Stop }

pub enum Say {
    /// 표본 수와 마이크의 채널.
    Open(u32, u16),
    Started(PathBuf),
    /// 다 쓴 파일과, 녹음하는 동안 소리가 끊긴 횟수와 너무 컸던 횟수.
    Saved(PathBuf, u32, u32),
    /// 파일에 쓰지 못했다. 앞은 윈도가 알려 준 이유.
    Unwritten(String),
    /// 마이크를 열지 못했거나 도중에 끊겼다.
    Lost(i32),
}

#[derive(Default)]
pub struct Shared {
    /// 창이 마지막으로 읽은 뒤의 가장 큰 소리(f32 의 비트).
    peak: AtomicU32,
    /// 이번 녹음에 쓴 길이.
    pub frames: AtomicU64,
    /// 이번 녹음에서 소리가 너무 컸던 횟수. 1초 안에 다시 큰 것은 하나로 친다.
    pub loud: AtomicU32,
    say: Mutex<Vec<Say>>,
}

impl Shared {
    pub fn peak(&self) -> f32 { f32::from_bits(self.peak.swap(0, Relaxed)) }
    pub fn said(&self) -> Vec<Say> { std::mem::take(&mut self.say.lock().unwrap()) }
}

/// 열어 둔 마이크 하나. 놓으면 녹음하던 것을 저장하고 닫는다.
pub struct Capture { pub mic: Mic, pub effects: bool, pub shared: Arc<Shared>, to: Option<Sender<Do>>, thread: Option<JoinHandle<()>> }

impl Capture {
    pub fn new(mic: Mic, effects: bool, window: HWND, msg: u32) -> Capture {
        let (shared, (to, from)) = (Arc::new(Shared::default()), channel());
        let (s, id, w) = (shared.clone(), mic.id.clone(), window as usize);
        let thread = std::thread::spawn(move || {
            start();
            work(&id, effects, &s, &from, &|x| { s.say.lock().unwrap().push(x); unsafe { PostMessageW(w as HWND, msg, 0, 0); } });
        });
        Capture { mic, effects, shared, to: Some(to), thread: Some(thread) }
    }
    pub fn send(&self, d: Do) { if let Some(t) = &self.to { let _ = t.send(d); } }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.to = None;
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

struct Take { wav: Wav, folder: PathBuf, stem: String, stereo: bool, paused: bool, gaps: u32, loud: u64 }

fn work(id: &str, effects: bool, shared: &Shared, from: &Receiver<Do>, say: &dyn Fn(Say)) {
    let mut open = match Open::new(id, effects) { Ok(o) => o, Err(e) => return say(Say::Lost(e)) };
    say(Say::Open(open.rate, open.channels));
    let (mut take, mut raw, mut out): (Option<Take>, Vec<f32>, Vec<f32>) = (None, Vec::new(), Vec::new());
    let channels = |stereo| if stereo { 2 } else { 1 };
    let done = |t: Take| match t.wav.finish() { Ok(p) => say(Say::Saved(p, t.gaps, shared.loud.load(Relaxed))), Err(e) => say(Say::Unwritten(e.to_string())) };
    loop {
        // 명령보다 먼저 온 소리는 명령보다 먼저 처리한다. 그래야 끝내기를 누를 때까지의 소리가 모두 들어간다.
        loop {
            let got = match open.next(&mut raw) {
                Ok(Some(g)) => g,
                Ok(None) => break,
                Err(e) => { if let Some(t) = take.take() { done(t) } return say(Say::Lost(e)) }
            };
            let peak = raw.iter().fold(0f32, |m, v| m.max(v.abs()));
            let _ = shared.peak.fetch_update(Relaxed, Relaxed, |p| (f32::from_bits(p) < peak).then_some(peak.to_bits()));
            let Some(t) = take.as_mut().filter(|t| !t.paused) else { continue };
            t.gaps += got.gap as u32;
            if peak > LOUD {
                let now = shared.frames.load(Relaxed);
                if t.loud == 0 || now > t.loud + open.rate as u64 { shared.loud.fetch_add(1, Relaxed); }
                t.loud = now.max(1);
            }
            mix(&raw, open.channels as usize, t.stereo, &mut out);
            let wrote = (|| {
                if t.wav.full(out.len()) {
                    let next = Wav::new(&t.folder, &t.stem, open.rate, channels(t.stereo))?;
                    say(Say::Started(next.path.clone()));
                    say(Say::Saved(std::mem::replace(&mut t.wav, next).finish()?, t.gaps, shared.loud.load(Relaxed)));
                }
                t.wav.write(&out)
            })();
            match wrote {
                Ok(()) => { shared.frames.fetch_add(out.len() as u64 / channels(t.stereo) as u64, Relaxed); }
                // 그때까지 쓴 것은 파일에 남는다. 머리의 길이를 고치는 일은 자리가 없어도 된다.
                Err(e) => { let _ = take.take().unwrap().wav.finish(); say(Say::Unwritten(e.to_string())) }
            }
        }
        loop {
            match from.try_recv() {
                Ok(Do::Start { folder, stem, stereo }) if take.is_none() => {
                    shared.frames.store(0, Relaxed);
                    shared.loud.store(0, Relaxed);
                    match Wav::new(&folder, &stem, open.rate, channels(stereo)) {
                        Ok(wav) => { say(Say::Started(wav.path.clone())); take = Some(Take { wav, folder, stem, stereo, paused: false, gaps: 0, loud: 0 }) }
                        Err(e) => say(Say::Unwritten(e.to_string())),
                    }
                }
                Ok(Do::Start { .. }) => {}
                Ok(Do::Pause(p)) => if let Some(t) = &mut take { t.paused = p },
                Ok(Do::Stop) => if let Some(t) = take.take() { done(t) },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => { if let Some(t) = take.take() { done(t) } return }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
