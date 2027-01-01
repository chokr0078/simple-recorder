"""정보 창과 업데이트를 진짜 창으로 검사한다. 받는 곳은 시험 폴더라 인터넷에 나가지 않는다.   python -X utf8 tests/about_check.py <빈 폴더>
여러 프로그램이 함께 쓰는 파일이라 공용 원본에서 고치고 옮긴다. 먼저 tools/make_dist.py 를 하고, 서명 열쇠가 있어야 한다.
창 메시지만 보내므로 쓰던 마우스와 키보드를 건드리지 않는다. dist 의 사본으로 하므로 쓰던 프로그램은 바뀌지 않는다."""
import atexit, ctypes, hashlib, os, pathlib, shutil, subprocess, sys, time
from ctypes import wintypes as W
from PIL import Image
R = pathlib.Path(__file__).resolve().parent.parent; sys.path.insert(0, str(R / 'tools'))
import make_release as rel
CASE = {'SimplePlayer': ('SimplePlayer', 'SIMPLEPLAYER_DATA', '설정.txt', None), 'DapumZip': ('DapumZipMain', 'DAPUMZIP_DATA', '업데이트.txt', 107), 'SimpleFind': ('SimpleFindWindow', 'SIMPLE_FIND_DATA', 'settings.txt', 107), 'SimpleRecorder': ('SimpleRecorder', 'SIMPLERECORDER_DATA', '설정.txt', None),
        'SimpleReader': ('SimpleReader-{DATA}', 'SIMPLE_READER_DIR', '설정.txt', -900), 'SimpleMemo': ('SimpleMemoList', 'SIMPLE_MEMO_DIR', '설정.txt', -900)}      # 음수는 메뉴를 거치지 않고 정보 창을 바로 여는 명령
MAIN, ENV, SAVED, MORE = CASE[rel.APP['id']]; FIRST = ['/list'] if rel.APP['id'] == 'SimpleMemo' else []      # 메모 창 없이 목록만 띄운다
OUT = pathlib.Path(sys.argv[1]).resolve(); DATA = OUT / 'data'; NEW = OUT / 'release'; HOME = OUT / 'app'; MAIN = MAIN.format(DATA=DATA)[:250]
for d in (DATA, NEW): d.mkdir(parents=True)
shutil.copytree(rel.DIST, HOME, ignore=shutil.ignore_patterns('data', '설정.txt', 'SimpleFind-data'))      # 심플찾기가 모아 둔 문서의 글은 읽지 않는다
if rel.APP['id'] == 'SimpleFind': (OUT / 'empty').mkdir(); (DATA / SAVED).write_text(f'root={OUT / "empty"}\n', 'utf-8')      # 찾을 곳을 정해 두어야 처음 묻는 창이 뜨지 않는다
EXE = HOME / next(iter(rel.FILES.values())); u, g, k = ctypes.WinDLL('user32'), ctypes.WinDLL('gdi32'), ctypes.WinDLL('kernel32')
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); Z, L, V = ctypes.c_size_t, ctypes.c_ssize_t, ctypes.c_void_p
for f, r, a in [(u.FindWindowExW, W.HWND, [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]), (u.GetDlgItem, W.HWND, [W.HWND, W.INT]), (u.SendMessageW, L, [W.HWND, W.UINT, Z, V]), (u.PostMessageW, W.BOOL, [W.HWND, W.UINT, Z, L]), (u.IsWindowEnabled, W.BOOL, [W.HWND]),
                (u.GetWindowRect, W.BOOL, [W.HWND, V]), (u.PrintWindow, W.BOOL, [W.HWND, W.HDC, W.UINT]), (u.GetDC, W.HDC, [W.HWND]), (u.ReleaseDC, W.INT, [W.HWND, W.HDC]), (g.CreateCompatibleDC, W.HDC, [W.HDC]), (g.CreateCompatibleBitmap, W.HBITMAP, [W.HDC, W.INT, W.INT]),
                (g.SelectObject, W.HGDIOBJ, [W.HDC, W.HGDIOBJ]), (g.GetDIBits, W.INT, [W.HDC, W.HBITMAP, W.UINT, W.UINT, V, V, W.UINT]), (k.CreateFileW, W.HANDLE, [W.LPCWSTR, W.DWORD, W.DWORD, V, W.DWORD, W.DWORD, W.HANDLE]), (k.CloseHandle, W.BOOL, [W.HANDLE]),
                (k.OpenProcess, W.HANDLE, [W.DWORD, W.BOOL, W.DWORD]), (k.TerminateProcess, W.BOOL, [W.HANDLE, W.UINT])]: f.restype, f.argtypes = r, a
