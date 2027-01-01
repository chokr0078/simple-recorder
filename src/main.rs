//! 심플녹음(Simple Recorder) — 마이크 소리를 압축하지 않은 WAV 로 저장하는 녹음기.
//!
//! 창은 모두 직접 그린다. 소리를 받고 쓰는 일은 `mic` 의 스레드가 하고, 여기서는 명령을 보내고 알림을 받는다.
#![windows_subsystem = "windows"]

mod about;
mod com;
mod files;
mod lang;
mod mic;
mod pick;
mod settings;
mod update;
mod wav;

use files::{Item, Play};
use lang::t;
use mic::{Capture, Do, Mic, Say};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::{Ime::ImmAssociateContext, KeyboardAndMouse::*};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// 녹음하는 스레드가 알릴 것이 있다.
const WM_SAY: u32 = WM_APP + 1;
/// 새 버전을 알아냈다.
const WM_NEWS: u32 = WM_APP + 2;
const MM_MCINOTIFY: u32 = 0x3B9;
const KIT: update::App = update::App { text: include_str!("../release/app.txt"), key: include_str!("../release/key.pub"), version: env!("CARGO_PKG_VERSION") };
/// 크기 막대와 시간을 다시 그리는 간격.
const T_TICK: usize = 1;
const TICK: u32 = 40;
/// 마이크를 꽂거나 뽑았는지, 기본 마이크가 바뀌었는지 보는 간격.
const LOOK: Duration = Duration::from_secs(2);

// 색은 0xBBGGRR.
const BACK: u32 = 0x212121;
const PANEL: u32 = 0x2D2D2D;
const OVER: u32 = 0x3C3C3C;
const BLUE: u32 = 0xB0602A;
const TEXT: u32 = 0xF0F0F0;
const DIM: u32 = 0xA0A0A0;
const OFF: u32 = 0x666666;
const RED: u32 = 0x3A3AE2;
const GREEN: u32 = 0x5AB446;
const YELLOW: u32 = 0x32B4E1;

/// 막대의 왼쪽 끝(dB). 오른쪽 끝은 0.
const FLOOR: f32 = -60.;

#[derive(Clone, Copy, PartialEq)]
enum State { Idle, On, Paused }

/// 창에서 누를 수 있는 것.
#[derive(Clone, Copy, PartialEq)]
enum Spot { None, Mic, More, Record, Stop, Hint, Folder, Row(usize), Trash(usize) }

struct App {
    main: HWND,
    cap: Option<Capture>,
    /// 표본 수와 마이크의 채널. 열기 전에는 0.
    format: (u32, u16),
    /// 고른 마이크가 없어 기본 마이크를 쓰는가 / 마이크를 열지 못한 이유 / 마지막으로 살펴본 때.
    instead: bool, trouble: Option<i32>, looked: Option<Instant>,
    state: State,
    /// 지금 쓰고 있는 파일.
    writing: Option<PathBuf>,
    /// 막대의 크기와 가장 컸던 곳(dB), 그것을 본 때.
    level: f32, hold: f32, held: Instant,
    /// 지난 3초의 가장 큰 소리를 0.5초씩.
    recent: [f32; 6], slot: Instant,
    /// 잠깐 보이는 알림과 지울 때, 좋지 않은 일인가.
    note: Option<(String, Instant, bool)>,
    folder: PathBuf, items: Vec<Item>, scroll: i32, wheel: i32,
    play: Option<Play>,
    /// 이름을 고치는 칸과 그 파일.
    edit: Option<(HWND, PathBuf)>,
    hover: Spot, pressed: Spot, tracking: bool,
    font: HFONT, small: HFONT, big: HFONT, icons: HFONT,
    stereo: bool, title: String,
    news: Option<update::Release>,
}

static mut APP: *mut App = null_mut();
fn app() -> &'static mut App { unsafe { &mut *APP } }

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// 프로그램 이름.
pub fn name() -> &'static str { t("심플녹음", "Simple Recorder") }
fn px(n: i32) -> i32 { unsafe { n * GetDpiForWindow(app().main).max(96) as i32 / 96 } }
fn clock(t: f64) -> String {
    let t = t.max(0.) as i64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}
fn db(v: f32) -> f32 { if v > 0. { (20. * v.log10()).max(FLOOR) } else { FLOOR } }
fn khz(rate: u32) -> String { format!("{}kHz", rate as f64 / 1000.) }
fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }
fn message(s: &str) { unsafe { MessageBoxW(app().main, wide(s).as_ptr(), wide(name()).as_ptr(), MB_OK); } }
fn shell(what: &str, args: &str) {
    // 시험할 때는 화면에 아무것도 열지 않고 무엇을 열려 했는지만 적는다.
    if settings::test() { let _ = std::fs::write(settings::load().folder().with_file_name("열려 한 것.txt"), what); return }
    unsafe { ShellExecuteW(app().main, null(), wide(what).as_ptr(), wide(args).as_ptr(), null(), SW_SHOWNORMAL); }
}

/// 「녹음 2026-12-31 14-05-09」
fn stem() -> String {
    let n = unsafe { let mut n = std::mem::zeroed(); GetLocalTime(&mut n); n };
    format!("{} {}-{:02}-{:02} {:02}-{:02}-{:02}", t("녹음", "Recording"), n.wYear, n.wMonth, n.wDay, n.wHour, n.wMinute, n.wSecond)
}

/// 창의 자리.
struct Layout { mic: RECT, more: RECT, time: RECT, format: RECT, meter: RECT, hint: RECT, record: RECT, stop: RECT, head: RECT, folder: RECT, list: RECT }

