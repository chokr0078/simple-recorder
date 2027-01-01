"""진짜 창을 띄워 녹음하고, 만들어진 파일을 읽어 검사한다.   python -X utf8 tests/window_check.py <빈 폴더> [부분 …]
부분: take · seek · name · loud · stereo · unplug · quit · split · deny · play · trash · lang · look · real (없으면 real 말고 모두). numpy·Pillow 가 있어야 한다.
real 만 진짜 마이크를 3초 쓰고, trash 는 작은 시험 파일 둘을 휴지통에 보낸다. 나머지는 440Hz 소리를 내는 시험용 마이크를 쓴다. 부분마다 폴더가 따로라 함께 돌려도 된다.
창 메시지만 보내므로 보이지 않는 데스크톱에서 돌릴 수 있다."""
import atexit, ctypes, os, pathlib, re, struct, subprocess, sys, time
import numpy as np
from ctypes import wintypes as W
from PIL import Image
ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = os.environ.get('SIMPLERECORDER_EXE', str(ROOT / 'target/release/SimpleRecorder.exe'))
OUT = pathlib.Path(sys.argv[1]).resolve(); PARTS = sys.argv[2:] or ['take', 'seek', 'name', 'loud', 'stereo', 'unplug', 'quit', 'split', 'deny', 'play', 'trash', 'lang', 'look']
u, g = ctypes.WinDLL('user32'), ctypes.WinDLL('gdi32'); u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); Z, L, V = ctypes.c_size_t, ctypes.c_ssize_t, ctypes.c_void_p
for f, r, a in [(u.FindWindowExW, W.HWND, [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]), (u.PostMessageW, W.BOOL, [W.HWND, W.UINT, Z, L]), (u.SendMessageW, L, [W.HWND, W.UINT, Z, L]), (u.GetWindowRect, W.BOOL, [W.HWND, V]), (u.GetClientRect, W.BOOL, [W.HWND, V]), (u.PrintWindow, W.BOOL, [W.HWND, W.HDC, W.UINT]),
                (u.GetDC, W.HDC, [W.HWND]), (g.CreateCompatibleDC, W.HDC, [W.HDC]), (g.CreateCompatibleBitmap, W.HBITMAP, [W.HDC, W.INT, W.INT]), (g.SelectObject, W.HGDIOBJ, [W.HDC, W.HGDIOBJ]), (g.GetDIBits, W.INT, [W.HDC, W.HBITMAP, W.UINT, W.UINT, V, V, W.UINT]), (u.GetWindowTextW, W.INT, [W.HWND, W.LPWSTR, W.INT]),
                (u.SetWindowPos, W.BOOL, [W.HWND, W.HWND] + [W.INT] * 4 + [W.UINT]), (u.ShowWindow, W.BOOL, [W.HWND, W.INT])]: f.restype, f.argtypes = r, a
good = bad = 0
def check(n, ok, *more):
    global good, bad; good += bool(ok); bad += not ok; print('통과' if ok else '실패', n, *more, flush=True)
def until(f, sec=8):
    end = time.time() + sec
    while time.time() < end:
        if v := f(): return v
        time.sleep(.03)