good = bad = 0
def check(n, ok, *more):
    global good, bad; good += bool(ok); bad += not ok; print('통과' if ok else '실패', n, *(more if not ok else ()), flush=True)
def until(f, sec=8):
    end = time.time() + sec
    while time.time() < end:
        if v := f(): return v
        time.sleep(.04)
def wins(cls, pid=None):
    o, h = [], None
    while h := u.FindWindowExW(None, h, cls, None):
        p = W.DWORD(); u.GetWindowThreadProcessId(W.HWND(h), ctypes.byref(p))
        if u.IsWindowVisible(W.HWND(h)) and (pid is None or p.value == pid): o.append((h, p.value))
    return o
def text(h): b = ctypes.create_unicode_buffer(20000); u.SendMessageW(h, 13, 20000, b); return b.value
def shot(h, n):
    r = W.RECT(); u.GetWindowRect(h, ctypes.byref(r)); w, t = r.right - r.left, r.bottom - r.top; dc = u.GetDC(None); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, t); g.SelectObject(m, b); u.PrintWindow(h, m, 2)
    head = (ctypes.c_int32 * 10)(40, w, -t, 1 | 32 << 16); o = ctypes.create_string_buffer(w * t * 4); g.GetDIBits(m, b, 0, t, o, head, 0); Image.frombuffer('RGB', (w, t), o, 'raw', 'BGRX', 0, 1).save(OUT / f'{n}.png')
class App:
    def __init__(self, *a):
        si = subprocess.STARTUPINFO(); si.dwFlags = 1; si.wShowWindow = 4
        self.p = subprocess.Popen([str(EXE), *FIRST, *map(str, a)], env=dict(os.environ, **{ENV: str(DATA), 'APPKIT_RELEASE': str(NEW)}), startupinfo=si); self.pid = self.p.pid; atexit.register(self.p.kill); self.h = until(lambda: wins(MAIN, self.pid))[0][0]; time.sleep(.8)
    def about(self):
        """진짜 메뉴를 열어 마지막 항목을 고른다."""
        if MORE and MORE < 0:
            u.PostMessageW(self.h, 0x111, -MORE, 0); self.d = until(lambda: wins('AppKitAbout', self.pid))[0][0]; time.sleep(.2); return self.d
        for _ in range(10):     # 다른 창이 앞으로 나오면 메뉴가 닫히므로 다시 연다
            if MORE: u.PostMessageW(self.h, 0x111, MORE, u.GetDlgItem(self.h, MORE) or 0)
            else: u.PostMessageW(self.h, 0x205, 0, 100 << 16 | 100)
            until(lambda: wins('#32768', self.pid), 2); time.sleep(.6)      # 메뉴가 나타나는 동안 누른 글쇠는 사라진다
            if not wins('#32768', self.pid): continue
            for v in (0x26, 0x0D): u.PostMessageW(self.h, 0x100, v, 0); time.sleep(.2)
            if w := until(lambda: wins('AppKitAbout', self.pid), 2): self.d = w[0][0]; time.sleep(.2); return self.d
        shot(self.h, '정보 창이 열리지 않음'); raise SystemExit(f'정보 창이 열리지 않음 — 끝난 코드 {self.p.poll()}, 잠김 {not u.IsWindowEnabled(self.h)}, 이 프로그램의 창 {[(c, len(wins(c, self.pid))) for c in (MAIN, "#32768", "#32770", "AppKitAbout", "SimpleFindSetup")]}')
    def item(self, i): return u.GetDlgItem(self.d, i)
    def note(self): return text(self.item(603))
    def press(self, i): u.SendMessageW(self.item(i), 0xF5, 0, None)
    def go(self):
        """눌러서 확인이나 받기가 끝날 때까지 기다린다."""
        old = self.note(); self.press(601); until(lambda: self.note() != old or not u.IsWindowEnabled(self.item(601)), .5)      # 누른 것을 창이 받을 때까지
        until(lambda: not wins('AppKitAbout', self.pid) or u.IsWindowEnabled(self.item(601)) and '…' not in self.note()); return self.note() if wins('AppKitAbout', self.pid) else ''
    def shut(self): self.press(2); until(lambda: not wins('AppKitAbout', self.pid))
    def close(self): u.PostMessageW(self.h, 0x10, 0, 0); return until(lambda: self.p.poll() is not None)
