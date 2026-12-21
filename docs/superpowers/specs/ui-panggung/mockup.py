"""All Lantun boards from one source. Static markup, so headless Chrome renders it as the canvas does."""
import math

MARK = "M43 25V144.4Q43 166 64.6 166C86 166 98 158 108 145C118 134 126 129 135.4 129C150 129 160 135 168.4 147"

# ---------- icons (one set, 1.5 stroke) ----------
P = {
    "back": "M15 6l-6 6 6 6", "fwd": "M9 6l6 6-6 6", "down": "M6 9l6 6 6-6",
    "gear": "M12 9a3 3 0 100 6 3 3 0 000-6zM12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.2 2.2M16.2 16.2l2.2 2.2M18.4 5.6l-2.2 2.2M7.8 16.2l-2.2 2.2",
    "min": "M6 12h12", "max": "M6 6h12v12H6z", "x": "M6 6l12 12M18 6L6 18",
    "search": "M11 5a6 6 0 100 12 6 6 0 000-12zM20 20l-4.6-4.6",
    "together": "M9 11a3 3 0 100-6 3 3 0 000 6zM3 19a6 6 0 0112 0M16 5.5a3 3 0 010 5.5M18 14a6 6 0 013 5",
    "shuf": "M4 7h3l10 10h3M4 17h3l3-3M14 10l3-3h3M18 4l3 3-3 3M18 14l3 3-3 3",
    "prev": "M6 5v14M19 5L9 12l10 7z", "next": "M18 5v14M5 5l10 7-10 7z",
    "pause": "M9 6v12M15 6v12", "play": "M8 5l11 7-11 7z",
    "rep": "M5 11V9a3 3 0 013-3h11l-3-3M19 13v2a3 3 0 01-3 3H5l3 3",
    "heart": "M12 20s-8-5-8-11a4.5 4.5 0 018-2.5A4.5 4.5 0 0120 9c0 6-8 11-8 11z",
    "more": "M5 12h.01M12 12h.01M19 12h.01",
    "eq": "M5 4v16M12 4v16M19 4v16M3 9h4M10 15h4M17 8h4",
    "mic": "M12 4a3 3 0 00-3 3v5a3 3 0 006 0V7a3 3 0 00-3-3zM6 11a6 6 0 0012 0M12 17v4",
    "queue": "M4 7h16M4 12h16M4 17h9",
    "vol": "M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 010 6",
    "mini": "M3 5h18v14H3zM12 12h7v5h-7z",
    "expand": "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7",
    "shrink": "M20 10h-6V4M14 10l6-6M4 14h6v6M10 14l-6 6",
    "open": "M7 6l6 6-6 6M13 6l6 6-6 6",
    "light": "M12 3a9 9 0 100 18 9 9 0 000-18zM12 3v18",
    "plus": "M12 5v14M5 12h14", "import": "M12 4v11M7 10l5 5 5-5M5 20h14",
    "grid": "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    "addlist": "M4 7h11M4 12h11M4 17h7M18 14v6M15 17h6",
    "radio": "M12 11a1.5 1.5 0 100 3 1.5 1.5 0 000-3zM8 9a6 6 0 000 7M16 9a6 6 0 010 7M5 6a10 10 0 000 13M19 6a10 10 0 010 13",
    "album": "M12 3a9 9 0 100 18 9 9 0 000-18zM12 10a2 2 0 100 4 2 2 0 000-4z",
    "user": "M12 12a4 4 0 100-8 4 4 0 000 8zM4 21a8 8 0 0116 0",
    "share": "M12 4v12M8 8l4-4 4 4M5 13v6h14v-6",
    "tempo": "M12 8v4l3 2M12 3a9 9 0 100 18 9 9 0 000-18z",
    "moon": "M20 14.5A8 8 0 019.5 4a8 8 0 1010.5 10.5z",
    "float": "M3 5h18v14H3zM7 14h10M9 10h6",
    "comment": "M4 5h16v11H9l-5 4z",
    "device": "M4 5h12v10H4zM2 19h14M18 9h4v11h-4z",
    "palette": "M12 3a9 9 0 100 18c1.5 0 2-1 1.5-2-.6-1.3.2-2.5 1.5-2.5h2.5c2 0 3.5-1.5 3.5-3.5C21 7 17 3 12 3zM7.5 11h.01M10 7.5h.01M15 7.5h.01",
}


def ico(n, s=18, fill="none"):
    return (f'<svg aria-hidden="true" width="{s}" height="{s}" viewBox="0 0 24 24" fill="{fill}" stroke="currentColor" '
            f'stroke-width="{2.4 if n == "more" else 1.5}" stroke-linecap="round" stroke-linejoin="round" style="flex:none"><path d="{P[n]}"/></svg>')


def ib(n, label, cls="", s=36, st=""):
    return f'<button class="ib {cls}" aria-label="{label}" title="{label}" style="width:{s}px;height:{s}px;{st}">{ico(n)}</button>'


# ---------- cover art (original, flat) ----------
def _svg(body):
    return f'<svg viewBox="0 0 100 100" preserveAspectRatio="xMidYMid slice" width="100%" height="100%" aria-hidden="true">{body}</svg>'


COVERS = [
    # 0 dusk over hills
    '<path fill="#4a2440" d="M0 0h100v100H0z"/><circle cx="64" cy="48" r="22" fill="#f3c6a4"/><path fill="#8a3f5c" d="M0 70q28-22 56-4t44-6v40H0z"/><path fill="#22121f" d="M0 84q34-18 62-2t38-4v22H0z"/>',
    # 1 arches
    '<path fill="#c96a32" d="M0 0h100v100H0z"/><path fill="#f2d9b4" d="M18 100V56a32 32 0 0164 0v44z"/><path fill="#7c3b1c" d="M32 100V60a18 18 0 0136 0v40z"/><circle cx="50" cy="62" r="7" fill="#f2d9b4"/>',
    # 2 water lines
    '<path fill="#24486b" d="M0 0h100v100H0z"/><circle cx="50" cy="34" r="16" fill="#dbe7ee"/>' + "".join(
        f'<path fill="none" stroke="#8fb6cf" stroke-width="{3.2 - i * .35}" d="M-5 {58 + i * 9}q15-6 30 0t30 0 30 0 30 0"/>' for i in range(5)),
    # 3 half discs
    '<path fill="#e9e1d3" d="M0 0h100v100H0z"/><path fill="#4b3f8f" d="M0 0h50v50a50 50 0 01-50-50z"/><path fill="#d2553f" d="M100 50H50a50 50 0 0150-50z"/><path fill="#1f1b2e" d="M0 100a50 50 0 01100 0z"/>',
    # 4 leaves
    '<path fill="#1f4a37" d="M0 0h100v100H0z"/><path fill="#8fc49a" d="M20 90C18 52 38 26 72 18c2 38-18 66-52 72z"/><path fill="#d9e8cf" d="M46 96c4-24 18-38 42-42-2 26-18 42-42 42z"/><path stroke="#1f4a37" stroke-width="1.6" fill="none" d="M20 90L60 34"/>',
    # 5 window light
    '<path fill="#b98a2e" d="M0 0h100v100H0z"/><path fill="#f4e3b0" d="M28 14h30v56H28z"/><path stroke="#b98a2e" stroke-width="3" d="M43 14v56M28 42h30"/><path fill="#7a5713" d="M58 70l34 30H62L28 70z"/>',
    # 6 one record dot
    '<path fill="#1b1b1f" d="M0 0h100v100H0z"/><circle cx="38" cy="58" r="30" fill="#c8413a"/><path stroke="#ece7dd" stroke-width="2" d="M8 24h84"/><circle cx="38" cy="58" r="4" fill="#1b1b1f"/>',
    # 7 checker arcs
    '<path fill="#dfe8e4" d="M0 0h100v100H0z"/><path fill="#1d6b66" d="M0 0a50 50 0 0150 50H0zM50 50a50 50 0 0150 50H50z"/><path fill="#e59a7a" d="M100 0a50 50 0 01-50 50V0zM50 50a50 50 0 01-50 50V50z"/>',
]


def cv(i, size, r=8, st=""):
    dim = f"width:{size}px;height:{size}px" if size else "width:100%;aspect-ratio:1"
    return f'<span class="cv" style="{dim};border-radius:{r}px;{st}">{_svg(COVERS[i % 8])}</span>'


