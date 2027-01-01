//! 윈도의 폴더 고르기 창.

use crate::com::{made, method, start, text, P};
use crate::{tf, wide};
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::UI::Shell::*;

const SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
const CANCELLED: i32 = 0x800704C7u32 as i32;

/// 고르지 않고 닫으면 `Ok(None)`.
pub fn folder(owner: HWND, now: &Path) -> Result<Option<String>, String> {
    let go = || unsafe {
        start();
        let d = made(|o| CoCreateInstance(&FileOpenDialog, null_mut(), CLSCTX_INPROC_SERVER, &FILE_OPEN_DIALOG, o))?;
        method::<unsafe extern "system" fn(P, u32) -> i32>(d.0, 9)(d.0, FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT);
        if let Ok(i) = made(|o| SHCreateItemFromParsingName(wide(&now.to_string_lossy()).as_ptr(), null_mut(), &SHELL_ITEM, o)) {
            method::<unsafe extern "system" fn(P, P) -> i32>(d.0, 12)(d.0, i.0);
        }
        match method::<unsafe extern "system" fn(P, HWND) -> i32>(d.0, 3)(d.0, owner) {
            CANCELLED => return Ok(None),
            hr if hr < 0 => return Err(hr),
            _ => {}
        }
        let r = made(|o| method::<unsafe extern "system" fn(P, *mut P) -> i32>(d.0, 20)(d.0, o))?;
        let mut s = null_mut();
        let hr = method::<unsafe extern "system" fn(P, i32, *mut *mut u16) -> i32>(r.0, 5)(r.0, SIGDN_FILESYSPATH, &mut s);
        if hr < 0 { Err(hr) } else { Ok(Some(text(s))) }
    };
    go().map_err(|hr: i32| tf!("폴더 고르기 창을 띄우지 못했습니다 ({:08X})", "Could not show the folder window ({:08X})", hr as u32))
}
