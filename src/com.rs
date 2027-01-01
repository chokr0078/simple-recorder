//! 윈도의 COM 물건을 번호로 부르는 작은 도구.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Com::*;

pub type P = *mut c_void;

/// 쓰고 나면 저절로 놓아주는 COM 물건.
pub struct Com(pub P);
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { method::<unsafe extern "system" fn(P) -> u32>(self.0, 2)(self.0) };
        }
    }
}

/// COM 물건의 n 번째 함수. `T` 는 그 함수의 모양과 같아야 한다.
pub unsafe fn method<T: Copy>(o: P, n: usize) -> T {
    std::mem::transmute_copy(&*(*(o as *const *const usize)).add(n))
}

pub fn start() {
    unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
}

pub fn ok(hr: i32) -> Result<(), i32> {
    if hr < 0 { Err(hr) } else { Ok(()) }
}

/// 나오는 값이 물건 하나인 부름.
pub fn made(f: impl FnOnce(*mut P) -> i32) -> Result<Com, i32> {
    let mut p = null_mut();
    ok(f(&mut p))?;
    if p.is_null() { Err(-1) } else { Ok(Com(p)) }
}

/// 윈도가 준 글을 옮기고 놓아준다.
pub unsafe fn text(s: *mut u16) -> String {
    if s.is_null() { return String::new() }
    let n = (0..).take_while(|&n| *s.add(n) != 0).count();
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
    CoTaskMemFree(s as _);
    t
}