def face(i, size, r):
    bg, skin, hair = [("#7d3b55", "#e8b89c", "#2a1520"), ("#a85f2c", "#d9a27c", "#1d130f"), ("#2f567a", "#f0c8ac", "#3b2a22"),
                      ("#54458a", "#c98f6c", "#15111f"), ("#2c6248", "#e2ae8c", "#46220f"), ("#8d6b1d", "#b57c58", "#191410")][i % 6]
    style = ['<circle cx="50" cy="40" r="23"/><path d="M27 40v34h14V44z"/>', '<path d="M28 42a22 22 0 0144 0l-6-8-32 1z"/>',
             '<circle cx="50" cy="20" r="9"/><circle cx="50" cy="40" r="22"/>', '<path d="M22 70q-2-52 28-52t28 52z"/>',
             '<circle cx="50" cy="38" r="21"/><circle cx="31" cy="44" r="10"/><circle cx="69" cy="44" r="10"/>', '<path d="M29 40q3-24 26-20t17 22q-20-14-43-2z"/>'][i % 6]
    body = (f'<path fill="{bg}" d="M0 0h100v100H0z"/><g fill="{hair}">{style}</g><circle cx="50" cy="46" r="16" fill="{skin}"/>'
            f'<path fill="{skin}" d="M44 58h12v12H44z"/><path fill="{hair}" d="M16 100q4-32 34-32t34 32z"/>')
    return f'<span class="cv" style="width:{size}px;height:{size}px;border-radius:{r}px">{_svg(body)}</span>'


def sleeve(i, size, r=16, peek=None):
    """Cover with its record peeking out: the one signature object."""
    peek = peek or round(size * .22)
    d = size - 16
    return (f'<div class="sleeve" style="position:relative;width:{size + peek}px;height:{size}px;flex:none">'
            f'<div class="disc" style="position:absolute;top:8px;left:{size + peek - d}px;width:{d}px;height:{d}px">'
            f'<span style="position:absolute;inset:34%;border-radius:50%;overflow:hidden">{_svg(COVERS[i % 8])}</span></div>'
            f'{cv(i, size, r, "position:absolute;left:0;top:0;box-shadow:0 20px 44px rgba(0,0,0,.5)")}</div>')


# ---------- small pieces ----------
def col(x, gap=12, st="", cls=""):
    return f'<div class="{cls}" style="display:flex;flex-direction:column;gap:{gap}px;{st}">{x}</div>'


def row(x, gap=12, st="", cls=""):
    return f'<div class="{cls}" style="display:flex;align-items:center;gap:{gap}px;{st}">{x}</div>'


def two(a, b, st=""):
    return f'<span class="two" style="{st}"><span>{a}</span><small>{b}</small></span>'


def sub(t, s=13, st=""):
    return f'<span style="color:var(--m);font-size:{s}px;{st}">{t}</span>'


def h2(t):
    return f'<h2>{t}</h2>'


def title(t, right=""):
    return row(f'<h1>{t}</h1><span style="flex:1"></span>{right}', 8, "min-height:48px;flex:none")


def seg(items, on, label=""):
    return f'<div class="seg" role="group" aria-label="{label}">' + "".join(f'<button class="{"on" if t == on else ""}">{t}</button>' for t in items) + "</div>"


def chip(t, on=False, icon="", after=""):
    return f'<button class="chip{" on" if on else ""}">{ico(icon, 16) if icon else ""}{t}{ico(after, 14) if after else ""}</button>'


def bar(p, h=4, st="flex:1", k=False):
    return f'<span class="bar{" knob" if k else ""}" style="height:{h}px;{st}"><span style="width:{p}%"></span></span>'


def switch(on):
    return f'<button role="switch" aria-checked="{"true" if on else "false"}" aria-label="Aktif" class="sw{" on" if on else ""}"><span></span></button>'


def key(t):
    return f'<kbd>{t}</kbd>'


def playbtn(s=56, n="pause"):
    return f'<button class="lacq" aria-label="Jeda" style="width:{s}px;height:{s}px;border-radius:{s}px">{ico(n, s * 2 // 5)}</button>'


def seek():
    return row(sub("1:46", 12) + bar(46, 4, k=True) + sub("3:50", 12), 12, "align-self:stretch")


def transport(gap=16):
    return row(ib("shuf", "Acak") + ib("prev", "Sebelumnya") + playbtn() + ib("next", "Berikutnya") + ib("rep", "Ulangi"), gap, "justify-content:center")


def volume(w=88):
    return ib("vol", "Volume") + bar(70, 4, f"width:{w}px", True)


def likes():
    return ib("heart", "Suka") + ib("more", "Menu lagu")


def dock(expand_icon="shrink", expand_label="Perkecil"):
    left = row(ib("eq", "Audio dan EQ") + ib("mic", "Karaoke") + ib("queue", "Antrean"), 4)
    right = row(volume(112) + ib("mini", "Pemutar mini") + ib(expand_icon, expand_label), 4, "justify-content:flex-end")
    return col(seek() + f'<div style="display:grid;grid-template-columns:1fr auto 1fr;align-items:center;align-self:stretch">{left}{transport(20)}{right}</div>', 12, "flex:none;align-self:stretch")


def stage():
    lines = [("we walked along the river", 0), ("counting every passing light", 0), ("and I kept the quiet for you", 1), ("until the morning came", 0), ("softly, softly home", 0)]
    ly = "".join(f'<span class="{"now" if on else "ly"}">{t}</span>' for t, on in lines)
    head = row(two("Sunyi Untukmu", "Arunika", "flex:1;font-size:15px").replace('<span>', '<span style="font:600 26px/1.15 var(--d)">', 1) + likes(), 4, "align-self:stretch")
    return ('<section class="glass stage" aria-label="Sedang diputar">'
            + seg(["Lirik", "Antrean", "Komentar"], "Lirik", "Isi panggung")
            + sleeve(0, 272, 16)
            + head
            + f'<div class="lyr">{ly}</div>'
            + seek() + transport()
            + row(row(ib("eq", "Audio dan EQ") + ib("mic", "Karaoke"), 4) + row(volume() + ib("mini", "Pemutar mini") + ib("expand", "Perbesar"), 4), 0, "align-self:stretch;justify-content:space-between")
            + "</section>")


def rail():
    ring = ('<svg aria-hidden="true" width="64" height="64" viewBox="0 0 64 64" style="position:absolute;inset:0;transform:rotate(-90deg)">'
            '<circle cx="32" cy="32" r="30" fill="none" stroke="rgba(255,255,255,.14)" stroke-width="2"/>'
            '<circle cx="32" cy="32" r="30" fill="none" stroke="#7fdcc6" stroke-width="2" stroke-linecap="round" stroke-dasharray="87 189"/></svg>')
    return ('<section class="glass rail" aria-label="Panggung diciutkan">' + cv(0, 56, 12)
            + '<span style="writing-mode:vertical-rl;transform:rotate(180deg);font:600 15px var(--d);margin-top:8px">Sunyi Untukmu <span style="font:400 13px var(--u);color:var(--m)">Arunika</span></span><span style="flex:1"></span>'
            + ib("vol", "Volume") + ib("prev", "Sebelumnya") + f'<span style="position:relative;width:64px;height:64px;display:grid;place-items:center">{ring}{playbtn(48)}</span>'
            + ib("next", "Berikutnya") + ib("open", "Buka panggung") + "</section>")


def capsule(on):
    logo = f'<svg aria-label="Lantun" role="img" width="28" height="28" viewBox="0 0 200 200" fill="none" stroke="#7fdcc6" stroke-width="26" stroke-linecap="round" stroke-linejoin="round"><path d="{MARK}"/></svg>'
    nav = "".join(f'<button class="nav{" on" if t == on else ""}">{t}</button>' for t in ["Beranda", "Pustaka", "Statistik", "Audio"])
    q = "sunyi<span style=\"display:inline-block;width:1px;height:16px;background:var(--a);vertical-align:-3px\"></span>" if on == "palet" else "Cari lagu, artis, suasana"
    ring = "box-shadow:inset 0 0 0 1px var(--a)" if on in ("cari", "palet") else ""
    search = f'<button class="field" style="width:400px;{ring}">{ico("search", 16)}<span style="flex:1;text-align:left">{q}</span>{key("Ctrl K")}</button>'
    avatar = '<button aria-label="Akun" style="width:32px;height:32px;border-radius:16px;overflow:hidden;margin:0 4px">' + face(3, 32, 16) + "</button>"
    return ('<header class="glass cap">'
            + row(logo + '<span style="width:8px"></span>' + ib("back", "Kembali", s=32) + ib("fwd", "Maju", s=32) + '<span style="width:8px"></span>' + nav, 4)
            + search
            + row(ib("together", "Dengar bersama") + ib("gear", "Pengaturan") + avatar + '<span style="width:1px;height:20px;background:rgba(255,255,255,.12);margin:0 8px"></span>'
                  + ib("min", "Kecilkan", s=32) + ib("max", "Perbesar jendela", s=32) + ib("x", "Tutup", s=32), 4, "justify-content:flex-end")
            + "</header>")


