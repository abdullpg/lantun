"""Rebuild the logo images in ui/static/brand from <lantun-logo>: the boot screen's three layers
(app.html moves them with CSS alone) and the loading sticker.

    python scripts/brand.py        needs Playwright (with Edge) and Pillow
"""
import base64
import io
from pathlib import Path

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

root = Path(__file__).parents[1]
out = root / 'ui/static/brand'
S = 320
u = S / 216  # one logo unit, the view starting at -8

with sync_playwright() as p:
    browser = p.chromium.launch(channel='msedge')
    page = browser.new_page()
    page.set_content(f'<body style="margin:0">')
    page.add_script_tag(path=str(out / 'lantun-logo.js'))
    page.evaluate(f"document.body.innerHTML = `<lantun-logo id=x style='width:{S}px;height:{S}px'></lantun-logo>`")

    def shot(t, bare):
        url = page.evaluate("([t, bare]) => { x.toggleAttribute('bare', bare); x.setAttribute('mode', 'intro'); return x.snapshot(t); }", [t, bare])
        return Image.open(io.BytesIO(base64.b64decode(url.split(',')[1]))).convert('RGBA')

    tile = shot(0.15, False)  # the tile is up, L and ball not yet
    both = shot(2.5, True)    # at rest they don't touch, so a circle cuts them apart
    ring = Image.new('L', (S, S), 0)
    cx, cy, r = (146 + 8) * u, (70 + 8) * u, 29 * u
    ImageDraw.Draw(ring).ellipse((cx - r, cy - r, cx + r, cy + r), fill=255)
    clear = Image.new('RGBA', (S, S), (0, 0, 0, 0))
    ball = Image.composite(both, clear, ring)
    foot = Image.composite(clear, both, ring)
    for name, image in (('tile', tile), ('foot', foot), ('ball', ball)):
        image.save(out / f'splash-{name}.webp', quality=90, method=6)
        print(name, (out / f'splash-{name}.webp').stat().st_size // 1024, 'KB')

    # the sticker for big loading indicators: the loop, and its resting frame for reduced motion
    def small(mode, t):
        url = page.evaluate("([m, t]) => { x.removeAttribute('bare'); x.setAttribute('mode', m); return x.snapshot(t); }", [mode, t])
        return Image.open(io.BytesIO(base64.b64decode(url.split(',')[1]))).convert('RGBA').resize((144, 144), Image.LANCZOS)

    loop = [small('loop', i / 24) for i in range(58)]  # 2.4 s
    loop[0].save(out / 'loader.webp', save_all=True, append_images=loop[1:], duration=[42] * 57 + [6], loop=0, quality=80, method=4)
    small('still', 0).save(out / 'loader-still.webp', quality=90, method=6)
    for name in ('loader', 'loader-still'):
        print(name, (out / f'{name}.webp').stat().st_size // 1024, 'KB')
    browser.close()