def tops(cls, pid):
    h = None
    while h := u.FindWindowExW(None, h, cls, None):
        p = W.DWORD(); u.GetWindowThreadProcessId(W.HWND(h), ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(W.HWND(h)): return h
def read(p):
    """머리에 적힌 대로 읽는다. 표본은 -1~1, 모양은 (길이, 채널)."""
    b = p.read_bytes(); assert b[:4] == b'RIFF' and b[8:16] == b'WAVEfmt ' and b[36:40] == b'data', b[:44]
    tag, ch, rate, _, block, bits = struct.unpack('<HHIIHH', b[20:36]); n = struct.unpack('<I', b[40:44])[0]
    assert (tag, bits, block) == (1, 24, ch * 3), (tag, bits, block)
    d = np.frombuffer(b[44:44 + n], 'u1'); d = d[:len(d) // block * block].reshape(-1, 3).astype('i4'); v = (d[:, 0] | d[:, 1] << 8 | d[:, 2] << 16); v = np.where(v >= 1 << 23, v - (1 << 24), v)
    return int(rate), (v / 8388607).reshape(-1, int(ch)), len(b) - 44 - n - (n & 1)
def breaks(x, rate):
    """440Hz 소리에서 끊긴 곳의 수. 고른 소리는 x[n+1] + x[n-1] = 2cos(w)x[n] 이다."""
    e = np.abs(x[2:] + x[:-2] - 2 * np.cos(2 * np.pi * 440 / rate) * x[1:-1]); at = np.flatnonzero(e > 1e-4); return int(len(at) > 0) + int((np.diff(at) > 10).sum())

class App:
    def __init__(self, part, fake='48000,1,0.5', setting='', **env):
        self.d = OUT / part; self.d.mkdir(parents=True, exist_ok=True); self.f = self.d / ('Simple Recorder' if env.get('APPKIT_LANG') == 'en' else '심플녹음')
        if setting: (self.d / '설정.txt').write_text(setting, 'utf8')
        e = dict(os.environ, SIMPLERECORDER_DATA=str(self.d), APPKIT_LANG='ko'); e.update(env)
        if fake: e['SIMPLERECORDER_FAKE'] = fake
        si = subprocess.STARTUPINFO(); si.dwFlags = 1; si.wShowWindow = 4
        self.p = subprocess.Popen([EXE], env=e, startupinfo=si); atexit.register(self.p.kill); self.h = until(lambda: tops('SimpleRecorder', self.p.pid)); assert self.h, '창이 뜨지 않음'; self.s = u.GetDpiForWindow(self.h) / 96; time.sleep(.6)
    def key(self, v, again=False): u.PostMessageW(self.h, 0x100, v, 1 << 30 if again else 0)
    def click(self, x, y, right=False):
        p = int(y * self.s) << 16 | int(x * self.s)
        for m in ([0x204, 0x205] if right else [0x201, 0x202]): u.PostMessageW(self.h, m, 0, p)
    def ctrl(self, v):
        me, it = ctypes.windll.kernel32.GetCurrentThreadId(), u.GetWindowThreadProcessId(W.HWND(self.h), None); on = (ctypes.c_ubyte * 256)(); on[0x11] = 0x80
        u.AttachThreadInput(me, it, True); u.SetKeyboardState(on); self.key(v); time.sleep(.2); u.SetKeyboardState((ctypes.c_ubyte * 256)()); u.AttachThreadInput(me, it, False)
    def stop(self): self.click(self.width() * .85, 217)
    def played(self, row=0):
        """듣는 줄에서 파란 막대가 찬 비율. 듣지 않으면 0."""
        x = self.shot()[int((280 + 30 * row) * self.s), int(42 * self.s):-int(48 * self.s)].astype(int); return float((np.abs(x - (42, 96, 176)).sum(1) < 12).mean())
    def yellow(self): return bool((np.abs(self.shot()[int(164 * self.s):int(186 * self.s)].astype(int) - (225, 180, 50)).sum(2) < 30).any())
    def title(self): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(self.h, b, 300); return b.value
    def wavs(self): return sorted(self.f.glob('*.wav'), key=lambda p: (p.stat().st_ctime, len(p.name), p.name)) if self.f.exists() else []
    def width(self): r = W.RECT(); u.GetClientRect(self.h, ctypes.byref(r)); return r.right / self.s
    def shot(self, n=None):
        r = W.RECT(); u.GetWindowRect(self.h, ctypes.byref(r)); w, t = r.right - r.left, r.bottom - r.top; dc = u.GetDC(None); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, t); g.SelectObject(m, b); u.PrintWindow(self.h, m, 2 | 1)
        head = (ctypes.c_int32 * 10)(40, w, -t, 1 | 32 << 16); o = ctypes.create_string_buffer(w * t * 4); g.GetDIBits(m, b, 0, t, o, head, 0); c = W.RECT(); u.GetClientRect(self.h, ctypes.byref(c)); im = Image.frombuffer('RGB', (w, t), o, 'raw', 'BGRX', 0, 1).crop((0, 0, c.right, c.bottom))
        if n: im.save(OUT / f'{n}.png')
        return np.asarray(im)
    def meter(self, a=None): a = self.shot() if a is None else a; return a[int(150 * self.s), int(14 * self.s):-int(14 * self.s)]
    def menu(self, up=0, down=0, at=(100, 100)):
        """메뉴를 열어 끝에서 `up` 번째나 앞에서 `down` 번째를 고른다."""
        for _ in range(8):
            self.click(*at, right=True)
            if not until(lambda: tops('#32768', self.p.pid), 2): continue
            time.sleep(.5)
            for _ in range(up or down): u.PostMessageW(self.h, 0x100, 0x26 if up else 0x28, 0); time.sleep(.05)
            u.PostMessageW(self.h, 0x100, 0x0D, 0); time.sleep(.3); return
        raise SystemExit('메뉴가 열리지 않음')
    def close(self): u.PostMessageW(self.h, 0x10, 0, 0); return self.p.wait(8)

def take():
    a = App('take'); check('처음에는 파일이 없음', not a.wavs() and a.title() == '심플녹음', a.title())
    m = a.meter(); green = (np.abs(m.astype(int) - (70, 180, 90)).sum(1) < 30).mean(); check('녹음하기 전에도 크기가 보임(-6dB → 90%)', .75 < green < .92, round(float(green), 2)); a.shot('녹음 전')
    a.key(0x20); a.key(0x20, True); time.sleep(2); check('누르고 있어도 한 번만', a.title().startswith('● 0:0'), a.title()); a.shot('녹음 중')
    a.key(0x20); time.sleep(1); check('일시 멈춤', a.title().startswith('멈춤 0:0'), a.title()); a.shot('일시 멈춤'); check('멈춘 동안 막대는 회색', not colored(a.meter())); a.key(0x20); time.sleep(1); a.key(0x0D); a.key(0x53); time.sleep(.3); check('녹음 중 Enter·S 로는 끝나지 않음', a.title().startswith('● 0:0'), a.title()); a.shot('녹음 중 Enter'); a.ctrl(0x53); check('Ctrl+S 로 끝남', until(lambda: a.title() == '심플녹음', 2), a.title())
    w = until(a.wavs); until(lambda: a.title() == '심플녹음'); time.sleep(.3); rate, x, more = read(w[0]); s = len(x) / rate
    check('파일 하나, 48000Hz·모노·24비트', len(w) == 1 and rate == 48000 and x.shape[1] == 1 and more == 0); check('멈춘 1초는 빠짐', 2.8 < s < 4.2, round(s, 2))
    check('이름', re.fullmatch(r'녹음 \d{4}-\d\d-\d\d \d\d-\d\d-\d\d\.wav', w[0].name), w[0].name); check('크기 그대로', abs(np.abs(x).max() - .5) < 1e-4, float(np.abs(x).max())); check('끊긴 곳은 멈춘 데뿐', breaks(x[:, 0], rate) <= 1, breaks(x[:, 0], rate)); a.shot('저장한 뒤')
    r = a.width(); a.click(r * .25, 217); time.sleep(.6); a.click(r * .75, 217); check('단추로도 녹음하고 저장', until(lambda: len(a.wavs()) == 2)); time.sleep(.3); a.key(0x20); time.sleep(.5); a.key(0x20); time.sleep(.3); a.key(0x0D); check('멈춘 때는 Enter 로 끝남', until(lambda: len(a.wavs()) == 3 and a.title() == '심플녹음', 3), a.title()); check('끝', a.close() == 0)
def colored(m): m = m.astype(int); return bool(((m.max(1) - m.min(1)) > 60).any())
def seek():
    f = OUT / 'seek/심플녹음'; fake_wav(f / '지어낸 낭독.wav', 20); a = App('seek', '48000,1,0.0003'); to = lambda k: a.click(42 + (a.width() - 90) * k, 292)
    def moving(): x = a.played(); time.sleep(.8); return a.played() - x
    a.click(200, 292); time.sleep(1); check('처음부터 들림', .02 < a.played() < .2, a.played()); to(.5); time.sleep(.3); p = a.played(); check('막대를 누르면 그곳부터', .48 < p < .58, p); check('옮긴 뒤에도 계속 들림', .02 < moving() < .09); a.shot('위치를 옮김')
    a.click(28, 292); time.sleep(.3); check('그림을 누르면 멈춤', a.played() > .5 and abs(moving()) < .005, a.played()); a.shot('듣다가 멈춤'); to(.75); time.sleep(.3); p = a.played(); check('멈춘 채로 옮김', .73 < p < .77 and abs(moving()) < .005, p)
    a.key(0x20); time.sleep(.3); check('스페이스로 계속', moving() > .02 and a.title() == '심플녹음' and len(a.wavs()) == 1, a.title()); a.key(0x20); time.sleep(.3); check('스페이스로 멈춤', a.played() > .7 and abs(moving()) < .005 and len(a.wavs()) == 1)
    p = a.played(); a.key(0x25); time.sleep(.3); q = a.played(); check('← 는 5초 뒤로', .23 < p - q < .27, p - q); a.key(0x27); time.sleep(.3); check('→ 는 5초 앞으로', .23 < a.played() - q < .27, a.played() - q); a.key(0x1B); time.sleep(.3); check('Esc 로 끝', a.played() == 0)
    a.click(200, 292); time.sleep(.3); to(.97); time.sleep(.3); check('끝 가까이로', a.played() > .94); check('끝나면 저절로 멈춤', until(lambda: a.played() == 0, 4)); a.close()
def name():
    f = OUT / 'name/심플녹음'; now = time.time()
    for i, n in enumerate('가나다'): fake_wav(f / f'지어낸 {n}.wav', 2 + i); os.utime(f / f'지어낸 {n}.wav', (now - i, now - i))
    a = App('name', '48000,1,0.0003'); edit = lambda: u.FindWindowExW(a.h, None, 'EDIT', None); there = lambda: sorted((p.stem, p.stat().st_size // 144000) for p in a.wavs())
    def put(s, key=0x0D): e = until(edit, 3); assert e, '이름 칸이 없음'; b = ctypes.create_unicode_buffer(s); u.SendMessageW(e, 0xC, 0, ctypes.addressof(b)); u.PostMessageW(e, 0x100, key, 0) if key else None; until(lambda: not edit(), 1); time.sleep(.3)
    a.key(0x71); until(edit, 3); time.sleep(.2); a.shot('이름 바꾸기'); put('3장 최종'); check('F2 로 가장 새 파일의 이름을 바꿈', there() == [('3장 최종', 2), ('지어낸 나', 3), ('지어낸 다', 4)], there())
    a.menu(down=3, at=(100, 322)); put('지어낸 다'); check('있는 파일은 덮지 않고 알림', there() == [('3장 최종', 2), ('지어낸 나', 3), ('지어낸 다', 4)] and a.yellow(), there()); a.shot('같은 이름')
    a.menu(down=3, at=(100, 322)); put('버릴 이름', 0x1B); check('Esc 로 그만둠', ('지어낸 나', 3) in there(), there()); a.menu(down=3, at=(100, 322)); put('가/나'); check('쓸 수 없는 글자', ('지어낸 나', 3) in there() and len(there()) == 3 and a.yellow(), there())
    a.menu(down=3, at=(100, 322)); put('4장', 0); a.click(200, 262); until(lambda: not edit(), 1); time.sleep(.3); check('다른 곳을 누르면 바뀜', ('4장', 3) in there(), there())
    a.click(200, 292); time.sleep(.3); a.key(0x71); until(edit, 3); time.sleep(.3); a.shot('듣는 중 이름 바꾸기'); put('3장 최종 2'); check('듣던 파일도 바뀜', ('3장 최종 2', 2) in there() and a.played() == 0, there()); a.key(0x20); time.sleep(.4); a.key(0x71); time.sleep(.3); check('녹음 중에는 바꾸지 않음', not edit() and a.title().startswith('●')); a.stop(); time.sleep(.4); a.close()
def loud():
    a = App('loud', '48000,1,0.99'); a.shot('녹음 전 큰 소리'); a.click(200, 175); f = a.d / '열려 한 것.txt'; check('너무 크다는 글을 누르면 소리 설정', until(f.exists, 2) and f.read_text('utf8') == 'ms-settings:sound'); f.unlink()
    a.key(0x20); time.sleep(1.5); a.shot('녹음 중 큰 소리'); a.click(200, 175); time.sleep(.3); check('녹음 중에는 눌러도 그대로', not f.exists() and a.title().startswith('●')); a.stop(); until(lambda: a.title() == '심플녹음'); time.sleep(.4); check('저장한 뒤 너무 컸다고 알림', a.yellow()); a.shot('큰 소리를 저장함'); a.menu(down=2); time.sleep(.4); a.shot('잡음 제거를 켬'); a.close()
def stereo():
    a = App('stereo', '44100,2,0.25'); a.menu(down=1); check('스테레오를 적어 둠', '스테레오=켬' in (a.d / '설정.txt').read_text('utf8')); a.menu(down=2); check('잡음 제거를 적어 둠', '윈도 보정=켬' in (a.d / '설정.txt').read_text('utf8')); time.sleep(.3); a.key(0x52); time.sleep(1); a.stop(); until(a.wavs); time.sleep(.5); rate, x, _ = read(a.wavs()[0])
    check('44100Hz·스테레오', rate == 44100 and x.shape[1] == 2 and len(x) > 35000, rate, x.shape); check('두 채널 모두 그대로', all(breaks(x[:, i], rate) == 0 and abs(np.abs(x[:, i]).max() - .25) < 1e-4 for i in (0, 1))); a.close()
    a = App('stereo', '48000,4,0.25', '스테레오=끔\n'); a.key(0x52); time.sleep(.8); a.key(0x52); time.sleep(.2); a.key(0x53); until(lambda: len(a.wavs()) == 2); time.sleep(.3); rate, x, _ = read(a.wavs()[1]); check('채널이 넷인 마이크도 모노로', x.shape[1] == 1 and breaks(x[:, 0], rate) == 0, x.shape); a.close()
def unplug():
    a = App('unplug'); a.key(0x20); time.sleep(1.5); (a.d / 'unplugged').touch(); check('뽑으면 멈춤', until(lambda: a.title() == '심플녹음'), a.title()); time.sleep(.3); check('뽑으면 막대를 비움', not colored(a.meter())); check('어디까지 저장했는지 알림', a.yellow()); a.shot('마이크를 뽑음'); w = a.wavs(); rate, x, more = read(w[0])
    check('그때까지 저장', len(x) / rate > 1.2 and more == 0 and breaks(x[:, 0], rate) == 0, len(x) / rate); a.key(0x20); time.sleep(.4); check('마이크가 없으면 녹음하지 않음', a.title() == '심플녹음' and len(a.wavs()) == 1, a.title())
    (a.d / 'unplugged').unlink(); time.sleep(2.6); check('다시 꽂아도 녹음할 때까지 알림이 남음', a.yellow() and colored(a.meter())); a.shot('마이크를 다시 꽂음'); a.key(0x20); time.sleep(.8); check('녹음하면 알림이 사라짐', not a.yellow()); a.stop(); check('다시 꽂으면 저절로 잡음', until(lambda: len(a.wavs()) == 2)); a.close()
    a = App('unplug', setting='마이크=fake-B\n'); a.shot('고른 마이크'); a.close(); a = App('unplug', setting='마이크=fake-Z\n'); a.shot('고른 마이크가 없음'); a.close()
def quit():
    a = App('quit'); a.key(0x20); time.sleep(1.3); check('녹음하다 닫아도 끝남', a.close() == 0); rate, x, more = read(a.wavs()[0]); check('닫을 때까지 저장', len(x) / rate > 1 and more == 0, len(x) / rate)
    a = App('quit'); a.key(0x20); time.sleep(3.5); a.p.kill(); a.p.wait(); rate, x, more = read(a.wavs()[-1]); check('갑자기 꺼져도 1.5초 안쪽만 잃음', len(x) / rate > 1.9 and breaks(x[:, 0], rate) == 0, len(x) / rate)
    a = App('quit'); u.ShowWindow(a.h, 6); time.sleep(.5); u.ShowWindow(a.h, 9); time.sleep(.8); check('내렸다 올리면 마이크를 다시 엶', (a.meter().astype(int).sum(1) > 200).mean() > .5); a.key(0x20); time.sleep(.3); u.ShowWindow(a.h, 6); time.sleep(2.5); check('내려 두어도 녹음은 계속', a.title().startswith('● 0:02') or a.title().startswith('● 0:03'), a.title()); a.close()
def split():
    a = App('split', SIMPLERECORDER_LIMIT='200000'); a.key(0x20); time.sleep(3); a.stop(); until(lambda: a.title() == '심플녹음' and all(p.stat().st_size for p in a.wavs())); time.sleep(.5); w = a.wavs(); x = [read(p)[1][:, 0] for p in w]
    check('한도를 넘으면 새 파일로', len(w) >= 2 and all(p.stat().st_size <= 200044 + 1 for p in w), [p.name for p in w]); check('파일 사이에 빠진 소리가 없음', breaks(np.concatenate(x), 48000) == 0); a.close()
def deny():
    (OUT / 'deny').mkdir(parents=True, exist_ok=True); (OUT / 'deny/file').touch(); a = App('deny', setting=f'폴더={OUT / "deny/file/x"}\n'); a.key(0x20); h = until(lambda: tops('#32770', a.p.pid)); check('쓸 수 없는 폴더면 알림', h)
    if h: u.PostMessageW(h, 0x10, 0, 0)
    check('녹음하지 않는 상태로 돌아옴', until(lambda: a.title() == '심플녹음'), a.title()); a.close()
def play():
    a = App('play', '48000,1,0.0003'); a.key(0x20); time.sleep(2.5); a.stop(); until(a.wavs); time.sleep(.6); blue = lambda: bool((np.abs(a.shot()[int(280 * a.s):int(305 * a.s)].astype(int) - (42, 96, 176)).sum(2) < 12).mean() > .1)
    check('듣기 전', not blue()); a.click(100, 290); time.sleep(1.2); check('누르면 들림', blue()); a.shot('듣기'); check('끝나면 멈춤', until(lambda: not blue(), 5)); a.click(100, 290); time.sleep(1); a.key(0x52); time.sleep(.5); check('녹음을 시작하면 듣기를 멈춤', not blue() and a.title().startswith('●')); a.stop(); time.sleep(.4); check('듣던 파일을 지울 수 있음', all(p.unlink() is None for p in a.wavs())); a.close()
def fake_wav(p, sec, size=0):
    """머리에 `sec` 초라고 적은 파일. `size` 를 주면 그 크기까지 빈 소리로 늘린다."""
    p.parent.mkdir(parents=True, exist_ok=True); n = size or 144000 * sec
    with open(p, 'wb') as f: f.write(b'RIFF' + struct.pack('<I', 36 + n) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, 48000, 144000, 3, 24) + b'data' + struct.pack('<I', n)); f.truncate(44 + n)
def trash():
    f = OUT / 'trash/심플녹음'; [fake_wav(f / f'지어낸 {n}.wav', 2) for n in '가나다']; now = time.time(); [os.utime(f / f'지어낸 {n}.wav', (now - i, now - i)) for i, n in enumerate('가나다')]
    a = App('trash', '48000,1,0.0003'); a.shot('지우기 전'); there = lambda: ''.join(n for n in '가나다' if (f / f'지어낸 {n}.wav').exists()); icon = lambda: a.click(a.width() - 14 - 17, 292); ask = lambda: until(lambda: tops('#32770', a.p.pid), 3)
    def answer(key): h = ask(); assert h, '묻는 창이 없음'; time.sleep(.2); u.PostMessageW(h, 0x111, key, 0); until(lambda: not tops('#32770', a.p.pid)); time.sleep(.6)
    icon(); answer(7); check('아니요면 그대로', there() == '가나다', there()); icon(); answer(6); check('휴지통 그림으로 지움', there() == '나다', there()); a.shot('지운 뒤')
    a.click(100, 292); time.sleep(.4); a.menu(down=4, at=(100, 292)); answer(6); check('듣던 것을 메뉴로 지움', there() == '다', there())
    lock = open(f / '지어낸 다.wav', 'rb'); icon(); answer(6); bad = until(lambda: (np.abs(a.shot()[int(164 * a.s):int(186 * a.s)].astype(int) - (225, 180, 50)).sum(2) < 30).any(), 6); check('다른 프로그램이 쓰는 것은 남고 알림', bad and there() == '다', there()); a.shot('지우지 못함'); lock.close()      # 윈도가 1초쯤 다시 해 본 뒤에 알려 준다
    a.key(0x20); time.sleep(.5); icon(); check('녹음하는 동안에는 지우지 않음', not until(lambda: tops('#32770', a.p.pid), 1) and a.title().startswith('●')); a.stop(); time.sleep(.5); a.close()
def lang():
    a = App('lang'); a.key(0x20); time.sleep(1); a.stop(); until(a.wavs); time.sleep(.5); row = lambda: bool((a.shot()[int(292 * a.s), int(200 * a.s):-int(60 * a.s)].astype(int).sum(1) > 110).mean() > .9)
    check('목록에 나옴', row()); a.menu(up=2); check('영어로 바꿔도 목록이 그대로', until(lambda: a.title() == 'Simple Recorder') and row()); a.shot('영어로 바꿈'); a.close()
    a = App('lang', APPKIT_LANG='en'); check('다시 켜도 그대로', row()); a.close()
    f = OUT / 'long' / ('긴 폴더 이름 ' * 9).strip() / ('b' * 40); fake_wav(f / '지어낸 녹음.wav', 3); a = App('lang2', '48000,1,0.0003', f'폴더={f}\n'); a.click(100, 292); time.sleep(.8)
    check('128자가 넘는 경로도 들림', len(str(f)) > 128 and bool((np.abs(a.shot()[int(280 * a.s):int(305 * a.s)].astype(int) - (42, 96, 176)).sum(2) < 12).mean() > .1), len(str(f))); a.close()
def look():
    f = OUT / 'look/심플녹음'; f.mkdir(parents=True)
    for i in range(30): (f / f'긴 이름의 녹음 파일 여행 이야기 첫째 마당을 다시 읽은 것 {i:02}.wav').write_bytes(b'RIFF' + struct.pack('<I', 36) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, 48000, 144000, 3, 24) + b'data' + struct.pack('<I', 144000 * 61 * (i + 1)))
    (f / '깨진 것.wav').write_bytes(b'RIFF'); a = App('look', '48000,1,0.99'); a.shot('큰 소리'); one = a.shot()[int(300 * a.s):]; u.PostMessageW(a.h, 0x20A, (-240 & 0xFFFF) << 16, 0); time.sleep(.2); check('바퀴로 목록 넘기기', (a.shot('목록')[int(300 * a.s):] != one).any())
    u.SetWindowPos(a.h, None, 150, 120, 10, 10, 0x14); u.SendMessageW(a.h, 0x232, 0, 0); time.sleep(.4); r = W.RECT(); u.GetWindowRect(a.h, ctypes.byref(r)); two = a.shot('가장 작게'); check('가장 작은 창에서도 두 줄이 온전히 보임', two.shape[0] >= int(336 * a.s) and all((np.abs(two[int(y * a.s), int(18 * a.s)].astype(int) - 45) < 3).all() for y in (281, 303, 311, 333)), two.shape[0] / a.s); a.close(); (a.d / '심플녹음').rename(a.d / 'Simple Recorder')
    a = App('look', '48000,1,0.02', APPKIT_LANG='en'); q = W.RECT(); u.GetWindowRect(a.h, ctypes.byref(q)); check('곳과 크기를 기억함', (r.left, r.top, r.right, r.bottom) == (q.left, q.top, q.right, q.bottom)); u.SetWindowPos(a.h, None, 0, 0, int(460 * a.s), int(520 * a.s), 0x16); a.key(0x20); time.sleep(1); check('영어 제목', a.title().endswith('Simple Recorder'), a.title()); a.shot('영어'); a.stop(); time.sleep(.4)
    a.menu(up=2); check('한국어로 바꿈', until(lambda: a.title() == '심플녹음'), a.title()); a.close()
def real():
    a = App('real', None); time.sleep(1); a.shot('진짜 마이크'); a.key(0x20); time.sleep(3); a.stop(); w = until(a.wavs); time.sleep(.5); rate, x, more = read(w[0]); d = np.abs(x).max()
    check('진짜 마이크로 녹음', 2.7 < len(x) / rate < 3.6 and more == 0, f'{rate}Hz {x.shape[1]}채널 {len(x) / rate:.2f}초'); check('소리가 들어옴', d > 0, f'가장 큰 소리 {20 * np.log10(max(d, 1e-9)):.1f}dB'); a.shot('진짜 마이크 저장'); a.close(); [p.unlink() for p in w]
if __name__ == '__main__':
    for p in PARTS: print('—', p); globals()[p]()
    print(f'통과 {good} · 실패 {bad}'); sys.exit(bool(bad))