CSS = """
*{box-sizing:border-box}body{margin:0}a{color:#7fdcc6}a:hover{color:#eef0f3}
button,input{font:inherit;color:inherit;border:0;background:none;padding:0;margin:0}
button{cursor:pointer;display:inline-flex;align-items:center;justify-content:center;flex:none;transition:background-color .16s,color .16s,transform .12s}
button:focus-visible{outline:2px solid #7fdcc6;outline-offset:2px}button:active{transform:scale(.97)}
h1{margin:0;font:600 40px/1.1 var(--d);letter-spacing:-.02em}h2{margin:0;font:600 18px/1.3 var(--d);flex:none}
.glass{background:linear-gradient(180deg,rgba(255,255,255,.09),rgba(255,255,255,.032) 34%,rgba(255,255,255,.022));box-shadow:inset 0 1px 0 rgba(255,255,255,.18),inset 0 0 0 1px rgba(255,255,255,.055),0 16px 40px rgba(0,0,0,.34)}
.card{background:rgba(255,255,255,.05);border-radius:16px;justify-content:flex-start;text-align:left}
button.card:hover,.hov:hover{background:rgba(255,255,255,.075)}
.cap{height:64px;flex:none;border-radius:32px;display:grid;grid-template-columns:1fr auto 1fr;align-items:center;padding:0 16px 0 24px}
.nav{height:36px;padding:0 14px;border-radius:18px;color:var(--s)}.nav:hover{color:var(--t)}
.nav.on{color:var(--t);background:rgba(255,255,255,.12);box-shadow:inset 0 1px 0 rgba(255,255,255,.18)}
.field{height:40px;padding:0 8px 0 16px;gap:10px;border-radius:20px;background:rgba(0,0,0,.34);box-shadow:inset 0 0 0 1px rgba(255,255,255,.09);color:var(--m)}
.ib{border-radius:10px;color:var(--s)}.ib:hover{color:var(--t);background:rgba(255,255,255,.08)}
.seg{display:inline-flex;gap:2px;padding:2px;border-radius:10px;background:rgba(118,118,128,.24);flex:none}
.seg button{height:32px;padding:0 14px;border-radius:8px;color:var(--s)}
.seg button.on{color:var(--t);font-weight:600;background:rgba(255,255,255,.18);box-shadow:0 2px 8px rgba(0,0,0,.3)}
.chip{height:36px;padding:0 14px;gap:8px;border-radius:10px;background:rgba(118,118,128,.2)}
.chip:hover{background:rgba(118,118,128,.32)}.chip.on{background:rgba(255,255,255,.2);font-weight:600}
.lacq{background:linear-gradient(180deg,#b4efe0,#74d1bb 48%,#62bea8);color:#05231c;box-shadow:inset 0 1px 0 rgba(255,255,255,.8),inset 0 -3px 6px rgba(0,70,52,.28),0 8px 18px rgba(0,0,0,.45)}
.btn{height:40px;padding:0 18px;gap:8px;border-radius:10px;font-weight:600}
.prime{background:#eef0f3;color:#101216}
.cv{display:block;position:relative;overflow:hidden;flex:none}.cv>svg{display:block}
.cv::after{content:"";position:absolute;inset:0;border-radius:inherit;background:linear-gradient(128deg,rgba(255,255,255,.2),rgba(255,255,255,.04) 34%,transparent 46%);box-shadow:inset 0 1px 0 rgba(255,255,255,.32),inset 0 0 0 1px rgba(255,255,255,.07)}
.disc{border-radius:50%;background:conic-gradient(from 20deg,transparent 0 40deg,rgba(255,255,255,.13) 72deg,transparent 108deg 214deg,rgba(255,255,255,.09) 250deg,transparent 290deg),repeating-radial-gradient(circle,#0b0c0f 0 2px,#1b1d23 2px 4px);box-shadow:0 12px 28px rgba(0,0,0,.45),inset 0 0 0 1px rgba(255,255,255,.1);transition:transform .32s cubic-bezier(.32,.72,0,1)}
.sleeve:hover .disc{transform:translateX(14px)}
.two{display:flex;flex-direction:column;gap:2px;text-align:left;min-width:0;line-height:1.3}.two>span:first-child{font-weight:500}.two small{font-size:13px;color:var(--m)}
.bar{display:block;border-radius:4px;background:rgba(255,255,255,.14);flex:none}.bar>span{display:block;position:relative;height:100%;border-radius:4px;background:#7fdcc6}
.knob>span::after{content:"";position:absolute;right:-7px;top:50%;width:14px;height:14px;margin-top:-7px;border-radius:7px;background:linear-gradient(180deg,#fff,#cfd4dc);box-shadow:inset 0 1px 0 #fff,0 2px 6px rgba(0,0,0,.5)}
.sw{width:44px;height:26px;border-radius:13px;background:rgba(118,118,128,.4);padding:2px;justify-content:flex-start}.sw>span{width:22px;height:22px;border-radius:11px;background:linear-gradient(180deg,#fff,#e4e7ec);box-shadow:0 2px 5px rgba(0,0,0,.35)}
.sw.on{background:#62bea8;justify-content:flex-end}
.mi+.mi{border-top:1px solid rgba(255,255,255,.07)}
.sr+.sr{border-top:1px solid rgba(255,255,255,.08)}
kbd{font:500 12px var(--u);color:var(--s);padding:3px 7px;border-radius:6px;background:rgba(255,255,255,.07);box-shadow:inset 0 -1px 0 rgba(0,0,0,.5),inset 0 0 0 1px rgba(255,255,255,.08);white-space:nowrap}
.stage{width:38%;flex:none;border-radius:24px;display:flex;flex-direction:column;align-items:center;gap:16px;padding:20px 24px;min-height:0}
.rail{width:88px;flex:none;border-radius:24px;display:flex;flex-direction:column;align-items:center;gap:12px;padding:16px 0}
.lyr{flex:1;min-height:0;overflow:hidden;align-self:stretch;display:flex;flex-direction:column;justify-content:center;gap:8px;text-align:center;-webkit-mask-image:linear-gradient(transparent,#000 24%,#000 76%,transparent);mask-image:linear-gradient(transparent,#000 24%,#000 76%,transparent)}
.ly{color:#8b929e;line-height:1.4;flex:none}.now{font:600 20px/1.4 var(--d);flex:none}
main{flex:1;min-width:0;min-height:0;overflow:hidden;display:flex;flex-direction:column;gap:16px;padding-top:4px}
.enter{animation:enter .24s cubic-bezier(.32,.72,0,1)}@keyframes enter{from{opacity:0;transform:translateY(8px)}}
@media (prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}
"""

# The one coloured light: taken from the playing cover, placed where the player is.
LIGHT = {"stage": "radial-gradient(760px 660px at 19% 38%,rgba(168,72,116,.42),transparent 70%)",
         "rail": "radial-gradient(520px 620px at 0% 34%,rgba(168,72,116,.34),transparent 70%)",
         "theater": "radial-gradient(1100px 760px at 50% 46%,rgba(168,72,116,.36),transparent 72%)",
         "none": "none"}


def page(name, ttl, body, light="stage"):
    html = f'''<!doctype html>
<html lang="id">
<head>
<meta charset="utf-8">
<title>{ttl}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link href="https://fonts.googleapis.com/css2?family=Google+Sans:wght@400;500;600&amp;display=swap" rel="stylesheet">
<style>{CSS}</style>
</helmet>
<div style="--d:'Google Sans',sans-serif;--u:'Google Sans',sans-serif;--t:#eef0f3;--s:#b9bfc9;--m:#979eaa;--a:#7fdcc6;position:relative;width:1440px;height:900px;overflow:hidden;font:400 14px/1.4 var(--u);font-variant-numeric:tabular-nums;color:var(--t);background:{LIGHT[light]},#0c0d10">
{body}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1440,"height":900}}}}'>
class Component extends DCLogic {{}}
</script>
</body>
</html>'''
    open(f"project/{name}.dc.html", "w").write(html)