impl App {
    fn client(&self) -> RECT { unsafe { let mut r = std::mem::zeroed(); GetClientRect(self.main, &mut r); r } }
    fn redraw(&self) { unsafe { InvalidateRect(self.main, null(), 0); } }
    fn at(&self) -> Layout {
        let c = self.client();
        let (l, r) = (px(14), c.right - px(14));
        let row = |left, top, right, h| RECT { left, top: px(top), right, bottom: px(top + h) };
        // 자주 누르는 녹음 단추를 더 넓게 두어 옆 단추를 잘못 누르지 않게 한다.
        let mid = l + (r - l) * 3 / 5;
        Layout {
            mic: row(l, 12, r - px(40), 32), more: row(r - px(34), 12, r, 32),
            time: row(l, 52, r, 62), format: row(l, 114, r, 18),
            meter: row(l, 142, r, 16), hint: row(l, 164, r, 22),
            record: row(l, 196, mid - px(4), 42), stop: row(mid + px(4), 196, r, 42),
            head: row(l, 250, r - px(100), 24), folder: row(r - px(96), 250, r, 24),
            list: RECT { left: l, top: px(278), right: r, bottom: (c.bottom - px(8)).max(px(278)) },
        }
    }
    fn row_h(&self) -> i32 { px(30) }
    /// 듣는 파일의 막대가 시작하는 곳과 너비. 양쪽 그림과 겹치지 않아야 처음과 끝도 누를 수 있다.
    fn bar(&self) -> (i32, i32) { let l = self.at().list; (l.left + px(28), l.right - l.left - px(62)) }
    fn spot(&self, x: i32, y: i32) -> Spot {
        let a = self.at();
        let row = ((y - a.list.top + self.scroll) / self.row_h()) as usize;
        match () {
            _ if inside(&a.mic, x, y) => Spot::Mic,
            _ if inside(&a.more, x, y) => Spot::More,
            _ if inside(&a.record, x, y) => Spot::Record,
            _ if inside(&a.stop, x, y) => Spot::Stop,
            _ if inside(&a.hint, x, y) && (self.trouble == Some(mic::DENIED) || self.too_loud()) => Spot::Hint,
            _ if inside(&a.folder, x, y) => Spot::Folder,
            _ if inside(&a.list, x, y) && row < self.items.len() => if x >= a.list.right - px(34) { Spot::Trash(row) } else { Spot::Row(row) },
            _ => Spot::None,
        }
    }
    /// 녹음하기 전에 소리가 너무 큰가. 이때 막대 아래의 글을 누르면 윈도 소리 설정이 열린다.
    fn too_loud(&self) -> bool { self.state == State::Idle && self.play.is_none() && self.note.is_none() && self.trouble.is_none() && !self.instead && self.recent.iter().any(|v| *v > mic::LOUD) }
    fn say(&mut self, s: String, bad: bool) { self.note = Some((s, Instant::now() + Duration::from_secs(if bad { 15 } else { 5 }), bad)); self.redraw() }
    fn seconds(&self) -> f64 { self.cap.as_ref().map_or(0., |c| c.shared.frames.load(std::sync::atomic::Ordering::Relaxed) as f64 / self.format.0.max(1) as f64) }

    /// 쓸 마이크를 정하고, 지금 열린 것과 다르면 바꾼다. 녹음하는 동안에는 바꾸지 않는다.
    fn look(&mut self) {
        if self.state != State::Idle { return }
        self.looked = Some(Instant::now());
        // 내려 둔 창은 마이크를 놓아준다.
        if unsafe { IsIconic(self.main) } != 0 { self.cap = None; return }
        let (want, effects) = { let s = settings::load(); (s.mic, s.effects) };
        let chosen = if want.is_empty() { None } else { mic::all().into_iter().find(|m| m.id == want) };
        self.instead = !want.is_empty() && chosen.is_none();
        match chosen.or_else(mic::default) {
            Some(m) => if self.cap.as_ref().is_none_or(|c| c.mic != m || c.effects != effects) { self.open(m, effects) },
            None => { self.cap = None; self.trouble = Some(mic::NO_DEVICE); self.redraw() }
        }
    }
    fn open(&mut self, m: Mic, effects: bool) {
        self.cap = None; // 앞의 것을 먼저 닫는다
        self.format = (0, 0);
        self.trouble = None;
        (self.level, self.hold, self.recent) = (FLOOR, FLOOR, [0.; 6]);
        self.cap = Some(Capture::new(m, effects, self.main, WM_SAY));
        self.redraw();
    }

    /// 녹음 단추 — 녹음, 일시 멈춤, 계속.
    fn record(&mut self) {
        match self.state {
            State::Idle => {
                self.look();
                self.play = None;
                let Some(c) = &self.cap else { return };
                c.send(Do::Start { folder: self.folder.clone(), stem: stem(), stereo: self.stereo });
                self.state = State::On;
                self.note = None;
                self.awake(true);
            }
            s => {
                if let Some(c) = &self.cap { c.send(Do::Pause(s == State::On)) }
                self.state = if s == State::On { State::Paused } else { State::On };
            }
        }
        self.retitle();
        self.redraw();
    }
    fn stop(&mut self) {
        if self.state == State::Idle { return }
        if let Some(c) = &self.cap { c.send(Do::Stop) }
        self.note = None;
        self.idle();
    }
    fn idle(&mut self) { self.state = State::Idle; self.awake(false); self.retitle(); self.redraw() }
    /// 녹음하는 동안 컴퓨터가 잠들지 않게 한다. 화면은 꺼져도 된다.
    fn awake(&self, on: bool) { unsafe { SetThreadExecutionState(ES_CONTINUOUS | if on { ES_SYSTEM_REQUIRED } else { 0 }); } }

