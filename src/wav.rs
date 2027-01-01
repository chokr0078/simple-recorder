//! 24비트 WAV 파일. 녹음하는 동안에도 머리의 길이를 자주 고쳐 적어, 프로그램이나 컴퓨터가 꺼져도 그때까지의 소리가 열린다.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// WAV 의 길이는 4바이트로 적으므로 4GB 를 넘지 못한다. 넘기 전에 새 파일로 바꾼다.
const LIMIT: u64 = 0xFFF0_0000;

pub struct Wav {
    out: BufWriter<File>,
    pub path: PathBuf,
    rate: u32,
    channels: u16,
    bytes: u64,
    /// 마지막으로 머리를 고친 때의 길이.
    marked: u64,
    limit: u64,
}

fn header(rate: u32, channels: u16, bytes: u32) -> [u8; 44] {
    let block = channels * 3;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + bytes + (bytes & 1)).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&channels.to_le_bytes());
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * block as u32).to_le_bytes());
    h[32..34].copy_from_slice(&block.to_le_bytes());
    h[34..36].copy_from_slice(&24u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&bytes.to_le_bytes());
    h
}

/// 이미 있는 파일은 건드리지 않고, 같은 이름이 있으면 「 (2)」부터 붙인다.
fn create(folder: &Path, stem: &str) -> Result<(File, PathBuf)> {
    std::fs::create_dir_all(folder)?;
    for n in 1.. {
        let path = folder.join(if n == 1 { format!("{stem}.wav") } else { format!("{stem} ({n}).wav") });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => {}
            r => return r.map(|f| (f, path)),
        }
    }
    unreachable!()
}

impl Wav {
    pub fn new(folder: &Path, stem: &str, rate: u32, channels: u16) -> Result<Wav> {
        let (file, path) = create(folder, stem)?;
        let limit = std::env::var("SIMPLERECORDER_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(LIMIT); // 시험용
        let mut w = Wav { out: BufWriter::with_capacity(1 << 16, file), path, rate, channels, bytes: 0, marked: 0, limit };
        w.out.write_all(&header(rate, channels, 0))?;
        Ok(w)
    }

    /// `x` 는 채널이 번갈아 든 -1~1.
    pub fn write(&mut self, x: &[f32]) -> Result<()> {
        for v in x {
            self.out.write_all(&to24(*v))?;
        }
        self.bytes += x.len() as u64 * 3;
        if self.bytes - self.marked >= self.rate as u64 * self.channels as u64 * 3 {
            self.mark()?;
        }
        Ok(())
    }

    pub fn full(&self, more: usize) -> bool { self.bytes + more as u64 * 3 > self.limit }

    fn mark(&mut self) -> Result<()> {
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&header(self.rate, self.channels, self.bytes as u32))?;
        self.out.seek(SeekFrom::End(0))?;
        self.marked = self.bytes;
        Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf> {
        if self.bytes & 1 == 1 {
            self.out.write_all(&[0])?;
        }
        self.mark()?;
        self.out.flush()?;
        self.out.get_ref().sync_all()?;
        Ok(self.path)
    }
}

pub fn to24(v: f32) -> [u8; 3] {
    let v = if v.is_finite() { v } else { 0. };
    let b = ((v as f64).clamp(-1., 1.) * 8_388_607.).round() as i32;
    let b = b.to_le_bytes();
    [b[0], b[1], b[2]]
}

/// 마이크의 채널을 저장할 채널로. 모노는 평균, 스테레오는 앞의 둘.
pub fn mix(x: &[f32], from: usize, stereo: bool, out: &mut Vec<f32>) {
    out.clear();
    for f in x.chunks_exact(from.max(1)) {
        if stereo {
            out.extend([f[0], *f.get(1).unwrap_or(&f[0])]);
        } else {
            out.push(f.iter().sum::<f32>() / f.len() as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples() {
        let back = |v| { let b = to24(v); i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8 };
        assert_eq!([back(0.), back(1.), back(-1.), back(2.), back(-9.), back(f32::NAN)], [0, 8_388_607, -8_388_607, 8_388_607, -8_388_607, 0]);
    }

    #[test]
    fn channels() {
        let mut o = Vec::new();
        mix(&[1., 0., 0.5, 0.5], 2, false, &mut o);
        assert_eq!(o, [0.5, 0.5]);
        mix(&[1., 0., 0.2, 0.1], 2, true, &mut o);
        assert_eq!(o, [1., 0., 0.2, 0.1]);
        mix(&[0.3], 1, true, &mut o);
        assert_eq!(o, [0.3, 0.3]);
    }

    /// 끝내지 않은 파일도 1초 전까지는 길이가 맞고, 같은 이름은 덮지 않는다.
    #[test]
    fn unfinished_and_same_name() {
        let d = std::env::temp_dir().join(format!("simplerecorder-{}", std::process::id()));
        let mut a = Wav::new(&d, "x", 100, 1).unwrap();
        a.write(&[0.25; 250]).unwrap();
        let (first, n) = (a.path.clone(), a.bytes);
        std::mem::forget(a.out.get_ref().try_clone());
        a.out.flush().unwrap();
        let b = std::fs::read(&first).unwrap();
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()) as u64, n);
        let mut c = Wav::new(&d, "x", 100, 1).unwrap();
        c.write(&[0.5; 3]).unwrap();
        let p = c.finish().unwrap();
        assert_eq!(p.file_name().unwrap(), "x (2).wav");
        let b = std::fs::read(&p).unwrap();
        assert_eq!((b.len(), u32::from_le_bytes(b[4..8].try_into().unwrap()), u32::from_le_bytes(b[40..44].try_into().unwrap())), (54, 46, 9));
        drop(a);
        for f in [first, p] { std::fs::remove_file(f).unwrap(); }
        std::fs::remove_dir(d).unwrap();
    }
}