def shell(nav, left, main):
    return col(capsule(nav) + row(f'{left}<main>{main}</main>', 24, "flex:1;min-height:0;align-items:stretch"), 16, "height:100%;padding:16px")


# ---------- B Beranda ----------
def tile(i, a, b):
    return f'<button class="card" style="gap:14px;padding:12px">{cv(i, 72, 8)}{two(a, b)}</button>'


big = (f'<button class="card" style="grid-row:span 2;gap:20px;padding:20px"><span style="display:grid;grid-template-columns:80px 80px;gap:2px;border-radius:12px;overflow:hidden">'
       + "".join(cv(k, 80, 0) for k in (0, 2, 6, 4)) + f'</span>{two("Sering Diputar", "20 lagu", "font-size:18px")}</button>')
bento = ('<div style="display:grid;grid-template-columns:1.5fr 1fr 1fr;grid-template-rows:96px 96px;gap:12px;flex:none">' + big + tile(4, "Teman Kerja", "42 lagu")
         + tile(2, "Hujan Sore", "18 lagu") + tile(3, "Lagu Disukai", "Daftar otomatis") + tile(5, "Campuran Harian", "30 lagu") + "</div>")
ARTISTS = ["Arunika", "Bima Raga", "Senja Kala", "Laras", "Nirmala", "Dipa"]
faces = row("".join(f'<button style="flex-direction:column;gap:8px"><span style="display:block;padding:4px;border-radius:32px;box-shadow:inset 0 0 0 1px rgba(255,255,255,.22),inset 0 1px 0 rgba(255,255,255,.4)">{face(i, 104, 28)}</span>{n}</button>' for i, n in enumerate(ARTISTS)), 0, "justify-content:space-between;flex:none")
old = row("".join(f'<button style="flex-direction:column;align-items:flex-start;gap:8px;width:120px">{cv(i, 120, 12)}{two(a, b)}</button>' for i, a, b in
                  [(6, "Berani", "Arunika"), (1, "Simpul", "Bima Raga"), (7, "Jendela", "Laras"), (3, "Pelan Saja", "Nirmala"), (5, "Teh Hangat", "Dipa"), (2, "Biru Muda", "Senja Kala")]), 0, "justify-content:space-between;flex:none")
HOME = (title("Selamat malam, kamu")
        + row("".join(chip(t, i == 0) for i, t in enumerate(["Semua", "Santai", "Semangat", "Fokus", "Tidur", "Perjalanan", "Romantis"])), 8, "flex:none")
        + h2("Pintasan") + bento + h2("Artis yang akrab") + faces + h2("Lama tidak kamu putar") + old)
page("Split", "Beranda", shell("Beranda", stage(), HOME))


# ---------- C Cari ----------
def grid(x, n, st=""):
    return f'<div style="display:grid;grid-template-columns:repeat({n},minmax(0,1fr));gap:12px;flex:none;{st}">{x}</div>'


def genre(i, t, h, c):
    return (f'<button class="card" style="position:relative;overflow:hidden;height:{h}px;padding:14px 16px;align-items:flex-start;font:600 {17 if h > 70 else 15}px var(--d)">{t}'
            f'{cv(i, c, 6, f"position:absolute;right:-10px;bottom:-14px;transform:rotate(14deg);box-shadow:0 6px 16px rgba(0,0,0,.5)")}</button>')


recent = row("".join(f'<span class="chip" style="display:inline-flex;align-items:center;gap:6px;padding-right:4px">{t}{ib("x", "Hapus " + t, s=28)}</span>' for t in ["sunyi", "jalan pulang", "lofi hujan", "arunika live", "biru"]), 8, "flex-wrap:wrap;flex:none")
genres = grid("".join(genre(i, t, 104, 76) for i, t in [(2, "Blues"), (5, "Arab"), (1, "Latin"), (6, "Rock Spanyol"), (4, "Country"), (3, "J-Rap")]), 3)
moods = grid("".join(genre(i, t, 64, 48) for i, t in [(2, "Santai"), (3, "Perjalanan"), (1, "Semangat"), (5, "Senang"), (7, "Fokus"), (6, "Gaming"), (1, "Pesta"), (0, "Romantis"), (2, "Sedih"), (3, "Tidur"), (4, "Olahraga"), (0, "Hujan")]), 4)
SEARCH = (title("Cari") + row(h2("Pencarian terakhir") + '<span style="flex:1"></span><button class="ib" style="height:32px;padding:0 10px">Hapus semua</button>', 8, "flex:none")
          + recent + h2("Untukmu") + genres + h2("Suasana dan momen") + moods)
page("Cari", "Cari", shell("cari", stage(), SEARCH))


# ---------- D Palet ----------
def res(lead, a, b, hint, on=False):
    bg = "background:rgba(255,255,255,.09);box-shadow:inset 0 1px 0 rgba(255,255,255,.12);" if on else ""
    return f'<div class="hov" style="display:flex;align-items:center;gap:12px;height:56px;padding:0 12px 0 8px;border-radius:12px;flex:none;{bg}">{lead}{two(a, b, "flex:1")}{hint}</div>'


def cmd(n):
    return f'<span style="width:40px;height:40px;border-radius:8px;display:grid;place-items:center;background:rgba(255,255,255,.07);color:var(--s)">{ico(n)}</span>'


pal = ('<div style="position:absolute;inset:88px 0 0;background:rgba(4,5,7,.66)"></div>'
       + '<div class="enter" role="dialog" aria-label="Palet pencarian" style="position:absolute;left:340px;top:76px;width:760px;border-radius:24px;padding:16px;background:#171a1f;box-shadow:inset 0 1px 0 rgba(255,255,255,.18),inset 0 0 0 1px rgba(255,255,255,.07),0 32px 72px rgba(0,0,0,.65);display:flex;flex-direction:column;gap:4px">'
       + seg(["Semua", "Lagu", "Album", "Artis", "Daftar putar", "Perintah"], "Semua", "Saring").replace('class="seg"', 'class="seg" style="align-self:flex-start;margin-bottom:8px"')
       + sub("Hasil teratas", 13, "padding:4px 8px")
       + res(cv(0, 40), "Sunyi Untukmu", "Lagu, Arunika", key("Enter") + " " + sub("putar"), True)
       + res(cv(1, 40), "Sunyi Kota", "Album, Bima Raga", sub("Lagu dan album, 2024"))
       + res(face(2, 40, 20), "Senja Kala", "Artis", sub("1,2 rb pendengar"))
       + res(cv(3, 40), "Sunyi Sebelum Pagi", "Daftar putar", sub("18 lagu"))
       + sub("Perintah", 13, "padding:12px 8px 4px")
       + res(cmd("expand"), "Buka mode teater", "Tampilan", key("F"))
       + res(cmd("eq"), "Ubah EQ", "Audio", key("E"))
       + res(cmd("moon"), "Pasang timer tidur", "Pemutaran", key("T"))
       + row(key("↑ ↓") + sub("pilih") + key("Enter") + sub("putar") + key("Shift Enter") + sub("antre") + key("Ctrl Enter") + sub("semua hasil") + '<span style="flex:1"></span>' + key("Esc") + sub("tutup"), 8, "padding:12px 8px 0;border-top:1px solid rgba(255,255,255,.08);margin-top:8px")
       + "</div>")
page("Palet", "Palet pencarian", shell("palet", stage(), SEARCH) + pal)


# ---------- E Pustaka ----------
def card(i, a, b, artist=False):
    art = face(i, 144, 72) if artist else cv(i, 144, 12)
    al = "center" if artist else "flex-start"
    return f'<button style="flex-direction:column;gap:8px;align-items:{al};min-width:0">{art}{two(a, b, "text-align:" + ("center" if artist else "left"))}</button>'


pins = row("".join(f'<button class="card" style="gap:10px;padding:8px 16px 8px 8px;border-radius:12px">{cv(i, 40, 6)}{two(a, b)}</button>' for i, a, b in
                   [(3, "Lagu Disukai", "Otomatis"), (0, "Sering Diputar", "20 lagu"), (4, "Teman Kerja", "42 lagu"), (7, "Unduhan", "57 lagu"), (2, "Hujan Sore", "18 lagu")]), 8, "flex:none")