    fn heard(&mut self) {
        let Some(said) = self.cap.as_ref().map(|c| c.shared.said()) else { return };
        for s in said {
            match s {
                Say::Open(rate, channels) => self.format = (rate, channels),
                Say::Started(p) => self.writing = Some(p),
                Say::Saved(p, gaps, loud) => {
                    // 4GB 가 넘어 새 파일로 넘어간 때는 이미 다음 파일을 쓰고 있다.
                    if self.writing.as_deref() == Some(&*p) { self.writing = None }
                    let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    if gaps > 0 { self.say(tf!("저장했지만 소리가 끊긴 곳이 {}군데 있습니다 — {}", "Saved, but the sound was interrupted {} time(s) — {}", gaps, n), true) }
                    else if loud > 0 { self.say(tf!("저장했습니다. 소리가 너무 큰 곳이 {}군데 있습니다", "Saved, but it was too loud in {} place(s)", loud), true) }
                    else if self.trouble.is_none() { self.say(tf!("저장했습니다 — {}", "Saved — {}", n), false) }
                    self.scroll = 0;
                    self.reload();
                }
                Say::Unwritten(why) => {
                    self.writing = None;
                    self.idle();
                    self.reload();
                    self.say(t("파일에 쓰지 못했습니다", "Could not write the file").into(), true);
                    unsafe { PostMessageW(self.main, WM_SAY, 0, 0); }
                    message(&tf!("파일에 쓰지 못해 녹음을 멈췄습니다. 그때까지 녹음한 것은 폴더에 있습니다.\n\n폴더: {}\n이유: {}", "Recording stopped because the file could not be written. What was recorded until then is in the folder.\n\nFolder: {}\nReason: {}", self.folder.display(), why));
                }
                Say::Lost(e) => {
                    let (was, long) = (self.state != State::Idle, self.seconds());
                    (self.level, self.hold, self.recent) = (FLOOR, FLOOR, [0.; 6]);
                    self.cap = None;
                    self.trouble = Some(e);
                    self.format = (0, 0);
                    self.looked = Some(Instant::now());
                    if was {
                        self.idle();
                        if long > 0. { self.note = Some((tf!("마이크 연결이 끊겨 녹음을 멈췄습니다. {}까지 저장했습니다", "The microphone was disconnected. Saved up to {}", clock(long)), Instant::now() + Duration::from_secs(3600), true)) }
                        // 원고를 보고 있어도 알 수 있게 소리를 내고 작업 표시줄을 깜박인다.
                        unsafe {
                            if !settings::test() { MessageBeep(MB_ICONWARNING); }
                            FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: self.main, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 5, dwTimeout: 0 });
                        }
                    }
                    self.redraw();
                    return;
                }
            }
        }
        self.redraw();
    }

    fn reload(&mut self) {
        self.items = files::list(&self.folder, self.writing.as_deref());
        self.scroll_by(0);
        self.redraw();
    }
    fn scroll_by(&mut self, d: i32) {
        let a = self.at();
        self.scroll = (self.scroll + d).min(self.items.len() as i32 * self.row_h() - (a.list.bottom - a.list.top)).max(0);
        self.redraw();
    }

    fn tick(&mut self) {
        if self.looked.is_none_or(|t| t.elapsed() >= LOOK) { self.look() }
        if self.state == State::On { self.retitle() }
        if unsafe { IsIconic(self.main) } != 0 { return }
        let now = Instant::now();
        let peak = self.cap.as_ref().map_or(0., |c| c.shared.peak());
        self.level = db(peak).max(self.level - 1.6);
        if self.level >= self.hold || self.held.elapsed() > Duration::from_millis(1500) { (self.hold, self.held) = (self.level, now) }
        if self.slot.elapsed() > Duration::from_millis(500) { self.recent.rotate_right(1); self.recent[0] = 0.; self.slot = now }
        self.recent[0] = self.recent[0].max(peak);
        if self.note.as_ref().is_some_and(|n| n.1 < now) { self.note = None }
        let a = self.at();
        unsafe {
            InvalidateRect(self.main, &RECT { bottom: a.hint.bottom, ..a.time }, 0);
            if self.play.is_some() { InvalidateRect(self.main, &a.list, 0); }
        }
    }

    /// 막대 아래의 글과 색.
    fn hint(&self) -> (String, u32) {
        if let Some((s, _, bad)) = &self.note { return (s.clone(), if *bad { YELLOW } else { TEXT }) }
        if let Some(p) = &self.play {
            return (if p.paused { t("듣다가 멈춤 — 스페이스로 계속, Esc 로 끝", "Paused — Space to continue, Esc to stop") } else { t("듣는 중 — 파란 막대를 누르면 그곳부터, 스페이스로 멈춤, Esc 로 끝", "Playing — click the bar to jump, Space to pause, Esc to stop") }.into(), DIM);
        }
        if let Some(e) = self.trouble {
            return (match e {
                mic::NO_DEVICE => t("마이크를 찾지 못했습니다. 연결하면 저절로 나타납니다", "No microphone found. Connect one and it will appear here").into(),
                mic::DENIED => t("윈도에서 마이크 사용이 막혀 있습니다. 여기를 눌러 허용해 주세요", "Windows is blocking the microphone. Click here to allow it").into(),
                mic::BUSY => t("다른 프로그램이 마이크를 혼자 쓰고 있습니다", "Another program has exclusive use of the microphone").into(),
                e => tf!("마이크를 열지 못했습니다 ({:08X})", "Could not open the microphone ({:08X})", e as u32),
            }, YELLOW);
        }
        if self.instead { return (t("고른 마이크가 없어 윈도의 기본 마이크를 씁니다", "The chosen microphone is missing, so the Windows default is used").into(), YELLOW) }
        let top = self.recent.iter().fold(0f32, |m, v| m.max(*v));
        let many = self.cap.as_ref().map_or(0, |c| c.shared.loud.load(std::sync::atomic::Ordering::Relaxed));
        match db(top) {
            _ if self.state == State::Paused => (t("멈춰 있습니다. 「계속」을 누르면 같은 파일에 계속 녹음합니다", "Paused. Press Resume to continue in the same file").into(), DIM),
            _ if self.too_loud() => (t("소리가 너무 큽니다. 떨어져 앉거나, 여기를 눌러 크기를 낮추세요", "Too loud. Move back, or click here to lower the microphone level").into(), RED),
            d if d > -1. => (t("소리가 너무 큽니다. 조금 떨어지거나 마이크 크기를 낮추세요", "Too loud. Move back a little or lower the microphone level").into(), RED),
            _ if self.format.0 == 0 || self.state == State::Idle => (String::new(), DIM),
            d if d <= FLOOR => (t("소리가 들어오지 않습니다. 마이크가 음소거인지 보세요", "No sound. Check whether the microphone is muted").into(), YELLOW),
            d if d < -30. => (t("소리가 작습니다. 조금 더 가까이에서 말해 보세요", "Quiet. Try speaking a little closer").into(), YELLOW),
            _ if many > 0 => (tf!("소리 크기가 알맞습니다 · 너무 컸던 곳 {}군데", "The level is good · too loud {} time(s) so far", many), YELLOW),
            _ => (t("소리 크기가 알맞습니다", "The level is good").into(), GREEN),
        }
    }

    fn retitle(&mut self) {
        let s = match (self.state, &self.news) {
            (State::On, _) => format!("● {} — {}", clock(self.seconds()), name()),
            (State::Paused, _) => format!("{} {} — {}", t("멈춤", "Paused"), clock(self.seconds()), name()),
            (_, Some(r)) => tf!("{} — 새 버전 {} 있음(⋯ → 정보)", "{} — version {} available (⋯ → About)", name(), r.version),
            _ => name().into(),
        };
        if s != self.title { unsafe { SetWindowTextW(self.main, wide(&s).as_ptr()); } self.title = s }
    }

    fn fonts(&mut self) {
        unsafe {
            for f in [self.font, self.small, self.big, self.icons] { if !f.is_null() { DeleteObject(f); } }
            let face = if lang::english() { w!("Segoe UI") } else { w!("맑은 고딕") };
            let make = |size: i32, quality: u32, name| CreateFontW(-px(size), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, quality, 0, name);
            self.font = make(14, CLEARTYPE_QUALITY as u32, face);
            self.small = make(12, CLEARTYPE_QUALITY as u32, face);
            self.big = make(46, ANTIALIASED_QUALITY as u32, w!("Segoe UI"));
            self.icons = make(14, ANTIALIASED_QUALITY as u32, w!("Segoe MDL2 Assets"));
        }
    }

    unsafe fn paint(&self) {
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(self.main, &mut ps);
        let c = self.client();
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, c.right.max(1), c.bottom.max(1));
        let old = SelectObject(mem, bmp);
        let fill = |r: &RECT, c| { SetDCBrushColor(mem, c); FillRect(mem, r, GetStockObject(DC_BRUSH)); };
        let write = |s: &str, r: &RECT, font, color, how| { SelectObject(mem, font); SetTextColor(mem, color); let mut r = *r; DrawTextW(mem, wide(s).as_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | how); };
        let width = |s: &str, font| { SelectObject(mem, font); let mut a: RECT = std::mem::zeroed(); DrawTextW(mem, wide(s).as_ptr(), -1, &mut a, DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT); a.right };
        let face = |spot, on: bool| if on && self.hover == spot { OVER } else { PANEL };
        SetBkMode(mem, TRANSPARENT as i32);
        fill(&c, BACK);
        let a = self.at();
        let idle = self.state == State::Idle;

        // 마이크 이름
        fill(&a.mic, face(Spot::Mic, idle));
        write("\u{E720}", &RECT { left: a.mic.left + px(10), ..a.mic }, self.icons, DIM, DT_LEFT);
        if idle { write("\u{E70D}", &RECT { right: a.mic.right - px(10), ..a.mic }, self.icons, DIM, DT_RIGHT) }
        let who = self.cap.as_ref().map_or(t("마이크 없음", "No microphone"), |c| &c.mic.name);
        write(who, &RECT { left: a.mic.left + px(34), right: a.mic.right - px(32), ..a.mic }, self.font, if idle { TEXT } else { DIM }, DT_LEFT);
        fill(&a.more, face(Spot::More, true));
        write("\u{E712}", &a.more, self.icons, TEXT, DT_CENTER);

        // 시간
        let s = if idle { 0. } else { self.seconds() };
        write(&format!("{}.{}", clock(s), (s * 10.) as i64 % 10), &a.time, self.big, match self.state { State::On => TEXT, State::Paused => YELLOW, State::Idle => DIM }, DT_CENTER);
        // 녹음하는 동안에만 시간 왼쪽에 빨간 점을 둔다.
        if self.state == State::On { let w = width(&format!("{}.0", clock(s)), self.big); let m = (a.time.left + a.time.right) / 2; write("\u{E91F}", &RECT { left: m - w / 2 - px(28), ..a.time }, self.icons, RED, DT_LEFT) }
        if self.format.0 > 0 {
            write(&tf!("WAV · {} · 24비트 · {}{}", "WAV · {} · 24-bit · {}{}", khz(self.format.0), if self.stereo { t("스테레오", "stereo") } else { t("모노", "mono") }, if self.cap.as_ref().is_some_and(|c| c.effects) { t(" · 잡음 제거", " · noise removal") } else { "" }), &a.format, self.small, DIM, DT_CENTER);
        }

        // 소리 크기 — 알맞은 데까지 초록, 그 위로 노랑, 넘치기 바로 앞은 빨강
        let (l, w) = (a.meter.left, a.meter.right - a.meter.left);
        let x = |d: f32| l + ((d.clamp(FLOOR, 0.) - FLOOR) / -FLOOR * w as f32) as i32;
        fill(&a.meter, PANEL);
        for (from, to, color) in [(FLOOR, -9., GREEN), (-9., -3., YELLOW), (-3., 0., RED)] {
            if self.level > from { fill(&RECT { left: x(from), right: x(self.level.min(to)), ..a.meter }, if self.state == State::Paused { OFF } else { color }) }
        }
        if self.hold > FLOOR { let h = x(self.hold); fill(&RECT { left: (h - px(2)).max(l), right: h, ..a.meter }, TEXT) }
        let (hint, color) = self.hint();
        write(&hint, &a.hint, self.small, color, DT_CENTER);

        // 단추 — 그림과 글을 함께 가운데에
        let ready = self.cap.is_some() && self.trouble.is_none();
        let button = |r: &RECT, spot, on: bool, icon: &str, tint, s: &str| {
            fill(r, face(spot, on));
            let (i, w) = (px(24), width(s, self.font));
            let left = (r.left + r.right - i - w) / 2;
            write(icon, &RECT { left, ..*r }, self.icons, if on { tint } else { OFF }, DT_LEFT);
            write(s, &RECT { left: left + i, right: r.right, ..*r }, self.font, if on { TEXT } else { OFF }, DT_LEFT);
        };
        match self.state {
            State::Idle => button(&a.record, Spot::Record, ready, "\u{E91F}", RED, t("녹음", "Record")),
            State::On => button(&a.record, Spot::Record, true, "\u{E769}", TEXT, t("일시 멈춤", "Pause")),
            State::Paused => button(&a.record, Spot::Record, true, "\u{E768}", TEXT, t("계속", "Resume")),
        }
        button(&a.stop, Spot::Stop, !idle, "\u{E71A}", TEXT, t("끝내고 저장", "Stop and save"));

        // 녹음한 파일
        write(&self.folder.file_name().unwrap_or(self.folder.as_os_str()).to_string_lossy(), &a.head, self.small, DIM, DT_LEFT);
        write(t("폴더 열기", "Open folder"), &a.folder, self.small, if self.hover == Spot::Folder { TEXT } else { DIM }, DT_RIGHT);
        if self.items.is_empty() { write(t("녹음한 파일이 여기에 나옵니다", "Your recordings will appear here"), &RECT { bottom: a.list.bottom.min(a.list.top + px(60)), ..a.list }, self.small, OFF, DT_CENTER) }
        IntersectClipRect(mem, a.list.left, a.list.top, a.list.right, a.list.bottom);
        let h = self.row_h();
        for (i, f) in self.items.iter().enumerate().skip((self.scroll / h) as usize).take(((a.list.bottom - a.list.top) / h + 2) as usize) {
            let top = a.list.top + i as i32 * h - self.scroll;
            let r = RECT { top, bottom: top + h - px(2), ..a.list };
            fill(&r, if idle && [Spot::Row(i), Spot::Trash(i)].contains(&self.hover) { OVER } else { PANEL });
            let on = self.play.as_ref().filter(|p| p.path == f.path);
            let at = on.map(|p| p.at());
            if let (Some(p), Some(at)) = (on, at) { let (l, w) = self.bar(); fill(&RECT { left: l, right: l + ((at / p.len.max(0.001)).clamp(0., 1.) * w as f64) as i32, ..r }, BLUE) }
            let len = match at { Some(at) => format!("{} / {}", clock(at), clock(f.secs)), None => clock(f.secs) };
            let w = width(&len, self.small);
            write(if on.is_some_and(|p| !p.paused) { "\u{E769}" } else { "\u{E768}" }, &RECT { left: r.left + px(10), ..r }, self.icons, if idle { TEXT } else { OFF }, DT_LEFT);
            write("\u{E74D}", &RECT { left: r.right - px(34), ..r }, self.icons, match self.hover { Spot::Trash(n) if n == i && idle => TEXT, _ if idle => DIM, _ => OFF }, DT_CENTER);
            write(&len, &RECT { right: r.right - px(46), ..r }, self.small, DIM, DT_RIGHT);
            // 긴 이름은 가운데를 줄인다. 끝에 적은 번호로 구별하는 일이 많다.
            let (mut name, room) = (f.name(), r.right - w - px(56) - r.left - px(34));
            if width(&name, self.small) > room {
                let c: Vec<char> = name.chars().collect();
                let cut = |head: usize| { let tail = (c.len() / 2).min(10); format!("{}…{}", c[..head].iter().collect::<String>(), c[c.len() - tail..].iter().collect::<String>()) };
                let (mut lo, mut hi) = (0, c.len());
                while lo + 1 < hi { let m = (lo + hi) / 2; if width(&cut(m), self.small) <= room { lo = m } else { hi = m } }
                name = cut(lo);
            }
            write(&name, &RECT { left: r.left + px(34), right: r.right - w - px(56), ..r }, self.small, if idle { TEXT } else { DIM }, DT_LEFT);
        }
        SelectClipRgn(mem, null_mut());
        // 목록이 넘치면 오른쪽에 지금 보는 곳을 가는 막대로 보인다.
        let (all, view) = (self.items.len() as i32 * h, a.list.bottom - a.list.top);
        if all > view && view > 0 {
            let (long, x) = ((view as i64 * view as i64 / all as i64) as i32, a.list.right + px(5));
            let top = a.list.top + (self.scroll as i64 * view as i64 / all as i64) as i32;
            fill(&RECT { left: x, top, right: x + px(3), bottom: (top + long.max(px(16))).min(a.list.bottom) }, OFF);
        }
        BitBlt(dc, ps.rcPaint.left, ps.rcPaint.top, ps.rcPaint.right - ps.rcPaint.left, ps.rcPaint.bottom - ps.rcPaint.top, mem, ps.rcPaint.left, ps.rcPaint.top, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        EndPaint(self.main, &ps);
    }

    fn listen(&mut self, i: usize) {
        let Some((p, secs)) = self.items.get(i).map(|f| (f.path.clone(), f.secs)) else { return };
        self.play = None;
        self.note = None;
        if self.state == State::Idle {
            self.play = Play::new(&p, secs, self.main);
            if self.play.is_none() { self.say(t("이 파일은 여기서 들을 수 없습니다", "This file cannot be played here").into(), true) }
        }
        self.redraw();
    }

    /// 목록의 파일을 누른 일. 듣고 있는 파일이면 그림은 멈추기·계속, 나머지는 누른 곳으로 가기다.
    fn press(&mut self, i: usize, x: i32) {
        let (from, wide) = self.bar();
        match self.play.as_mut().filter(|p| self.items.get(i).is_some_and(|f| f.path == p.path)) {
            Some(p) => if x < from { p.pause() } else { p.go((x - from) as f64 / wide.max(1) as f64 * p.len) },
            None => self.listen(i),
        }
        self.redraw();
    }

    /// 이름을 고치는 칸을 그 파일 위에 낸다.
    fn rename(&mut self, i: usize) {
        self.renamed(true);
        if self.state != State::Idle { return }
        let Some((p, n)) = self.items.get(i).map(|f| (f.path.clone(), f.name())) else { return };
        let (l, h) = (self.at().list, self.row_h());
        let top = i as i32 * h - self.scroll;
        self.scroll_by(if top < 0 { top } else { (top + h - (l.bottom - l.top)).max(0) });
        let top = l.top + i as i32 * h - self.scroll;
        unsafe {
            let e = CreateWindowExW(0, w!("EDIT"), wide(&n).as_ptr(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32, l.left + px(30), top + px(4), l.right - l.left - px(34), h - px(10), self.main, null_mut(), GetModuleHandleW(null()), null());
            SendMessageW(e, WM_SETFONT, self.small as usize, 1);
            SendMessageW(e, 0xC5, 180, 0); // EM_LIMITTEXT
            SetWindowSubclass(e, Some(edit_proc), 1, 0);
            self.edit = Some((e, p));
            SetFocus(e);
            SendMessageW(e, 0xB1, 0, -1); // EM_SETSEL
        }
        self.redraw();
    }
    /// 이름 고치기를 끝낸다. `keep` 이 거짓이면 그만둔다.
    fn renamed(&mut self, keep: bool) {
        // 칸을 없애면 초점을 잃었다는 신호가 다시 오므로 먼저 꺼낸다.
        let Some((e, p)) = self.edit.take() else { return };
        let mut b = [0u16; 400];
        let n = unsafe { GetWindowTextW(e, b.as_mut_ptr(), 400) } as usize;
        unsafe { DestroyWindow(e); SetFocus(self.main); }
        let to = String::from_utf16_lossy(&b[..n]);
        if keep && !to.trim().is_empty() && p.file_stem().is_none_or(|s| s.to_string_lossy() != to.trim()) {
            if self.play.as_ref().is_some_and(|x| x.path == p) { self.play = None }
            if let Err(e) = files::rename(&p, &to) { self.say(e.into(), true) }
            self.reload();
        }
        self.redraw();
    }

    /// 물어보고 휴지통으로 보낸다. 녹음하는 동안에는 하지 않는다.
    fn trash(&mut self, i: usize) {
        if self.state != State::Idle { return }
        let Some((p, n)) = self.items.get(i).map(|f| (f.path.clone(), f.name())) else { return };
        let ask = tf!("이 녹음을 휴지통으로 보낼까요?\n\n{}", "Move this recording to the Recycle Bin?\n\n{}", n);
        if unsafe { MessageBoxW(self.main, wide(&ask).as_ptr(), wide(name()).as_ptr(), MB_YESNO) } != IDYES { return }
        // 묻는 동안 다른 파일을 듣거나 목록이 바뀔 수 있어 경로로 본다.
        if self.play.as_ref().is_some_and(|x| x.path == p) { self.play = None }
        match files::trash(&p, self.main) {
            Some(true) => self.say(tf!("지웠습니다 — {}", "Deleted — {}", n), false),
            Some(false) => {}
            None => self.say(t("지우지 못했습니다. 다른 프로그램이 쓰고 있는지 보세요", "Could not delete it. Another program may be using it").into(), true),
        }
        self.reload();
    }

    fn keep_place(&self) {
        unsafe {
            let mut p: WINDOWPLACEMENT = std::mem::zeroed();
            p.length = size_of::<WINDOWPLACEMENT>() as u32;
            if IsIconic(self.main) != 0 || IsZoomed(self.main) != 0 || GetWindowPlacement(self.main, &mut p) == 0 { return }
            let mut r = std::mem::zeroed();
            GetWindowRect(self.main, &mut r);
            settings::change(|s| s.place = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]));
        }
    }
}

