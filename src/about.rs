//! 「정보」 창 — 이름·버전·만든 사람·라이선스와 새 버전 확인. 여러 프로그램이 함께 쓰는 파일이라 공용 원본에서 고치고 옮긴다.
//!
//! 새 버전 확인부터 받아서 바꾸기까지 이 창 안에서 한다. 단추를 누르기 전에는 받지도 바꾸지도 않는다.

use crate::lang::{english, t};
use crate::tf;
use crate::update::{self, App, Fail, Files, Release, Saved};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct About<'a> {
    pub app: App,
    /// 이름 아래의 소개. 만든 사람은 따로 적는다.
    pub what: &'a str,
    pub license: &'a str,
    /// 함께 든 부품.
    pub parts: &'a str,
    pub saved: Saved,
    /// [`daily`] 가 이미 알아낸 새 버전.
    pub found: Option<Release>,
}

pub struct Outcome {
    pub saved: Saved,
    pub found: Option<Release>,
    /// 파일을 바꿨다. 부른 쪽이 `update::restart` 로 새 것을 켜고 끝낸다.
    pub replaced: bool,
}

static DAILY_FOUND: Mutex<Option<Option<Release>>> = Mutex::new(None);

/// 하루 한 번 확인. 확인되면 `h` 에 `msg` 를 보내고, 창은 [`daily_found`] 로 받는다. 접속하지 못하면 조용히 지나간다.
pub fn daily(app: App, h: HWND, msg: u32) {
    let h = h as usize;
    std::thread::spawn(move || {
        if let Ok(r) = app.check() {
            *DAILY_FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            unsafe { PostMessageW(h as HWND, msg, 0, 0) };
        }
    });
}

pub fn daily_found() -> Option<Option<Release>> {
    DAILY_FOUND.lock().unwrap_or_else(|e| e.into_inner()).take()
}

enum Answer { Checked(Result<Option<Release>, Fail>), Fetched(Result<Files, Fail>) }
/// 뒤에서 일한 결과. 창 번호를 함께 적어, 닫은 창의 늦은 답을 새 창이 받지 않게 한다.
static ANSWERS: Mutex<Vec<Answer>> = Mutex::new(Vec::new());
/// 지금 열린 창의 차례 번호. 닫은 창이 시킨 일의 답은 버린다(창 번호는 윈도가 다시 쓴다).
static TURN: AtomicUsize = AtomicUsize::new(0);

const BACK: u32 = 0x202020;
const FIELD: u32 = 0x2B2B2B;
const TEXT: u32 = 0xE8E8E8;
const DIM: u32 = 0xA8A8A8;
const W: i32 = 440;
const PAD: i32 = 22;
const DONE: u32 = WM_APP + 7;
const GO: i32 = 601;
const DAILY: i32 = 602;
const DAILY_TEXT: i32 = 605;
const NOTE: i32 = 603;
const CHECKED: i32 = 604;