items = [card(0, "Sering Diputar", "20 lagu"), card(3, "Lagu Disukai", "Otomatis"), card(4, "Teman Kerja", "42 lagu"), card(1, "Simpul", "Album"),
         card(0, "Arunika", "5 lagu", True), card(1, "Bima Raga", "4 lagu", True), card(2, "Senja Kala", "4 lagu", True), card(3, "Laras", "3 lagu", True),
         card(2, "Hujan Sore", "18 lagu"), card(5, "Campuran Harian", "30 lagu"), card(6, "Berani", "Album"), card(7, "Jendela", "Album"),
         card(4, "Nirmala", "2 lagu", True), card(5, "Dipa", "2 lagu", True), card(2, "Tenang", "1 lagu", True), card(1, "Rumah Kaca", "1 lagu", True),
         card(5, "Teh Hangat", "Album"), card(6, "Malam Panjang", "9 lagu"), card(7, "Kereta Pagi", "25 lagu"), card(1, "Akustik", "64 lagu"),
         card(3, "Sari", "1 lagu", True), card(0, "Galih", "1 lagu", True), card(4, "Ombak", "1 lagu", True), card(5, "Kirana", "1 lagu", True)]
az = f'<div aria-hidden="true" style="width:16px;flex:none;display:flex;flex-direction:column;align-items:center;justify-content:space-between;font-size:12px;line-height:1;color:var(--m);padding:4px 0">' + "".join(f"<span>{c}</span>" for c in "ABCDEFGHIKLMNPRSTWY") + "</div>"
tabs = seg(["Semua", "Daftar putar", "Album", "Artis", "Lagu", "Unggahan", "Lokal", "Unduhan", "Riwayat"], "Semua", "Jenis")
LIB = (title("Pustaka", chip("Impor", icon="import") + f'<button class="btn prime">{ico("plus", 16)}Daftar putar baru</button>')
       + sub("Tersemat. Seret kartu ke sini, atau ke panggung untuk memutar") + pins
       + row(tabs + '<span style="flex:1"></span>' + chip("Terbaru", after="down") + ib("grid", "Tampilan rapat"), 8, "flex:none")
       + row(grid("".join(items), 8, "flex:1;row-gap:16px;align-content:start") + az, 16, "align-items:stretch;flex:1;min-height:0;overflow:hidden"))
page("Pustaka", "Pustaka", shell("Pustaka", rail(), LIB), "rail")


# ---------- F Statistik ----------
def stat(n, l):
    return f'<span class="two" style="padding:0 24px;border-left:1px solid rgba(255,255,255,.1)"><span style="font:600 32px/1.1 var(--d)">{n}</span><small>{l}</small></span>'


hours = [8, 14, 22, 31, 38, 44, 40, 29, 20, 17, 19, 23, 28, 33, 30, 26, 34, 47, 58, 66, 92, 100, 88, 52]
# hour h sits at angle h*15 from the top, so index = hour
hv = [52, 33, 18, 9, 6, 8, 17, 29, 31, 24, 22, 28, 36, 34, 27, 30, 38, 44, 47, 66, 92, 100, 88, 70]
ring = "".join(f'<line x1="120" y1="62" x2="120" y2="{62 - 6 - v * .34:.0f}" stroke="{"#7fdcc6" if h in (20, 21, 22) else "#59606c"}" stroke-width="7" stroke-linecap="round" transform="rotate({h * 15} 120 112)"/>' for h, v in enumerate(hv)).replace('y1="62"', 'y1="62"')
marks = "".join(f'<text x="{x}" y="{y}" text-anchor="middle" fill="#979eaa" font-size="12">{t}</text>' for x, y, t in [(120, 10, "00"), (232, 116, "06"), (120, 222, "12"), (8, 116, "18")])
clock = ('<div class="card" style="width:320px;flex:none;padding:16px 20px;display:flex;flex-direction:column;gap:4px">' + h2("Jam dengarmu")
         + f'<svg role="img" aria-label="Paling sering mendengarkan pukul 20 sampai 22" width="240" height="228" viewBox="0 0 240 228" style="align-self:center">{ring}{marks}'
         + '<text x="120" y="112" text-anchor="middle" fill="#eef0f3" font-size="24" font-weight="600">20–22</text><text x="120" y="130" text-anchor="middle" fill="#979eaa" font-size="12">paling ramai</text></svg></div>')
vals = [0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 28, 58, 20, 27, 40, 100, 66, 45, 22, 26, 55, 20, 79, 8, 0, 42, 58, 3, 87, 24]
cols = "".join(f'<span style="flex:1;height:{v * 1.5:.0f}px;border-radius:4px 4px 1px 1px;background:{"#7fdcc6" if v == 100 else "#59606c"};position:relative">{"<span style=\'position:absolute;bottom:calc(100% + 6px);left:50%;transform:translateX(-50%);white-space:nowrap;font-size:12px;color:var(--t)\'>Minggu 6 Des, 10 j 50 m</span>" if v == 100 else ""}</span>' for v in vals)
lines = "".join(f'<span style="position:absolute;left:32px;right:0;bottom:{b}px;height:1px;background:rgba(255,255,255,.07)"></span><span style="position:absolute;left:0;bottom:{b - 8}px;font-size:12px;color:var(--m)">{t}</span>' for b, t in [(0, "0"), (55, "4 j"), (109, "8 j")])
chart = ('<div class="card" style="padding:16px 20px;display:flex;flex-direction:column;gap:12px;flex:none">' + h2("Aktivitas harian")
         + f'<div style="position:relative;height:176px">{lines}<div style="position:absolute;left:32px;right:0;bottom:0;display:flex;align-items:flex-end;gap:6px">{cols}</div></div>'
         + row("".join(sub(t, 12) for t in ["21 Nov", "28 Nov", "5 Des", "12 Des", "20 Des"]), 0, "justify-content:space-between;padding-left:32px") + "</div>")
top = ('<div class="card" style="flex:1;padding:16px 20px;display:flex;flex-direction:column;justify-content:space-between">' + h2("Paling diputar")
       + "".join(row(sub(str(n), 14, "width:12px") + cv(i, 40, 6) + two(a, b, "width:160px") + bar(p, 4) + sub(c, 13, "width:32px;text-align:right"), 12) for n, i, a, b, p, c in
                 [(1, 0, "Sunyi Untukmu", "Arunika", 92, "48×"), (2, 1, "Jalan Pulang", "Bima Raga", 71, "37×"), (3, 2, "Biru Muda", "Senja Kala", 55, "29×"), (4, 5, "Teh Hangat", "Laras", 40, "21×")]) + "</div>")
STATS = (title("Statistik", seg(["7 hari", "30 hari", "12 bulan", "Selamanya"], "30 hari", "Rentang") + '<span style="width:8px"></span><button class="btn prime">Buka Recap 2026</button>')
         + row('<div><div style="font:600 72px/1 var(--d);letter-spacing:-.03em">74<span style="font-size:28px;color:var(--m);margin:0 16px 0 6px">j</span>52<span style="font-size:28px;color:var(--m);margin-left:6px">m</span></div>'
               + sub("didengarkan dalam 30 hari, rata-rata 2 j 30 m sehari", 14) + '</div><span style="flex:1"></span>' + stat("1.388", "Putaran") + stat("552", "Lagu") + stat("369", "Artis") + stat("21", "Hari beruntun"), 0, "flex:none;padding:8px 0")
         + chart + row(clock + top, 16, "align-items:stretch;flex:1;min-height:0"))
page("Statistik", "Statistik", shell("Statistik", rail(), STATS), "rail")

# ---------- G Panggung diperbesar ----------
LYR = [("Lembar monokrom hitam putih", 0), ("Aku coba ingat warna demi warna", 0), ("and I kept the quiet for you", 1), ("sampai pagi datang pelan-pelan", 0), ("softly, softly home", 0)]
biglyr = col("".join(f'<p style="margin:0;font:600 {36 if on else 26}px/1.3 var(--d);color:{"var(--t)" if on else "#8b929e"}">{t}</p>' for t, on in LYR), 24, "flex:1;justify-content:center;text-align:center")
QUEUE = [(1, "Pelan Saja", "Nirmala", "3:28"), (6, "Berani", "Arunika", "5:20"), (2, "Biru Muda", "Senja Kala", "3:35"), (5, "Teh Hangat", "Laras", "3:33"), (7, "Jendela", "Laras", "4:15"), (4, "Simpul", "Bima Raga", "5:16"), (3, "Rumah Kaca", "Dipa", "4:02")]
queue = col(row(two("Dari Lagu Disukai", "73 lagu, 4 j 3 m") + '<span style="flex:1"></span>' + sub("Putar otomatis") + switch(True), 8)
            + "".join(row(cv(i, 40, 6) + two(a, b, "flex:1") + sub(d, 12), 12, "height:48px;padding:0 4px;border-radius:8px", "hov") for i, a, b, d in QUEUE), 4)