/// 메뉴와 묻는 창이 떠 있는 동안에도 녹음과 다른 일이 돌아가므로, 끝난 뒤에 app() 을 새로 부른다.
unsafe fn track(m: HMENU, hwnd: HWND, under: Option<RECT>) -> usize {
    let mut p = std::mem::zeroed();
    GetCursorPos(&mut p);
    if let Some(r) = under { p = POINT { x: r.left, y: r.bottom }; ClientToScreen(hwnd, &mut p); }
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, null());
    DestroyMenu(m);
    n as usize
}
unsafe fn put(m: HMENU, id: usize, s: &str, on: bool, checked: bool) {
    // 메뉴에서 & 는 밑줄이라 마이크 이름의 것은 바꿔 적는다.
    AppendMenuW(m, MF_STRING | if on { 0 } else { MF_GRAYED } | if checked { MF_CHECKED } else { 0 }, id, wide(&s.replace('&', "&&")).as_ptr());
}

unsafe fn mic_menu(hwnd: HWND) {
    if app().state != State::Idle { return }
    let (m, all, want) = (CreatePopupMenu(), mic::all(), settings::load().mic);
    let usual = mic::default().map_or(t("윈도의 기본 마이크", "Windows default").to_string(), |d| tf!("윈도의 기본 마이크 — {}", "Windows default — {}", d.name));
    put(m, 1, &usual, true, want.is_empty());
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    for (i, x) in all.iter().enumerate() { put(m, 10 + i, &x.name, true, x.id == want) }
    if all.is_empty() { put(m, 2, t("연결된 마이크가 없습니다", "No microphone is connected"), false, false) }
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    put(m, 3, t("윈도 소리 설정…", "Windows sound settings…"), true, false);
    match track(m, hwnd, Some(app().at().mic)) {
        1 => settings::change(|s| s.mic.clear()),
        3 => shell("ms-settings:sound", ""),
        n if n >= 10 => settings::change(|s| s.mic = all[n - 10].id.clone()),
        _ => return,
    }
    app().look();
    app().redraw();
}