/// 바탕 붓. DC_BRUSH 는 아이콘 칸에서 흰색으로 돌아간다.
fn brush(c: u32) -> HBRUSH {
    static MADE: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());
    let mut m = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = m.iter().find(|b| b.0 == c) { return b.1 as HBRUSH }
    let b = unsafe { CreateSolidBrush(c) };
    m.push((c, b as usize));
    b
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// 실패한 이유. 한국어는 `update.rs` 에 있다(윈딕도 함께 쓰는 파일이라 그대로 둔다).
fn why(e: &Fail) -> String {
    match e {
        _ if !english() => e.korean(),
        Fail::Net(n) => format!("Could not reach GitHub ({n})."),
        Fail::Fake => "The downloaded file's signature does not match, so it was not used.".into(),
        Fail::Write(e) => format!("Could not replace the files. Your current version is unchanged.\r\n{e}"),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pressed = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Cell<i32>;
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
            let id = GetDlgCtrlID(lp as HWND);
            let back = if id == 700 { FIELD } else { BACK };
            SetTextColor(wp as HDC, if id == CHECKED { DIM } else { TEXT });
            SetBkColor(wp as HDC, back);
            return brush(back) as LRESULT;
        }
        WM_ERASEBKGND => {
            let mut r = std::mem::zeroed();
            GetClientRect(h, &mut r);
            FillRect(wp as HDC, &r, brush(BACK));
            return 1;
        }
        WM_COMMAND if !pressed.is_null() && (wp >> 16) == 0 => (*pressed).set((wp & 0xFFFF) as i32),
        WM_CLOSE if !pressed.is_null() => (*pressed).set(IDCANCEL),
        DONE | WM_TIMER if !pressed.is_null() => (*pressed).set(msg as i32),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

struct Dialog { h: HWND, dpi: i32, fonts: Vec<HFONT> }

impl Dialog {
    unsafe fn font(&mut self, size: i32, bold: bool) -> HFONT {
        let f = CreateFontW(-(size * self.dpi / 72), 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, 1, 0, 0, 5, 0, wide(t("맑은 고딕", "Segoe UI")).as_ptr());
        self.fonts.push(f);
        f
    }
    unsafe fn child(&self, class: &str, text: &str, style: u32, id: i32, r: [i32; 4], font: HFONT) -> HWND {
        let s = |v: i32| v * self.dpi / 96;
        let c = CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, s(r[0]), s(r[1]), s(r[2]), s(r[3]), self.h, id as isize as HMENU, GetModuleHandleW(null()), null());
        SendMessageW(c, WM_SETFONT, font as usize, 1);
        c
    }
    /// 글이 차지하는 높이(96dpi 기준).
    unsafe fn height(&self, s: &str, w: i32, font: HFONT) -> i32 {
        let dc = GetDC(self.h);
        let old = SelectObject(dc, font as _);
        let mut r = RECT { left: 0, top: 0, right: w * self.dpi / 96, bottom: 0 };
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        SelectObject(dc, old);
        ReleaseDC(self.h, dc);
        r.bottom * 96 / self.dpi + 3
    }
    unsafe fn set(&self, id: i32, s: &str) { SetWindowTextW(GetDlgItem(self.h, id), wide(s).as_ptr()); }
    unsafe fn enable(&self, id: i32, on: bool) { EnableWindow(GetDlgItem(self.h, id), on as i32); }
    fn behind(&self, work: impl FnOnce() -> Answer + Send + 'static) {
        let (h, turn) = (self.h as usize, TURN.load(Ordering::Relaxed));
        std::thread::spawn(move || {
            let a = work();
            let mut q = ANSWERS.lock().unwrap_or_else(|e| e.into_inner());
            if TURN.load(Ordering::Relaxed) != turn { return }
            q.push(a);
            drop(q);
            unsafe { PostMessageW(h as HWND, DONE, 0, 0) };
        });
    }
}

/// 라이선스 글의 문단 안 줄바꿈을 창 너비에 맞게 푼다.
fn flow(s: &str) -> String {
    s.replace("\r\n", "\n").trim().replace("\n\n", "\r").replace('\n', " ").replace('\r', "\r\n\r\n")
}

