"""아이콘 — 마이크와 빨간 녹음 점. 회색 테두리는 어두운 배경에서 보이게 하려는 것.   python -X utf8 res/make_icon.py [보기용 png 폴더]"""
import pathlib, sys
from PIL import Image, ImageDraw
HERE = pathlib.Path(__file__).parent
im = Image.new('RGBA', (1024, 1024)); d = ImageDraw.Draw(im); W = (255, 255, 255)
d.rounded_rectangle([40, 40, 984, 984], 180, fill=(33, 33, 33), outline=(150, 156, 166), width=44)
d.rounded_rectangle([352, 170, 592, 570], 120, fill=W)
d.arc([252, 280, 692, 690], 0, 180, fill=W, width=62)
d.rectangle([441, 680, 503, 800], fill=W); d.rounded_rectangle([330, 780, 614, 846], 30, fill=W)
d.ellipse([610, 590, 890, 870], fill=(226, 58, 58), outline=(33, 33, 33), width=30)
S = [16, 20, 24, 32, 40, 48, 64, 128, 256]; small = [im.resize((s, s), Image.LANCZOS) for s in S]
small[-1].save(HERE / 'app.ico', sizes=[(s, s) for s in S], append_images=small[:-1])
if len(sys.argv) > 1:
    o = Image.new('RGB', (560, 276), (240, 240, 240)); x = 10
    for s in (256, 128, 48, 32, 16): i = small[S.index(s)]; o.paste(i, (x, 10), i); x += s + 14
    o.save(pathlib.Path(sys.argv[1]) / 'icon.png')