unsafe fn menu(hwnd: HWND, row: Option<usize>, under: Option<RECT>) {
    let (m, idle) = (CreatePopupMenu(), app().state == State::Idle);
    let line = || { AppendMenuW(m, MF_SEPARATOR, 0, null()); };
    let file = row.and_then(|i| app().items.get(i)).map(|f| f.path.clone());
    if file.is_some() {
        put(m, 1, t("듣기", "Play"), idle, false);
        put(m, 2, t("폴더에서 보기", "Show in folder"), true, false);
        put(m, 10, t("이름 바꾸기\tF2", "Rename\tF2"), idle, false);
        put(m, 7, t("휴지통으로 보내기…", "Move to Recycle Bin…"), idle, false);
        line();
    }
    put(m, 3, t("스테레오로 녹음", "Record in stereo"), idle, app().stereo);
    put(m, 6, t("윈도의 잡음 제거 쓰기", "Use Windows noise removal"), idle, settings::load().effects);
    put(m, 4, t("저장할 폴더 바꾸기…", "Change the save folder…"), idle, false);
    put(m, 5, t("항상 위에 보이기", "Always on top"), true, settings::load().top);
    line();
    put(m, 8, lang::other().0, true, false);
    // 새 버전으로 바꾸면 프로그램이 다시 켜지므로 녹음하는 동안에는 열지 않는다.
    put(m, 9, &match settings::load().update.waiting(&KIT) { Some(v) => tf!("정보 — 새 버전 {v} 있음…", "About — version {v} available…"), None => t("정보…", "About…").into() }, idle, false);
    match track(m, hwnd, under) {
        1 => if let Some(i) = file.and_then(|f| app().items.iter().position(|x| x.path == f)) { app().play = None; app().listen(i) },
        2 => if let Some(f) = file { shell("explorer.exe", &format!("/select,\"{}\"", f.display())) },
        7 => if let Some(i) = file.and_then(|f| app().items.iter().position(|x| x.path == f)) { app().trash(i) },
        10 => if let Some(i) = file.and_then(|f| app().items.iter().position(|x| x.path == f)) { app().rename(i) },
        3 => { let a = app(); a.stereo = !a.stereo; let v = a.stereo; settings::change(|s| s.stereo = v); a.redraw() }
        4 => match pick::folder(hwnd, &app().folder) {
            Ok(Some(f)) => { let a = app(); a.play = None; a.folder = PathBuf::from(&f); a.scroll = 0; settings::change(|s| s.folder = f); a.reload() }
            Ok(None) => {}
            Err(e) => message(&e),
        },
        5 => { settings::change(|s| s.top = !s.top); on_top(hwnd) }
        6 => { settings::change(|s| s.effects = !s.effects); app().look(); app().redraw() }
        8 => {
            let (a, to) = (app(), lang::other().1);
            // 처음 폴더의 이름은 언어마다 다르다. 이미 녹음한 것이 있는 폴더는 그대로 써야 목록이 비지 않는다.
            settings::change(|s| { s.lang = to.into(); if s.folder.is_empty() && a.folder.is_dir() { s.folder = a.folder.to_string_lossy().into_owned() } });
            lang::set(to);
            a.fonts();
            if a.state == State::Idle { a.folder = settings::load().folder() }
            a.retitle();
            a.reload()
        }
        9 => about_box(hwnd),
        _ => {}
    }
}