pub fn show(owner: HWND, a: About) -> Outcome {
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = wide("AppKitAbout");
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&c);
        let name = t(a.app.get("name"), a.app.get("name_en"));
        let h = CreateWindowExW(WS_EX_DLGMODALFRAME, class.as_ptr(), wide(t("정보", "About")).as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, 0, 0, 10, 10, owner, null_mut(), inst, null());
        let pressed = Box::new(Cell::new(0));
        SetWindowLongPtrW(h, GWLP_USERDATA, &*pressed as *const Cell<i32> as isize);
        DwmSetWindowAttribute(h, 20, &1i32 as *const _ as _, 4);
        let dpi = GetDpiForWindow(if owner.is_null() { h } else { owner }).max(96) as i32;
        let mut d = Dialog { h, dpi, fonts: Vec::new() };
        let (body, small, title) = (d.font(10, false), d.font(9, false), d.font(14, true));
        let full = W - PAD * 2;
        const STATIC: u32 = 0x80 | 0x2000; // SS_NOPREFIX | SS_EDITCONTROL

        let mark = d.child("STATIC", "", 0x3 | 0x40, -1, [PAD, PAD, 48, 48], body);
        SendMessageW(mark, 0x170, LoadImageW(inst, 1 as _, IMAGE_ICON, 48 * dpi / 96, 48 * dpi / 96, LR_SHARED) as usize, 0); // STM_SETICON
        d.child("STATIC", name, STATIC, -1, [PAD + 62, PAD - 2, full - 62, 28], title);
        d.child("STATIC", &format!("{} ({})", a.app.version, a.app.get("date")), STATIC, -1, [PAD + 62, PAD + 27, full - 62, 22], body);
        let what = tf!("만든 사람: 조경래\r\n{}\r\n광고와 제휴 프로그램이 없고 사용 기록을 모으지 않습니다.", "By Cho Kyoung Rae\r\n{}\r\nNo ads, no bundled software, no usage data.", a.what);
        let mut y = PAD + 62;
        let k = d.height(&what, full, body);
        d.child("STATIC", &what, STATIC, -1, [PAD, y, full, k], body);
        y += k + 10;
        let text = if a.parts.is_empty() { flow(a.license) } else { format!("{}\r\n\r\n────────\r\n\r\n{}", flow(a.license), a.parts.replace("\r\n", "\n").replace('\n', "\r\n")) };
        // 화면이 낮거나 배율이 크면 라이선스 상자를 줄여 아래 단추가 화면 안에 들게 한다.
        let mut m: MONITORINFO = std::mem::zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(if owner.is_null() { h } else { owner }, MONITOR_DEFAULTTONEAREST), &mut m);
        let tall = ((m.rcWork.bottom - m.rcWork.top) * 96 / dpi - 40 - (y + 12 + 26 + 24 + 66 + 32 + PAD - 4)).clamp(60, 180);
        let edit = d.child("EDIT", &text, WS_TABSTOP | WS_BORDER | WS_VSCROLL | (ES_MULTILINE | ES_READONLY) as u32, 700, [PAD, y, full, tall], small);
        SetWindowTheme(edit, wide("DarkMode_Explorer").as_ptr(), null());
        y += tall + 12;
        // 어두운 모양에서는 확인란의 글이 검게 나오므로 글을 따로 놓는다. 글을 눌러도 바뀐다.
        let daily = t("하루에 한 번 새 버전 확인(깃허브에 접속합니다)", "Check for a new version once a day (connects to GitHub)");
        let check = d.child("BUTTON", daily, WS_TABSTOP | BS_AUTOCHECKBOX as u32, DAILY, [PAD, y + 1, 14, 20], body);
        SetWindowTheme(check, wide("DarkMode_Explorer").as_ptr(), null());
        d.child("STATIC", daily, STATIC | 0x100, DAILY_TEXT, [PAD + 22, y, full - 22, 22], body); // SS_NOTIFY
        SendMessageW(check, BM_SETCHECK, a.saved.daily as usize, 0);
        y += 26;
        let last = |s: &str| if s.is_empty() { String::new() } else { tf!("마지막으로 확인한 날: {s}", "Last checked: {s}") };
        d.child("STATIC", &last(&a.saved.checked), STATIC, CHECKED, [PAD, y, full, 20], small);
        y += 24;
        d.child("STATIC", "", STATIC, NOTE, [PAD, y, full, 60], body);
        y += 66;
        let button = |s: &str, id: i32, x: i32, w: i32, main: bool| {
            let b = d.child("BUTTON", s, WS_TABSTOP | if main { BS_DEFPUSHBUTTON as u32 } else { 0 }, id, [x, y, w, 32], body);
            SetWindowTheme(b, wide("DarkMode_Explorer").as_ptr(), null());
            b
        };
        let go = button(t("새 버전 확인", "Check now"), GO, W - PAD - 88 - 8 - 140, 140, true);
        button(t("닫기", "Close"), IDCANCEL, W - PAD - 88, 88, false);
        y += 32 + PAD - 4;

        let mut r = RECT { left: 0, top: 0, right: W * dpi / 96, bottom: y * dpi / 96 };
        AdjustWindowRectExForDpi(&mut r, GetWindowLongW(h, GWL_STYLE) as u32, 0, WS_EX_DLGMODALFRAME, dpi as u32);
        let (w, k) = (r.right - r.left, r.bottom - r.top);
        let (work, mut over) = (m.rcWork, m.rcWork);
        if !owner.is_null() && IsIconic(owner) == 0 { GetWindowRect(owner, &mut over); }
        let x = ((over.left + over.right - w) / 2).min(work.right - w).max(work.left);
        let y = ((over.top + over.bottom - k) / 2).min(work.bottom - k).max(work.top);
        SetWindowPos(h, null_mut(), x, y, w, k, SWP_NOZORDER | SWP_NOACTIVATE);

        let mut out = Outcome { saved: a.saved, found: a.found, replaced: false };
        let news = |r: &Release| {
            d.set(NOTE, &tf!("새 버전 {} ({})이 나왔습니다. 지금 버전은 {}입니다.\r\n받아서 바꾸면 프로그램이 다시 켜집니다.", "Version {} ({}) is available. You have {}.\r\nThe program restarts after updating.", r.version, r.date, a.app.version));
            d.set(GO, t("받아서 바꾸기", "Update now"));
        };
        match (&out.found, out.saved.waiting(&a.app)) {
            (Some(r), _) => news(r),
            (None, Some(v)) => d.set(NOTE, &tf!("새 버전 {v} 있음. 「새 버전 확인」을 누르면 받을 수 있습니다.", "Version {v} is available. Press \"Check now\" to get it.")),
            _ => {}
        }
        if !owner.is_null() { EnableWindow(owner, 0); }
        ShowWindow(h, SW_SHOW);
        SetFocus(go);

        let mut msg: MSG = std::mem::zeroed();
        loop {
            while pressed.get() == 0 {
                if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                    PostQuitMessage(msg.wParam as i32);
                    pressed.set(IDCANCEL);
                } else if IsDialogMessageW(h, &msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            match pressed.replace(0) {
                IDCANCEL => break,
                DAILY => out.saved.daily = SendMessageW(check, BM_GETCHECK, 0, 0) == 1,
                DAILY_TEXT => { SendMessageW(check, 0xF5, 0, 0); out.saved.daily = SendMessageW(check, BM_GETCHECK, 0, 0) == 1 } // BM_CLICK
                GO => {
                    d.enable(GO, false);
                    let app = a.app;
                    match out.found.clone() {
                        None => { d.set(NOTE, t("확인하는 중입니다…", "Checking…")); d.behind(move || Answer::Checked(app.check())) }
                        Some(r) => { d.set(NOTE, t("받는 중입니다…", "Downloading…")); SetTimer(h, 1, 300, None); d.behind(move || Answer::Fetched(app.download(&r))) }
                    }
                }
                n if n == WM_TIMER as i32 => d.set(NOTE, &tf!("받는 중입니다… {:.1}MB", "Downloading… {:.1}MB", update::GOT.load(Ordering::Relaxed) as f64 / 1048576.)),
                n if n == DONE as i32 => {
                    let mine = std::mem::take(&mut *ANSWERS.lock().unwrap_or_else(|e| e.into_inner()));
                    for answer in mine {
                        KillTimer(h, 1);
                        d.enable(GO, true);
                        let r = match answer {
                            Answer::Checked(Ok(r)) => {
                                out.saved.learn(&r);
                                d.set(CHECKED, &last(&out.saved.checked));
                                match &r { Some(r) => news(r), None => d.set(NOTE, t("지금 버전이 가장 새 버전입니다.", "You have the latest version.")) }
                                out.found = r;
                                Ok(())
                            }
                            Answer::Checked(Err(e)) => Err(e),
                            Answer::Fetched(f) => f.and_then(|f| update::replace(&f)).map(|_| out.replaced = true),
                        };
                        if let Err(e) = r { d.set(NOTE, &why(&e)) }
                        SetFocus(go);
                    }
                    if out.replaced { break }
                }
                _ => {}
            }
        }
        if !owner.is_null() { EnableWindow(owner, 1); }
        {
            let mut q = ANSWERS.lock().unwrap_or_else(|e| e.into_inner());
            TURN.fetch_add(1, Ordering::Relaxed);
            q.clear();
        }
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        DestroyWindow(h);
        for f in d.fonts { DeleteObject(f as _); }
        out
    }
}
