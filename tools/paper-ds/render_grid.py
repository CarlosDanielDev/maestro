#!/usr/bin/env python3
"""Render out/*.json mocks to PNG on an exact character grid (no drift).

Every character sits in its own cell at (col*CELL, row*LINE) with integer
pixel sizes, so borders line up in every row. Colours come from the same
token names Paper uses (values = the dark mock theme in index.html).

Usage: python3 render_grid.py [ids...] [--out DIR]   (default: every mock)
Needs Google Chrome Canary and Pillow.
"""
import argparse, glob, html, json, os, subprocess
from PIL import Image, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
CHROME = "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary"
CELL, LINE, FONT = 8, 16, 13.3333          # JetBrains Mono: 0.6em = 8px exactly
TOKENS = {  # Paper token -> value (dark mock theme, index.html --t-*)
    "--color-terminal-bg": "#2b2f33", "--color-surface-bar": "#353a40",
    "--color-surface-overlay": "#24282c", "--color-text-primary": "#c5c8c6",
    "--color-text-muted": "#80878e", "--color-accent-success": "#b5bd68",
    "--color-accent-warning": "#f0c674", "--color-accent-info": "#8abeb7",
    "--color-accent-error": "#cc6666", "--color-status-completed": "#81a2be",
    "--color-status-retrying": "#b294bb", "--color-selection-bg": "#8abeb7",
    "--color-selection-fg": "#1d1f21",
}
FONTS = os.path.join(HERE, "fonts")


def page(rec):
    ff = "".join(f"@font-face{{font-family:JBM;src:url('file://{FONTS}/JetBrainsMono-{n}.ttf');font-weight:{w};font-style:{s}}}"
                 for n, w, s in [("Regular", 400, "normal"), ("Bold", 700, "normal"), ("Italic", 400, "italic"), ("BoldItalic", 700, "italic")])
    root = ";".join(f"{k}:{v}" for k, v in TOKENS.items())
    W, H = rec["cols"] * CELL, max(rec["rows"], 1) * LINE
    out = []
    for r, line in enumerate(rec["lines"]):
        c = 0
        for s in line["spans"]:
            n = len(s["text"])
            y = r * LINE
            if s["bg"] != "--color-terminal-bg":
                out.append(f'<b style="left:{c*CELL}px;top:{y}px;width:{n*CELL}px;height:{LINE}px;background:var({s["bg"]})"></b>')
            col = f"color-mix(in srgb, var({s['fg']}) 42%, transparent)" if s["dim"] else f"var({s['fg']})"
            st = f"color:{col}" + (";font-weight:700" if s["bold"] else "") + (";font-style:italic" if s["italic"] else "") \
                 + (";text-decoration:underline" if s["underline"] else "")
            for ch in s["text"]:
                if ch != " ":
                    blk = ";font-family:Menlo" if 0x2580 <= ord(ch) <= 0x259F else ""
                    out.append(f'<i style="left:{c*CELL}px;top:{y}px;{st}{blk}">{html.escape(ch)}</i>')
                elif s["underline"]:
                    out.append(f'<i style="left:{c*CELL}px;top:{y}px;{st}">&nbsp;</i>')
                c += 1
    return (f"<!doctype html><meta charset=utf-8><style>{ff}:root{{{root}}}"
            f"body{{margin:0;padding:20px;background:#16181b}}"
            f".t{{position:relative;width:{W}px;height:{H}px;padding:10px 12px;background:var(--color-terminal-bg);border-radius:10px;"
            f"box-sizing:content-box;font:{FONT}px/{LINE}px JBM,monospace;font-variant-ligatures:none}}"
            f".g{{position:absolute;left:12px;top:10px;width:{W}px;height:{H}px}}"
            f"i,b{{position:absolute;display:block}}i{{width:{CELL}px;height:{LINE}px;text-align:center;font-style:normal;white-space:pre;overflow:visible}}"
            f"</style><div class=t><div class=g>{''.join(out)}</div></div>")


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("ids", nargs="*")
    ap.add_argument("--out", default=os.path.join(HERE, "..", "paper-ds-png-grid"))
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True); tmp = os.path.join(HERE, ".tmp"); os.makedirs(tmp, exist_ok=True)
    files = [os.path.join(HERE, "out", i + ".json") for i in a.ids] or \
            [f for f in sorted(glob.glob(os.path.join(HERE, "out", "*.json"))) if not f.endswith("_index.json")]
    for f in files:
        rec = json.load(open(f, encoding="utf-8"))
        hp = os.path.join(tmp, rec["id"] + ".html"); open(hp, "w", encoding="utf-8").write(page(rec))
        raw = os.path.join(tmp, rec["id"] + ".png")
        w = rec["cols"] * CELL + 80; h = rec["rows"] * LINE + 80
        subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files",
                        "--force-device-scale-factor=2", f"--window-size={w},{h}", "--virtual-time-budget=3000",
                        f"--screenshot={raw}", "file://" + hp], capture_output=True)
        im = Image.open(raw).convert("RGB")
        bb = ImageChops.difference(im, Image.new("RGB", im.size, (0x16, 0x18, 0x1b))).getbbox()
        im.crop(bb).save(os.path.join(a.out, rec["id"] + ".png"))
    print(len(files), "->", os.path.abspath(a.out))


if __name__ == "__main__":
    main()