who = row(two("Sunyi Untukmu", "Arunika, album Sunyi", "flex:1").replace('<span>', '<span style="font:600 28px/1.15 var(--d)">', 1) + likes(), 4, "align-self:stretch")
full = ('<section class="glass" style="flex:1;min-height:0;border-radius:24px;display:flex;flex-direction:column;gap:16px;padding:28px 32px 16px">'
        + row(col(sleeve(0, 320, 20) + who, 24, "width:392px;flex:none;justify-content:center")
              + col(biglyr + row(sub("Lirik dari LyricsPlus") + chip("Terjemahan") + chip("Ukuran huruf") + chip("Sunting"), 8, "justify-content:center"), 12, "flex:1;min-width:0")
              + col(seg(["Antrean", "Komentar"], "Antrean").replace('class="seg"', 'class="seg" style="align-self:flex-start"') + queue, 16, "width:320px;flex:none"), 32, "flex:1;min-height:0;align-items:stretch")
        + '<div style="height:1px;flex:none;background:rgba(255,255,255,.1)"></div>' + dock() + "</section>")
page("Besar", "Panggung diperbesar", col(capsule("") + full, 16, "height:100%;padding:16px"))

# ---------- H Teater ----------
th = col(row(sub("19:09", 20) + '<span style="flex:1"></span>' + ib("light", "Ganti latar") + ib("x", "Keluar teater"), 4)
         + col("".join(f'<p style="margin:0;font:600 {60 if on else 32}px/1.25 var(--d);letter-spacing:-.01em;color:{"var(--t)" if on else "#7c828e"}">{t}</p>' for t, on in LYR), 32, "flex:1;justify-content:center;align-items:center;text-align:center")
         + row(sleeve(0, 72, 10, 20) + two("Sunyi Untukmu", "Arunika", "width:200px;margin-left:8px") + likes(), 4, "margin-bottom:16px")
         + dock(), 0, "height:100%;padding:32px 48px 24px")
page("Teater", "Mode teater", th, "theater")

# ---------- I Daftar putar / album ----------
TR = [(0, "Sunyi Untukmu", "Arunika", "Sunyi", "3:50"), (1, "Jalan Pulang", "Bima Raga", "Simpul", "3:55"), (2, "Biru Muda", "Senja Kala", "Laut", "3:35"), (5, "Teh Hangat", "Laras", "Dapur", "3:33"),
      (6, "Berani", "Arunika", "Berani", "5:20"), (7, "Jendela", "Laras", "Jendela", "4:15"), (4, "Kebun Belakang", "Nirmala", "Daun", "4:41"), (3, "Rumah Kaca", "Dipa", "Sudut", "4:02"), (1, "Pelan Saja", "Nirmala", "Daun", "3:28")]
COLS = "display:grid;grid-template-columns:32px minmax(0,2fr) minmax(0,1fr) 72px 72px;gap:12px;align-items:center;padding:0 12px"


def track(n, i, a, b, al, d, on=False):
    num = f'<span style="display:flex;align-items:flex-end;gap:2px;height:14px;justify-content:flex-end">{"".join(f"<span style=width:3px;height:{h}px;background:#7fdcc6></span>" for h in (8, 14, 10))}</span>' if on else sub(str(n), 13, "text-align:right")
    bg = "background:rgba(255,255,255,.07);border-radius:10px;" if on else "border-radius:10px;"
    return (f'<div class="hov" style="{COLS};height:48px;flex:none;{bg}">{num}{row(cv(i, 40, 6) + two(a, b), 12)}{sub(al)}{ib("heart", "Suka " + a, s=32)}{sub(d, 13, "text-align:right")}</div>')


acts = row(f'<button class="btn prime">{ico("play", 16)}Putar</button>' + chip("Acak", icon="shuf") + chip("Unduh", icon="import") + chip("Bagikan", icon="share") + ib("more", "Menu daftar putar"), 8)
head = row(sleeve(4, 184, 16) + col('<h1 style="font-size:48px">Teman Kerja</h1>' + sub("Daftar putar oleh kamu, 42 lagu, 2 j 31 m", 14) + acts, 12, "margin-left:16px"), 16, "flex:none;align-items:flex-end")
table = (row('<span style="flex:1"></span><button class="field" style="width:260px;height:36px">' + ico("search", 16) + '<span style="flex:1;text-align:left">Cari di daftar ini</span></button>' + chip("Urutan sendiri", after="down"), 8, "flex:none")
         + f'<div style="{COLS};height:28px;flex:none;color:var(--m);font-size:13px;border-bottom:1px solid rgba(255,255,255,.08)"><span style="text-align:right">#</span><span>Judul</span><span>Album</span><span></span><span style="text-align:right">Durasi</span></div>'
         + col("".join(track(n + 1, *t, n == 0) for n, t in enumerate(TR)), 0, "flex:1;min-height:0;overflow:hidden"))
page("Detail", "Daftar putar", shell("Pustaka", rail(), head + table), "rail")

# ---------- J Artis ----------
hero = ('<div style="position:relative;height:280px;flex:none;border-radius:20px;overflow:hidden;background:#2a1a24;box-shadow:inset 0 1px 0 rgba(255,255,255,.2)">'
        + f'<div style="position:absolute;right:0;top:-96px;-webkit-mask-image:linear-gradient(90deg,transparent,#000 42%);mask-image:linear-gradient(90deg,transparent,#000 42%)">{face(0, 560, 0)}</div>'
        + col('<h1 style="font-size:64px">Arunika</h1>' + sub("248 rb pelanggan", 14, "color:var(--s)")
              + row(f'<button class="btn prime">{ico("play", 16)}Putar</button>' + chip("Radio", icon="radio") + chip("Ikuti", icon="plus") + ib("more", "Menu artis"), 8, "margin-top:8px"), 4, "position:absolute;left:32px;bottom:28px") + "</div>")
tops = col(h2("Lagu teratas") + "".join(row(sub(str(n + 1), 13, "width:16px;text-align:right") + cv(i, 40, 6) + two(a, al, "flex:1") + sub(d, 12), 12, "height:48px;padding:0 8px;border-radius:8px", "hov") for n, (i, a, b, al, d) in enumerate([TR[0], TR[4], TR[2], TR[6], TR[8]])), 8, "width:520px;flex:none")
albs = col(h2("Album") + grid("".join(f'<button style="flex-direction:column;align-items:flex-start;gap:8px">{cv(i, 0, 12)}{two(a, b)}</button>' for i, a, b in [(0, "Sunyi", "2026"), (6, "Berani", "2024"), (3, "Sudut", "2022"), (5, "Dapur", "2021")]), 4)
           + h2("Penggemar juga suka") + row("".join(f'<button style="flex-direction:column;gap:8px">{face(i, 72, 36)}{n}</button>' for i, n in enumerate(ARTISTS[1:], 1)), 24), 12, "flex:1;min-width:0")
page("Artis", "Artis", shell("Pustaka", rail(), hero + row(tops + albs, 32, "align-items:flex-start;flex:1;min-height:0")), "rail")

# ---------- K Audio ----------
MODS = [("Equalizer", True), ("Bass", True), ("Treble", False), ("Kompresor", False), ("Multiband", False), ("Limiter", True), ("Stereo", False), ("Reverb ruangan", False), ("Headphone (AutoEQ)", False)]
chain = ('<div class="card" style="width:240px;flex:none;padding:16px 8px 8px;display:flex;flex-direction:column;gap:2px">' + '<h2 style="padding:0 8px 8px">Rantai efek</h2>'
         + "".join(row(f'<span style="flex:1">{n}</span>' + switch(on), 8, "height:40px;padding:0 8px;border-radius:10px;" + ("background:rgba(255,255,255,.08);" if n == "Equalizer" else ""), "hov") for n, on in MODS)
         + '<span style="flex:1"></span>' + chip("Tambah efek", icon="plus") + "</div>")
