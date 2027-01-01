"""쓸 파일만 `dist/심플녹음` 에 모은다. 먼저 tools/build.py 를 한다. 그 안의 설정.txt 는 건드리지 않는다."""
import pathlib, shutil, subprocess, sys
R = pathlib.Path(__file__).resolve().parent.parent
if subprocess.run([sys.executable, '-X', 'utf8', R / 'tools/licenses.py', 'check']).returncode: sys.exit(1)
D = R / 'dist/심플녹음'; D.mkdir(parents=True, exist_ok=True)
for a, b in [('target/release/SimpleRecorder.exe', 'SimpleRecorder.exe'), ('LICENSE', 'LICENSE.txt'), ('release/THIRD-PARTY.txt', 'THIRD-PARTY.txt'), ('README.md', '읽어 주세요.md')]: shutil.copyfile(R / a, D / b)
print(D, *(p.name for p in sorted(D.iterdir())), sep='\n  ')
