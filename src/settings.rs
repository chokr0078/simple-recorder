//! 실행 파일 옆의 「설정.txt」 — 고른 마이크, 저장할 폴더, 스테레오, 항상 위, 윈도 보정, 창의 곳과 크기, 새 버전 확인, 고른 언어.

use crate::com::text;
use crate::update::Saved;
use std::path::PathBuf;
use windows_sys::Win32::UI::Shell::{FOLDERID_Music, SHGetKnownFolderPath};

#[derive(Clone, PartialEq)]
pub struct Settings {
    /// 마이크를 가리키는 윈도의 이름표. 비어 있으면 윈도의 기본 마이크.
    pub mic: String,
    /// 비어 있으면 「음악」 폴더 아래 프로그램 이름의 폴더.
    pub folder: String,
    pub stereo: bool,
    pub top: bool,
    /// 윈도의 잡음 제거 같은 보정을 거친 소리를 받는가.
    pub effects: bool,
    /// 왼쪽, 위, 너비, 높이.
    pub place: Option<[i32; 4]>,
    pub update: Saved,
    /// `ko`·`en`. 고른 적이 없으면 비어 있고 윈도 언어를 따른다.
    pub lang: String,
}

/// 시험으로 띄웠는가.
pub fn test() -> bool { std::env::var_os("SIMPLERECORDER_DATA").is_some() }

fn file() -> PathBuf {
    match std::env::var_os("SIMPLERECORDER_DATA") {
        Some(d) => PathBuf::from(d).join("설정.txt"), // 시험용
        None => std::env::current_exe().unwrap_or_default().with_file_name("설정.txt"),
    }
}

impl Settings {
    pub fn folder(&self) -> PathBuf {
        if !self.folder.is_empty() { return PathBuf::from(&self.folder) }
        let music = match std::env::var_os("SIMPLERECORDER_DATA") {
            Some(d) => PathBuf::from(d), // 시험용
            None => unsafe {
                let mut s = std::ptr::null_mut();
                SHGetKnownFolderPath(&FOLDERID_Music, 0, std::ptr::null_mut(), &mut s);
                match text(s) { t if t.is_empty() => std::env::current_exe().unwrap_or_default().parent().map(|p| p.into()).unwrap_or_default(), t => PathBuf::from(t) }
            },
        };
        music.join(crate::name())
    }
}

pub fn load() -> Settings {
    let s = std::fs::read_to_string(file()).unwrap_or_default();
    let get = |k: &str| s.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix(k)).unwrap_or("").trim().to_string();
    let place: Vec<i32> = get("창=").split(',').filter_map(|v| v.trim().parse().ok()).collect();
    Settings {
        mic: get("마이크="),
        folder: get("폴더="),
        stereo: get("스테레오=") == "켬",
        top: get("항상 위=") == "켬",
        effects: get("윈도 보정=") == "켬",
        place: place.try_into().ok(),
        update: Saved { daily: get("새 버전 확인=") != "끔", checked: get("확인한 날="), noticed: get("새 버전=") },
        lang: get("언어="),
    }
}

/// 창이 여럿일 때 서로의 것을 지우지 않도록 바뀐 것만 고쳐 적는다. 적지 못해도 녹음은 그대로 한다.
pub fn change(f: impl FnOnce(&mut Settings)) {
    let old = load();
    let mut new = old.clone();
    f(&mut new);
    if new == old && file().exists() { return }
    let on = |b| if b { "켬" } else { "끔" };
    let u = &new.update;
    let mut text = format!("마이크={}\r\n폴더={}\r\n스테레오={}\r\n항상 위={}\r\n윈도 보정={}\r\n새 버전 확인={}\r\n확인한 날={}\r\n새 버전={}\r\n", new.mic, new.folder, on(new.stereo), on(new.top), on(new.effects), on(u.daily), u.checked, u.noticed);
    if let Some([x, y, w, h]) = new.place { text += &format!("창={x},{y},{w},{h}\r\n") }
    if !new.lang.is_empty() { text += &format!("언어={}\r\n", new.lang) }
    let tmp = file().with_extension(format!("{}.tmp", std::process::id()));
    if std::fs::write(&tmp, text).is_err() || std::fs::rename(&tmp, file()).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}