BANDS = [("31", 4.5), ("62", 3.5), ("125", 2), ("250", 0), ("500", -1.5), ("1k", -1), ("2k", 1), ("4k", 2.5), ("8k", 3), ("16k", 2)]
pts = [(52 + i * 100, 100 - g * 14) for i, (_, g) in enumerate(BANDS)]
curve = f"M0 {pts[0][1]} L{pts[0][0]} {pts[0][1]}" + "".join(f" C{a[0] + 50} {a[1]} {b[0] - 50} {b[1]} {b[0]} {b[1]}" for a, b in zip(pts, pts[1:])) + f" L1000 {pts[-1][1]}"
gridl = "".join(f'<path d="M0 {100 - g * 14}H1000" stroke="rgba(255,255,255,{.16 if g == 0 else .06})" fill="none"/><text x="4" y="{96 - g * 14}" fill="#979eaa" font-size="11">{g:+d} dB</text>' for g in (-6, 0, 6))
graph = (f'<svg role="img" aria-label="Kurva equalizer: bass dan treble naik, tengah sedikit turun" width="100%" height="200" viewBox="0 0 1000 200" preserveAspectRatio="none">{gridl}'
         f'<path d="{curve} L1000 200 L0 200Z" fill="rgba(127,220,198,.12)"/><path d="{curve}" fill="none" stroke="#7fdcc6" stroke-width="2.5"/>' + "".join(f'<circle cx="{x}" cy="{y}" r="5" fill="#eef0f3"/>' for x, y in pts) + "</svg>")


def fader(f, g):
    y = 50 - g / 12 * 100
    return col(f'<span style="font-size:12px">{f"{g:+g}" if g else "0"}</span><span style="position:relative;width:4px;height:152px;border-radius:2px;background:rgba(255,255,255,.14)">'
               f'<span style="position:absolute;left:0;right:0;top:{min(y, 50)}%;height:{abs(50 - y)}%;background:#7fdcc6"></span>'
               f'<span style="position:absolute;left:-10px;top:calc({y}% - 7px);width:24px;height:14px;border-radius:4px;background:linear-gradient(180deg,#f7f8fa,#c3c8d0);box-shadow:inset 0 1px 0 #fff,0 3px 8px rgba(0,0,0,.5)"></span></span>' + sub(f, 12), 8, "align-items:center;width:48px")


def knob(l, v, p):
    a = math.radians(-135 + 270 * p)
    return col(f'<svg aria-hidden="true" width="56" height="56" viewBox="0 0 56 56"><circle cx="28" cy="28" r="25" fill="none" stroke="rgba(255,255,255,.12)" stroke-width="3" stroke-dasharray="118 157" stroke-linecap="round" transform="rotate(135 28 28)"/>'
               f'<circle cx="28" cy="28" r="25" fill="none" stroke="#7fdcc6" stroke-width="3" stroke-dasharray="{118 * p:.0f} 157" stroke-linecap="round" transform="rotate(135 28 28)"/>'
               f'<circle cx="28" cy="28" r="18" fill="#262a31"/><path d="M11 24a18 18 0 0134 0" fill="none" stroke="rgba(255,255,255,.3)"/>'
               f'<path d="M{28 + 8 * math.sin(a):.1f} {28 - 8 * math.cos(a):.1f}L{28 + 15 * math.sin(a):.1f} {28 - 15 * math.cos(a):.1f}" stroke="#eef0f3" stroke-width="2.5" stroke-linecap="round"/></svg>'
               f'<span style="font-size:13px">{v}</span>{sub(l, 12)}', 4, "align-items:center;width:80px")


eqhead = row('<h1>Equalizer</h1><span style="flex:1"></span>' + chip("Bass Boost", after="down") + chip("Simpan sebagai") + chip("Atur ulang") + seg(["Sederhana", "Lengkap"], "Sederhana", "Tampilan"), 8, "flex:none")
meters = col("".join(row(sub(n, 12, "width:12px") + bar(p, 8), 8) for n, p in [("L", 72), ("R", 68)]) + sub("Keras −14 LUFS, tidak ada clipping", 12), 8, "width:240px")
eq = col(eqhead + f'<div class="card" style="padding:16px;flex:none">{graph}</div>'
         + f'<div class="card" style="padding:16px 24px;display:flex;justify-content:space-between;flex:none">{"".join(fader(*b) for b in BANDS)}</div>'
         + '<div class="card" style="padding:16px 24px;display:flex;align-items:center;gap:16px;flex:1">' + knob("Input", "−3 dB", .38) + knob("Bass", "+4 dB", .66) + knob("Treble", "+2 dB", .58) + knob("Output", "0 dB", .5) + '<span style="flex:1"></span>' + meters + "</div>", 16, "flex:1;min-width:0")
page("Audio", "Audio", shell("Audio", rail(), row(chain + eq, 16, "align-items:stretch;flex:1;min-height:0")), "rail")


# ---------- L Pengaturan ----------
def setting(a, b, ctl):
    return row(two(a, b, "flex:1") + ctl, 16, "min-height:60px;flex:none", "sr")


def group(*rows):
    return col("".join(rows), 0, "background:rgba(255,255,255,.055);border-radius:14px;padding:0 16px;flex:none")


def navrow(t, on=False, sub_=False, icon=""):
    st = f"height:{32 if sub_ else 36}px;padding:0 12px 0 {40 if sub_ else 12}px;border-radius:10px;justify-content:flex-start;gap:10px;" + ("background:rgba(255,255,255,.1);box-shadow:inset 0 1px 0 rgba(255,255,255,.14);" if on else "color:var(--s);")
    return f'<button class="hov" style="{st}">{ico(icon, 18) if icon else ""}{t}</button>'


side = col('<button class="field" style="margin-bottom:12px">' + ico("search", 16) + '<span style="flex:1;text-align:left">Cari pengaturan</span></button>'
           + navrow("Akun", icon="user") + navrow("Pemutar", icon="play") + navrow("Tampilan", icon="palette")
           + navrow("Tema", True, True) + navrow("Tata letak dan huruf", sub_=True) + navrow("Tampilan pemutar", sub_=True) + navrow("Gaya lirik", sub_=True) + navrow("Gerak", sub_=True)
           + navrow("Integrasi", icon="together") + navrow("Aplikasi", icon="gear") + navrow("Bantuan", icon="comment"), 2, "width:264px;flex:none;padding:16px 12px;border-right:1px solid rgba(255,255,255,.08)")
SWATCH = [("Jade", "#7fdcc6"), ("Senja", "#f0a98a"), ("Samudra", "#93b4f5"), ("Kopi", "#d8b080"), ("Gemerlap", "#f08ac8"), ("Embun", "#86cbe8"), ("Mono", "#d5d5d5")]
sw = row("".join(f'<button style="flex-direction:column;gap:8px;font-size:13px"><span style="width:64px;height:48px;border-radius:10px;background:#0c0d10;box-shadow:inset 0 0 0 {2 if n == "Jade" else 1}px {"#eef0f3" if n == "Jade" else "rgba(255,255,255,.14)"};display:grid;place-items:center"><span style="width:20px;height:20px;border-radius:10px;background:{c};box-shadow:inset 0 1px 0 rgba(255,255,255,.7)"></span></span>{n}</button>' for n, c in SWATCH), 12)
body = col(row('<h1 style="font-size:28px">Tema</h1><span style="flex:1"></span>' + ib("x", "Tutup pengaturan"), 8)
           + sub("Terang atau gelap, palet, dan efek kaca", 14) + col(h2("Palet") + sw, 12, "padding:12px 0 8px")
           + group(setting("Mode", "Ikuti sistem atau pilih sendiri", seg(["Sistem", "Terang", "Gelap"], "Gelap", "Mode")),
                   setting("Kaca", "Ringan mematikan blur supaya hemat CPU", seg(["Penuh", "Ringan", "Mati"], "Penuh", "Kaca")))
           + '<span style="height:12px;flex:none"></span>'
           + group(setting("Cahaya sampul", "Warna latar mengikuti lagu yang diputar", switch(True)),
                   setting("Piringan di sampul", "Piringan hitam mengintip dari sampul", switch(True)),
                   setting("Warna tombol dari sampul", "Tombol ikut warna lagu, bukan jade", switch(False)))
           + '<span style="height:12px;flex:none"></span>'
           + group(setting("Gerak", "Animasi perpindahan panggung dan menu", seg(["Penuh", "Sedikit", "Mati"], "Penuh", "Gerak"))), 4, "flex:1;min-width:0;padding:20px 32px")
modal = ('<div style="position:absolute;inset:0;background:rgba(4,5,7,.68)"></div>'
         + f'<div class="enter" role="dialog" aria-label="Pengaturan" style="position:absolute;left:220px;top:80px;width:1000px;height:740px;border-radius:24px;overflow:hidden;display:flex;background:#171a1f;box-shadow:inset 0 1px 0 rgba(255,255,255,.18),inset 0 0 0 1px rgba(255,255,255,.07),0 32px 72px rgba(0,0,0,.65)">{side}{body}</div>')
