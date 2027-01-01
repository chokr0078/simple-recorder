"""소개에 쓸 화면 사진. 지어낸 이름의 파일과 시험용 마이크로 찍는다.   python -X utf8 tests/screenshots.py <빈 폴더> <그림을 둘 폴더>"""
import ctypes, os, pathlib, sys, time
OUT = pathlib.Path(sys.argv[2]).resolve(); sys.argv = sys.argv[:2] + ['']
import window_check as w
from PIL import Image
def shot(a, to):
    r = w.W.RECT(); w.u.GetWindowRect(a.h, ctypes.byref(r)); W, H = r.right - r.left, r.bottom - r.top; dc = w.u.GetDC(None); m = w.g.CreateCompatibleDC(dc); b = w.g.CreateCompatibleBitmap(dc, W, H); w.g.SelectObject(m, b); w.u.PrintWindow(a.h, m, 2)
    head = (ctypes.c_int32 * 10)(40, W, -H, 1 | 32 << 16); o = ctypes.create_string_buffer(W * H * 4); w.g.GetDIBits(m, b, 0, H, o, head, 0); im = Image.frombuffer('RGB', (W, H), o, 'raw', 'BGRX', 0, 1); k = round(8 * a.s); im.crop((k, 0, W - k, H - k)).save(OUT / to, quality=90)
for lang, to, names in [('ko', 'simple-recorder.webp', ['첫째 이야기', '둘째 이야기', '마이크 시험']), ('en', 'simple-recorder-en.webp', ['Chapter 1', 'Chapter 2', 'Microphone test'])]:
    f = w.OUT / lang / ('심플녹음' if lang == 'ko' else 'Simple Recorder'); f.mkdir(parents=True)
    for i, n in enumerate(names[::-1]): (f / f'{n}.wav').write_bytes(b'RIFF' + w.struct.pack('<I', 36) + b'WAVEfmt ' + w.struct.pack('<IHHIIHH', 16, 1, 1, 48000, 144000, 3, 24) + b'data' + w.struct.pack('<I', 144000 * (12 + 171 * i))); time.sleep(.05)
    a = w.App(lang, '48000,1,0.32', APPKIT_LANG=lang); a.key(0x20); time.sleep(7.2); shot(a, to); a.close()