def saved(): p = DATA / SAVED; return p.read_text('utf-8') if p.exists() else ''
def state(): return {p.relative_to(HOME).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in HOME.rglob('*') if p.is_file() and p.name != '설정.txt'}
def offer(version, change=(), id=rel.APP['id'], leave=()):
    for p in NEW.iterdir(): p.unlink()
    files = {f: (HOME / p).read_bytes() + (b'\0' if f in change else b'') for f, p in rel.FILES.items()}; rel.make(NEW, version, '2027-01-03', files, id)
    for f in leave: (NEW / f).unlink()
exe, *_, lic, readme = rel.FILES; rest = [f for f in rel.FILES if f not in (exe, lic, readme)]; first = state()

a = App(); a.about(); shot(a.d, '1 정보'); s = text(a.item(700))
check('라이선스와 부품', 'Cho Kyoung Rae' in s and '함께 든 부품' in s and 'WITHOUT WARRANTY' in s, s[:200]); check('여는 동안 본 창은 잠김', not u.IsWindowEnabled(a.h)); check('올린 것이 없으면 새 버전도 없음', '가장 새 버전' in a.go(), a.note()); check('확인한 날', time.strftime('%Y-%m-%d') in text(a.item(604)))
offer(rel.VERSION); check('같은 버전이면 새 버전이 아님', '가장 새 버전' in a.go(), a.note()); offer('0.0.1'); check('옛 버전으로 돌아가지 않음', '가장 새 버전' in a.go(), a.note())
offer('9.0.0', id='OtherApp'); check('다른 프로그램의 것은 쓰지 않음', '서명이 맞지 않아' in a.go(), a.note()); offer('9.0.0'); t = NEW / 'update.txt'; t.write_bytes(t.read_bytes().replace(b'9.0.0', b'9.0.1')); check('고친 글은 쓰지 않음', '서명이 맞지 않아' in a.go(), a.note())
u.SendMessageW(a.item(602), 0xF5, 0, None); time.sleep(.2); a.shut(); check('확인 끔', until(lambda: '새 버전 확인=끔' in saved(), 3), saved()); check('닫으면 본 창이 풀림', u.IsWindowEnabled(a.h)); a.about(); check('다시 열어도 꺼져 있음', u.SendMessageW(a.item(602), 0xF0, 0, None) == 0)
offer('9.0.0', [exe, readme], leave=rest); check('새 버전을 알림', '9.0.0' in a.go() and text(a.item(601)) == '받아서 바꾸기', a.note()); shot(a.d, '2 새 버전'); time.sleep(.5); check('누르기 전에는 그대로', state() == first)
b = (NEW / readme).read_bytes(); (NEW / readme).write_bytes(b[:-1] + b'x'); check('망가진 파일은 쓰지 않음', '서명이 맞지 않아' in a.go() and state() == first, a.note()); (NEW / readme).write_bytes(b)
(NEW / readme).unlink(); check('받다가 실패하면 그대로', '접속하지 못' in a.go() and state() == first, a.note()); (NEW / readme).write_bytes(b)
hold = k.CreateFileW(str(HOME / rel.FILES[readme]), 0x80000000, 1, None, 3, 0, None); n = a.go(); k.CloseHandle(hold); check('바꾸다 실패하면 모두 되돌림', '그대로입니다' in n and state() == first, n, state()); shot(a.d, '3 실패')
a.shut(); check('제목에 새 버전', '새 버전 9.0.0' in text(a.h), text(a.h)); a.about(); a.go(); check('옛 프로그램이 끝남', until(lambda: a.p.poll() is not None))
w = until(lambda: wins(MAIN)); time.sleep(1.2); now = state(); check('새 프로그램이 켜짐', w and w[0][1] != a.pid); check('둘만 바뀌고 나머지는 그대로', {f for f in now if now[f] != first.get(f)} == {rel.FILES[exe], rel.FILES[readme]} and now.keys() == first.keys(), now.keys() ^ first.keys())
u.PostMessageW(w[0][0], 0x10, 0, 0); until(lambda: not wins(MAIN))
a = App(); check('확인을 끄면 스스로 확인하지 않음', '새 버전' not in text(a.h)); a.close(); (DATA / SAVED).write_text(saved().replace('확인=끔', '확인=켬').replace(time.strftime('%Y-%m-%d'), '2020-01-01').replace('9.0.0', ''), 'utf-8', newline='')
offer('9.1.0', [exe]); a = App(); check('하루 한 번 스스로 확인해 제목으로 알림', until(lambda: '새 버전 9.1.0' in text(a.h)), text(a.h)); check('날짜와 버전을 적음', time.strftime('%Y-%m-%d') in saved() and '9.1.0' in saved(), saved()); check('창을 띄워 막지 않음', not wins('AppKitAbout', a.pid))
a.about(); check('정보에서 바로 받을 수 있음', text(a.item(601)) == '받아서 바꾸기'); a.shut(); a.close(); a = App(); check('같은 날 다시 켜면 제목은 그대로', '새 버전' not in text(a.h), text(a.h)); check('닫힘', a.close() and a.p.returncode == 0)
def english(n):
    """영어 화면에 한글이 남았는지, 글자가 제 칸에 다 들어가는지 본다."""
    shot(a.d, n); bad, d, h = [text(a.d)] if hangul(text(a.d)) else [], u.GetDpiForWindow(W.HWND(a.d)) / 96, None
    while h := u.FindWindowExW(a.d, h, None, None):
        t, r, k = text(h), W.RECT(), W.RECT()
        if hangul(t): bad.append(t)
        u.GetClientRect(W.HWND(h), ctypes.byref(r)); i = u.GetDlgCtrlID(W.HWND(h))
        if not t or i in (700, 602): continue      # 넘겨 보는 라이선스와, 글을 옆에 따로 둔 확인란
        dc = u.GetDC(h); old = g.SelectObject(dc, u.SendMessageW(h, 0x31, 0, None)); k.right = r.right; many = r.bottom > 30 * d and i not in (601, 2); u.DrawTextW(W.HDC(dc), t, -1, ctypes.byref(k), 0xC00 | (0x2010 if many else 0x20)); g.SelectObject(dc, old); u.ReleaseDC(h, dc)
        if k.right > r.right - (8 * d if i in (601, 2) else 0) or k.bottom > r.bottom + 1: bad.append(f'잘림 {t!r}')
    check(n, not bad, bad)
def hangul(s): return any('가' <= c <= '힣' for c in s)
os.environ['APPKIT_LANG'] = 'en'; offer(rel.VERSION); a = App(); a.about(); english('4 영어 정보'); check('영어: 가장 새 버전', 'latest version' in a.go(), a.note()); english('5 영어 확인 뒤'); offer('9.2.0', [exe]); a.go(); english('6 영어 새 버전'); check('영어: 단추', text(a.item(601)) == 'Update now')
(NEW / exe).unlink(); check('영어: 받지 못함', 'Could not reach GitHub' in a.go(), a.note()); english('7 영어 실패'); a.shut(); check('영어: 제목', 'version 9.2.0 available' in text(a.h) and not hangul(text(a.h)), text(a.h)); check('영어로 써도 설정의 낱말은 같음', '새 버전=9.2.0' in saved(), saved()); a.close()
print(f'\n통과 {good} · 실패 {bad}'); sys.exit(bool(bad))