page("Atur", "Pengaturan", shell("Beranda", stage(), HOME) + modal)


# ---------- M Menu lagu ----------
def item(n, t, right="", on=False):
    bg = "background:rgba(255,255,255,.1);" if on else ""
    return (f'<button class="hov mi" role="menuitem" style="height:36px;padding:0 12px;gap:12px;justify-content:flex-start;{bg}"><span style="flex:1;text-align:left">{t}</span>{right}'
            f'<span style="width:16px;display:flex;justify-content:flex-end;color:var(--s)">{ico(n, 16) if n else ""}</span></button>')


MENU = "position:absolute;width:272px;padding:6px 0;border-radius:14px;background:#1b1e24;box-shadow:inset 0 1px 0 rgba(255,255,255,.18),inset 0 0 0 1px rgba(255,255,255,.07),0 24px 56px rgba(0,0,0,.6);display:flex;flex-direction:column"
SEP = '<span style="height:6px;margin:4px 0;background:rgba(0,0,0,.3)"></span>'
chev = ico("fwd", 14)
menu = (f'<div class="enter" role="menu" style="{MENU};left:564px;top:220px">'
        + item("addlist", "Simpan ke daftar putar", chev) + item("queue", "Putar berikutnya") + item("radio", "Mulai radio") + item("album", "Buka album") + item("user", "Buka artis") + item("share", "Bagikan") + item("import", "Unduh")
        + SEP + item("tempo", "Tempo dan nada", sub("1×")) + item("moon", "Timer tidur", chev, True) + item("float", "Lirik melayang") + item("comment", "Komentar") + item("device", "Putar di perangkat lain", chev)
        + "</div>"
        + f'<div class="enter" role="menu" style="{MENU};width:192px;left:844px;top:486px">' + "".join(item("", t) for t in ["15 menit", "30 menit", "45 menit", "60 menit", "Akhir lagu"]) + SEP + item("", "Matikan") + "</div>")
page("Menu", "Menu lagu", shell("Beranda", stage(), HOME) + '<div style="position:absolute;inset:88px 0 0;background:rgba(4,5,7,.4)"></div>' + menu)

# ---------- N Pemutar mini ----------
WIN = "border-radius:20px;background:radial-gradient(360px 240px at 14% 40%,rgba(168,72,116,.55),transparent 70%),#15171b;box-shadow:inset 0 1px 0 rgba(255,255,255,.2),inset 0 0 0 1px rgba(255,255,255,.07),0 28px 60px rgba(0,0,0,.6)"
m1 = (f'<div style="{WIN};width:600px;height:200px;padding:16px;display:flex;gap:16px;align-items:center">' + sleeve(0, 168, 12, 24)
      + col(row(two("Sunyi Untukmu", "Arunika", "flex:1").replace('<span>', '<span style="font:600 20px var(--d)">', 1) + ib("heart", "Suka", s=32) + ib("expand", "Kembali ke jendela penuh", s=32) + ib("x", "Tutup", s=32), 2)
            + seek() + row(ib("shuf", "Acak") + ib("prev", "Sebelumnya") + playbtn(48) + ib("next", "Berikutnya") + ib("rep", "Ulangi") + '<span style="flex:1"></span>' + volume(56), 4), 12, "flex:1;min-width:0") + "</div>")
m2 = (f'<div style="{WIN};width:360px;height:104px;padding:12px;display:flex;gap:12px;align-items:center">' + cv(0, 80, 10)
      + col(row(two("Sunyi Untukmu", "Arunika", "flex:1") + ib("expand", "Kembali ke jendela penuh", s=28), 2)
            + row(ib("prev", "Sebelumnya", s=28) + playbtn(32) + ib("next", "Berikutnya", s=28) + bar(46, 4, "flex:1;margin-left:8px"), 4), 6, "flex:1;min-width:0") + "</div>")
page("Mini", "Pemutar mini", col(sub("Pemutar mini, 600 × 200", 14) + m1 + sub("Ringkas, 360 × 104", 14, "margin-top:32px") + m2, 12, "height:100%;align-items:center;justify-content:center"), "none")

# ---------- O Aturan kaca ----------
def mat(name, where, st):
    return (f'<div style="flex:1;height:200px;border-radius:20px;position:relative;overflow:hidden">'
            f'<div style="position:absolute;inset:0;display:flex">{"".join(cv(k, 120, 0, "height:200px;width:25%") for k in (0, 1, 2, 4))}</div>'
            f'<div style="position:absolute;inset:40px 16px 16px;border-radius:16px;padding:14px 16px;display:flex;flex-direction:column;justify-content:flex-end;{st}"><b style="font-weight:600;font-size:16px">{name}</b><span style="font-size:13px;color:var(--s)">{where}</span></div></div>')


RIM = "box-shadow:inset 0 1px 0 rgba(255,255,255,.3),inset 0 0 0 1px rgba(255,255,255,.08),0 12px 28px rgba(0,0,0,.4);"
mats = row(mat("Isi", "Kartu, baris, grafik. Rata, tanpa kilap", "background:#17191e")
           + mat("Kaca tipis", "Kapsul menu. Blur asli", "background:rgba(14,15,19,.62);backdrop-filter:blur(20px) saturate(1.6);-webkit-backdrop-filter:blur(20px) saturate(1.6);" + RIM)
           + mat("Kaca panggung", "Kartu pemutar. Tanpa blur, hemat CPU", "background:linear-gradient(180deg,rgba(40,42,50,.94),rgba(17,18,22,.96));" + RIM)
           + mat("Kaca tebal", "Menu, palet, dialog. Teks harus jelas", "background:#1b1e24;" + RIM), 16, "flex:none")


def spec(el, a, b):
    return row(f'<span style="width:96px;display:flex;justify-content:center;flex:none">{el}</span>' + two(a, b, "flex:1"), 16, "height:80px;flex:none", "sr")


def panel(ttl, rows):
    return col(h2(ttl) + col("".join(rows), 0, "background:rgba(255,255,255,.05);border-radius:16px;padding:0 16px"), 12, "flex:1;min-width:0")


yes = panel("Boleh mengilap", [
    spec('<span class="glass" style="width:72px;height:40px;border-radius:12px"></span>', "Tepi atas kaca", "Satu garis cahaya 1px, hanya di lapisan melayang"),
    spec(cv(0, 56, 10), "Sampul", "Pantulan diagonal diam"),
    spec('<span class="disc" style="display:block;width:56px;height:56px"></span>', "Piringan hitam", "Ciri khas Lantun, tidak berputar"),
    spec(playbtn(48), "Tombol putar", "Satu-satunya tombol berwarna dan mengilap"),
    spec(bar(60, 4, "width:72px", True), "Kenop geser", "Putih, seperti saklar fisik")])
grad = '<span style="width:72px;height:40px;border-radius:12px;background:linear-gradient(135deg,#8b5cf6,#ec4899,#f59e0b)"></span>'
no = panel("Tidak boleh", [
    spec(grad, "Gradasi warna-warni di kartu atau tombol", "Warna hanya datang dari sampul"),
    spec('<span style="width:40px;height:40px;border-radius:20px;background:#7fdcc6;box-shadow:0 0 24px 6px rgba(127,220,198,.8)"></span>', "Pendar neon", "Bayangan selalu gelap dan dekat"),
    spec('<span style="font-weight:700;font-size:18px;background:linear-gradient(90deg,#7fdcc6,#a78bfa);-webkit-background-clip:text;background-clip:text;color:transparent">Judul</span>', "Teks bergradasi atau bercahaya", "Teks selalu satu warna"),
    spec('<span class="glass" style="width:72px;height:48px;border-radius:12px;display:grid;place-items:center"><span class="glass" style="width:52px;height:28px;border-radius:8px"></span></span>', "Kaca di atas kaca", "Lapisan kedua memakai isian rata"),
    spec('<span style="width:72px;height:40px;border-radius:12px;background:radial-gradient(circle at 30% 30%,rgba(56,189,248,.7),transparent 60%),radial-gradient(circle at 75% 70%,rgba(244,114,182,.7),transparent 60%)"></span>', "Bola cahaya tanpa sumber", "Satu cahaya, dari sampul yang diputar")])
page("Aturan", "Aturan kaca dan kilap", col(title("Aturan kaca dan kilap") + mats + row(yes + no, 24, "align-items:flex-start"), 16, "height:100%;padding:32px 48px"), "none")
