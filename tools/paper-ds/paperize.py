#!/usr/bin/env python3
"""Turn one out/<id>.json mock into Paper write_html markup (tokens only, no hex).

Usage: python3 paperize.py out/<id>.json [--name LAYER] > mock.html
Layout: one "Terminal" frame -> one "row NN" frame per line -> one Text per run of
equal background. Each run has a fixed width = chars x CELL so glyph-width
differences can never shift the next run (columns stay on the cell grid).
"""
import argparse, html, json

FONT_PX, CELL_PX, LINE_PX = 13.3333, 8, 16  # same grid as render_grid.py; Menlo (0.602em) sits in fixed cells


def on_grid(ch):
    """True if Menlo draws ch at cell width in Paper: ASCII, Latin-1, box drawing, blocks."""
    o = ord(ch)
    return o < 0x250 or 0x2500 <= o <= 0x259F


def span_css(s):
    css = [] if s["fg"] == "--color-text-primary" and not s["dim"] else [f"color:var({s['fg']})"]
    if s["dim"]: css = [f"color:color-mix(in srgb, var({s['fg']}) 42%, transparent)"]
    if s["bold"]: css.append("font-weight:700")
    if s["italic"]: css.append("font-style:italic")
    if s["underline"]: css.append("text-decoration:underline")
    return ";".join(css)


def runs(spans):
    out = []
    for s in spans:
        if out and out[-1][0] == s["bg"]: out[-1][1].append(s)
        else: out.append((s["bg"], [s]))
    return out


def render(rec, name=None, rows_range=None):
    """rows_range=(a, b): only rows a..b-1, emitted as bare row frames (insert-children
    into the existing Terminal frame). None: the whole Terminal frame."""
    rows = []
    for i, line in enumerate(rec["lines"]):
        if rows_range and not (rows_range[0] <= i < rows_range[1]): continue
        parts = []
        for bg, ss in runs(line["spans"]):
            n = sum(len(s["text"]) for s in ss)
            bgcss = "" if bg == "--color-terminal-bg" else f";background:var({bg})"
            # Split the run into on-grid text chunks and single off-grid glyph cells.
            chunks, cur = [], []
            for s in ss:
                for ch in s["text"]:
                    if on_grid(ch):
                        if cur and cur[-1][0] is s: cur[-1][1].append(ch)
                        else: cur.append((s, [ch]))
                    else:
                        if cur: chunks.append(("t", cur)); cur = []
                        chunks.append(("g", [(s, [ch])]))
            if cur: chunks.append(("t", cur))
            for kind, segs in chunks:
                k = sum(len(c) for _, c in segs)
                inner = "".join((f'<span style="{span_css(s)}">' if span_css(s) else "<span>") + html.escape("".join(c), quote=False) + "</span>" for s, c in segs)
                align = ";text-align:center" if kind == "g" else ""
                parts.append(f'<div style="width:{k * CELL_PX:.2f}px;flex-shrink:0;white-space:pre;overflow:visible{bgcss}{align}">{inner}</div>')
        rows.append(f'<div layer-name="row {i:02d}" style="display:flex;height:{LINE_PX}px">{"".join(parts)}</div>')
    if rows_range: return "".join(rows)
    w = rec["cols"] * CELL_PX
    return (f'<div layer-name="{html.escape(name or rec["id"])}" style="display:flex;flex-direction:column;'
            f'width:{w + 24:.1f}px;padding:10px 12px;background:var(--color-terminal-bg);border-radius:10px;'
            f'font-family:var(--font-term);font-size:{FONT_PX}px;line-height:{LINE_PX}px;color:var(--color-text-primary)">'
            + "".join(rows) + "</div>")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("json"); ap.add_argument("--name")
    ap.add_argument("--rows", help="a:b, emit only rows a..b-1 as bare row frames")
    ap.add_argument("--empty", action="store_true", help="emit the Terminal frame with no rows")
    a = ap.parse_args()
    rec = json.load(open(a.json, encoding="utf-8"))
    if a.empty: rec = dict(rec, lines=[])
    rr = tuple(int(x) for x in a.rows.split(":")) if a.rows else None
    print(render(rec, a.name, rr))