unsafe fn on_top(h: HWND) { SetWindowPos(h, if settings::load().top { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }

fn open_folder(f: &Path) {
    let _ = std::fs::create_dir_all(f);
    shell(&f.to_string_lossy(), "");
}

unsafe fn about_box(hwnd: HWND) {
    let r = about::show(hwnd, about::About {
        app: KIT,
        what: t("마이크 소리를 압축하지 않고 저장하는 녹음기.", "A recorder that saves your microphone without compression."),
        license: include_str!("../LICENSE"),
        parts: t("함께 든 부품\n\nwindows-sys — Microsoft\nMIT 또는 Apache 2.0", "Included components\n\nwindows-sys — Microsoft\nMIT or Apache 2.0"),
        saved: settings::load().update,
        found: app().news.clone(),
    });
    settings::change(|s| s.update = r.saved);
    let a = app();
    a.news = r.found;
    a.retitle();
    if r.replaced {
        a.cap = None;
        match update::restart(&[]) {
            Ok(()) => { PostMessageW(hwnd, WM_CLOSE, 0, 0); }
            Err(_) => message(t("새 버전으로 바꿨습니다. 프로그램을 닫았다가 다시 열어 주세요.", "Updated to the new version. Please close the program and open it again.")),
        }
    }
}

/// 이름을 고치는 칸.
unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match (m, wp as u16) {
        (WM_KEYDOWN, VK_RETURN) => { app().renamed(true); 0 }
        (WM_KEYDOWN, VK_ESCAPE) => { app().renamed(false); 0 }
        (WM_CHAR, 13 | 27) => 0,
        (WM_KILLFOCUS, _) => { let r = DefSubclassProc(h, m, wp, lp); app().renamed(true); r }
        _ => DefSubclassProc(h, m, wp, lp),
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if APP.is_null() || app().main.is_null() { return DefWindowProcW(hwnd, msg, wp, lp) }
    let a = app();
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    match msg {
        WM_SAY => a.heard(),
        WM_NEWS => if let Some(r) = about::daily_found() { settings::change(|s| s.update.learn(&r)); a.news = r; a.retitle() },
        MM_MCINOTIFY => { if wp == 1 { a.play = None } a.redraw() }
        WM_TIMER if wp == T_TICK => a.tick(),
        WM_PAINT => a.paint(),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT => { SetTextColor(wp as HDC, TEXT); SetBkColor(wp as HDC, BACK); SetDCBrushColor(wp as HDC, BACK); return GetStockObject(DC_BRUSH) as LRESULT }
        WM_SIZE => { a.renamed(false); a.scroll_by(0); if wp as u32 == SIZE_MINIMIZED || a.cap.is_none() { a.looked = None } }
        WM_EXITSIZEMOVE => a.keep_place(),
        // 탐색기에서 이름을 바꾸거나 지우고 돌아왔을 때.
        WM_ACTIVATE if wp & 0xFFFF != 0 => a.reload(),
        WM_GETMINMAXINFO => { let m = &mut *(lp as *mut MINMAXINFO); (m.ptMinTrackSize.x, m.ptMinTrackSize.y) = (px(410), px(390)); }
        WM_DPICHANGED => {
            a.fonts();
            let r = &*(lp as *const RECT);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            a.redraw();
        }
        WM_MOUSEMOVE => {
            if !a.tracking {
                a.tracking = true;
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 });
            }
            let s = a.spot(x, y);
            if s != a.hover { a.hover = s; a.redraw() }
        }
        WM_MOUSELEAVE => { a.tracking = false; a.hover = Spot::None; a.redraw() }
        WM_MOUSEWHEEL => { a.renamed(true); a.wheel += (wp >> 16) as i16 as i32; let n = a.wheel / 40; a.wheel -= n * 40; let h = a.row_h(); a.scroll_by(-n * h) }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { a.renamed(true); a.pressed = a.spot(x, y); SetCapture(hwnd); }
        WM_LBUTTONUP => {
            let was = std::mem::replace(&mut a.pressed, Spot::None);
            ReleaseCapture();
            if a.spot(x, y) != was { return 0 }
            match was {
                Spot::Mic => mic_menu(hwnd),
                Spot::More => { let r = a.at().more; menu(hwnd, None, Some(r)) }
                Spot::Record => a.record(),
                Spot::Stop => a.stop(),
                Spot::Hint => shell(if a.trouble == Some(mic::DENIED) { "ms-settings:privacy-microphone" } else { "ms-settings:sound" }, ""),
                Spot::Folder => open_folder(&a.folder),
                Spot::Row(i) => a.press(i, x),
                Spot::Trash(i) => a.trash(i),
                Spot::None => {}
            }
        }
        WM_RBUTTONUP => { a.renamed(true); let row = if let Spot::Row(i) | Spot::Trash(i) = a.spot(x, y) { Some(i) } else { None }; menu(hwnd, row, None) }
        // 누르고 있는 동안 되풀이해 오는 것은 받지 않는다.
        WM_KEYDOWN if lp >> 30 & 1 == 0 => match wp as u16 {
            // 듣는 동안의 스페이스는 다른 재생기처럼 멈추기와 계속이다.
            VK_SPACE if a.play.is_some() => { if let Some(p) = &mut a.play { p.pause() } a.redraw() }
            VK_LEFT | VK_RIGHT => { if let Some(p) = &a.play { p.go(p.at() + if wp as u16 == VK_LEFT { -5. } else { 5. }) } a.redraw() }
            VK_SPACE | 0x52 => a.record(),
            0x53 if GetKeyState(VK_CONTROL as i32) < 0 => a.stop(),
            // 읽다가 잘못 건드려 녹음이 둘로 나뉘지 않게, 녹음하는 동안에는 글쇠 하나로 끝내지 않는다.
            VK_RETURN | 0x53 => match a.state {
                State::Paused => a.stop(),
                State::On => a.say(t("녹음하고 있습니다. 끝내려면 Ctrl+S 를 누르거나 단추를 누르세요", "Still recording. Press Ctrl+S or the button to stop").into(), false),
                State::Idle => {}
            },
            // 마우스가 있는 파일, 듣고 있는 파일, 가장 새 파일 차례로 고른다.
            VK_F2 => {
                let i = match a.hover { Spot::Row(i) | Spot::Trash(i) => i, _ => a.play.as_ref().and_then(|p| a.items.iter().position(|f| f.path == p.path)).unwrap_or(0) };
                a.rename(i)
            }
            VK_ESCAPE => { a.play = None; a.redraw() }
            _ => {}
        },
        WM_CLOSE => { a.keep_place(); DestroyWindow(hwnd); }
        // 윈도를 끄는 때에도 녹음하던 것을 저장한다.
        WM_ENDSESSION if wp != 0 => { a.cap = None; }
        WM_DESTROY => { a.play = None; a.cap = None; PostQuitMessage(0) }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

/// 메뉴를 어두운 색으로. 윈도가 이름을 밝히지 않은 기능이라 없으면 그냥 둔다.
unsafe fn dark_menus() {
    let ux = LoadLibraryExW(w!("uxtheme.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if ux.is_null() { return }
    if let Some(f) = GetProcAddress(ux, 135 as _) {
        let mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
        mode(2);
    }
}

/// 지난번에 둔 곳과 크기. 그 모니터가 없으면 처음 크기로 연다.
unsafe fn first_place(main: HWND, place: Option<[i32; 4]>) {
    if let Some([x, y, w, h]) = place {
        if !MonitorFromRect(&RECT { left: x + 40, top: y + 5, right: x + w - 40, bottom: y + 30 }, MONITOR_DEFAULTTONULL).is_null() {
            SetWindowPos(main, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            return;
        }
    }
    let mut r = RECT { left: 0, top: 0, right: px(440), bottom: px(480) };
    AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, GetDpiForWindow(main));
    SetWindowPos(main, null_mut(), 0, 0, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE);
}

fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    update::after(&mut args);
    let saved = settings::load();
    lang::set(&saved.lang);
    com::start();
    unsafe {
        dark_menus();
        let inst = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.hInstance = inst;
        c.style = CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW;
        c.lpfnWndProc = Some(proc);
        c.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        c.hIcon = LoadIconW(inst, 1 as _);
        c.lpszClassName = w!("SimpleRecorder");
        RegisterClassW(&c);
        let now = Instant::now();
        APP = Box::into_raw(Box::new(App {
            main: null_mut(), cap: None, format: (0, 0), instead: false, trouble: None, looked: None, state: State::Idle, writing: None,
            level: FLOOR, hold: FLOOR, held: now, recent: [0.; 6], slot: now, note: None,
            folder: saved.folder(), items: Vec::new(), scroll: 0, wheel: 0, play: None, edit: None, hover: Spot::None, pressed: Spot::None, tracking: false,
            font: null_mut(), small: null_mut(), big: null_mut(), icons: null_mut(), stereo: saved.stereo, title: String::new(), news: None,
        }));
        let a = app();
        let main = CreateWindowExW(0, w!("SimpleRecorder"), wide(name()).as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 440, 480, null_mut(), null_mut(), inst, null());
        let dark = 1i32;
        DwmSetWindowAttribute(main, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as _, 4);
        a.main = main;
        // 한글 입력 상태에서 누른 글쇠를 입력기가 가져가지 않게 한다.
        ImmAssociateContext(main, null_mut());
        a.fonts();
        first_place(main, saved.place);
        on_top(main);
        a.reload();
        ShowWindow(main, SW_SHOWNORMAL);
        SetTimer(main, T_TICK, TICK, None);
        KIT.clean();
        if settings::load().update.due(settings::test()) { about::daily(KIT, main, WM_NEWS) }
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    }
}
