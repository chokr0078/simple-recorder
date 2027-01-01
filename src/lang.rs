//! 한국어와 영어 문구. 쓰는 곳에 두 말을 나란히 적는다. 여러 프로그램이 함께 쓰는 파일이라 공용 원본에서 고치고 옮긴다.
//!
//! 쓰는 사람이 고른 언어로 나오고, 고른 적이 없으면 윈도 화면 언어를 따른다(한국어면 한국어, 아니면 영어).
//! 고른 것은 프로그램마다 제 설정에 `ko`·`en` 으로 적고, 켤 때 [`set`] 으로 알려 준다.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

/// 0 은 아직 정하지 않음, 1 은 한국어, 2 는 영어.
static NOW: AtomicU8 = AtomicU8::new(0);

/// `ko`·`en`. 그 밖의 글이나 빈 글이면 윈도 언어를 따른다.
pub fn set(lang: &str) {
    let english = match lang {
        "ko" => false,
        "en" => true,
        _ => windows_english(),
    };
    NOW.store(1 + english as u8, Relaxed);
}

/// 시험할 때는 `APPKIT_LANG` 을 `ko`·`en` 으로 주어 윈도 언어를 대신한다.
fn windows_english() -> bool {
    match std::env::var("APPKIT_LANG").as_deref() {
        Ok("ko") => false,
        Ok("en") => true,
        _ => unsafe { GetUserDefaultUILanguage() & 0x3FF != 0x12 },
    }
}

pub fn english() -> bool {
    if NOW.load(Relaxed) == 0 {
        set("");
    }
    NOW.load(Relaxed) == 2
}

/// 메뉴에 넣는 언어 바꾸기 — 바꿀 말의 이름을 그 말로 적은 것과, 설정에 적을 값. 화면의 말을 몰라도 찾을 수 있다.
pub fn other() -> (&'static str, &'static str) {
    if english() { ("한국어", "ko") } else { ("English", "en") }
}

pub fn t<'a>(ko: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { ko }
}

/// 영어의 「1 file」·「3 files」. 쓰지 않는 프로그램도 있다.
#[allow(dead_code)]
pub fn many(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// 값이 들어가는 문구 — `tf!("{n}개", "{n} files")`. 두 글 뒤의 값은 `format!` 처럼 쓴다.
#[macro_export]
macro_rules! tf {
    ($ko:literal, $en:literal $(, $v:expr)* $(,)?) => {
        if $crate::lang::english() { format!($en $(, $v)*) } else { format!($ko $(, $v)*) }
    };
}
