#!/usr/bin/env python3
"""Turn out/<id>.json terminal mocks into Paper write_html markup built from components.

The mock grid is parsed into components:
  StatusBar / TabBar / CrumbBar / Footer   whole free rows at the top level
  Panel/<Variant> · <title>                boxes found from their corner glyphs
  Row NN                                   every other non-empty run of cells
Inside a row: Title / Hint (box top edge), Gauge (█ fill + ░ track) and
StatusChip/<glyph> <token> (one status glyph) are named groups.

Every component is a frame absolutely placed at (col*8, row*16) inside the
"Grid" frame of a "Terminal <id>" frame. Borders stay as glyph text, one text
node per run of equal style, glyphs that are not on the cell grid get their own
8px box. Colours are only var(--token).

Usage:
  python3 compose.py                 # every mock + the Kit -> compose-out/
  python3 compose.py screen.home.wide168 panels --no-kit
  python3 compose.py --font 'var(--font-term)' --letter-spacing -0.0019em --max-bytes 19456

Output: compose-out/<id>/part-NN.html + manifest.json, compose-out/<id>.html
(whole screen in one file), compose-out/kit.html + compose-out/_kit/.
"""
import argparse, collections, glob, html, json, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
# Chrome rounds font sizes to 0.01px, so 13.3333px is really 13.33px: say so, then every
# engine gets the same advance. Letter-spacing then trims the advance to exactly 8px:
#   Menlo 0.60205em x 13.33 = 8.0253px -> -0.0019em;  JetBrains Mono 0.6em x 13.33 = 7.998px -> +0.00015em
CELL, LINE, FONT_PX = 8, 16, "13.33px"
MENLO_LS, JBM_LS = "-0.0019em", "0.00015em"
DEFAULT_BG = "--color-terminal-bg"

# Box families: tl, tr, bl, br, horizontal, vertical, left tee, right tee
FAMILIES = {
    "plain":  "┌┐└┘─│├┤",
    "thick":  "┏┓┗┛━┃┣┫",
    "round":  "╭╮╰╯─│├┤",
    "double": "╔╗╚╝═║╠╣",
}
VARIANT = {"plain": "Inactive", "thick": "Focused", "round": "Overlay", "double": "Danger"}
PANEL_VARIANTS = ["Inactive", "Focused", "Overlay", "Danger", "Disabled"]
GAUGE_CHARS = set("█▉▊▋▌▍▎▏░")
STATUS = {"●": "dot", "◐": "half", "○": "ring", "✗": "fail", "✓": "ok", "✕": "x", "◆": "diamond",
          "◇": "diamond-open", "⇡": "pushed", "⊘": "blocked", "↻": "retry", "■": "square"}


def on_grid(ch):
    o = ord(ch)
    return o < 0x100 or 0x2500 <= o <= 0x259F


def is_block(ch):
    return 0x2580 <= ord(ch) <= 0x259F


class Cell:
    __slots__ = ("ch", "fg", "bg", "bold", "dim", "italic", "underline", "span")

    def __init__(self, ch, s, span=0):
        self.ch, self.span = ch, span
        self.fg, self.bg = s["fg"], s["bg"]
        self.bold, self.dim, self.italic, self.underline = s["bold"], s["dim"], s["italic"], s["underline"]

    def key(self):
        return (self.fg, self.dim, self.bold, self.italic, self.underline)

    def plain_space(self):
        return self.ch == " " and not self.underline


def load_grid(rec):
    return [[Cell(ch, s, k) for k, s in enumerate(line["spans"]) for ch in s["text"]] for line in rec["lines"]]


def spills(cl):
    """Glyph whose ink can reach into the next cell (fallback glyphs, box drawing, blocks, italics)."""
    return not on_grid(cl.ch) or 0x2500 <= ord(cl.ch) <= 0x259F or cl.italic


# ---------------------------------------------------------------- box detection
class Box:
    def __init__(self, r0, c0, r1, c1, fam, dim):
        self.r0, self.c0, self.r1, self.c1, self.fam = r0, c0, r1, c1, fam
        self.variant = "Disabled" if fam == "plain" and dim else VARIANT[fam]
        self.children, self.parent, self.covered_by, self.z = [], None, [], 0

    def contains(self, o):  # o strictly inside my interior
        return self.r0 < o.r0 and o.r1 < self.r1 and self.c0 < o.c0 and o.c1 < self.c1

    def intersects(self, o):
        return not (o.r0 > self.r1 or o.r1 < self.r0 or o.c0 > self.c1 or o.c1 < self.c0)


def find_boxes(g):
    rows, boxes = len(g), []
    for r in range(rows):
        cols = len(g[r])
        for c in range(cols):
            ch = g[r][c].ch
            fam = next((f for f, s in FAMILIES.items() if s[0] == ch), None)
            if not fam:
                continue
            tl, tr, bl, br, h, v, lt, rt = FAMILIES[fam]
            r1 = None
            for rr in range(r + 1, rows):
                x = g[rr][c].ch
                if x == bl: r1 = rr; break
                if x not in (v, lt): break
            if r1 is None:
                continue
            for c1 in range(c + 1, cols):
                if g[r][c1].ch != tr:
                    continue
                if g[r1][c1].ch == br and all(g[rr][c1].ch in (v, rt) for rr in range(r + 1, r1)):
                    boxes.append(Box(r, c, r1, c1, fam, g[r][c].dim))
                    break
    # nesting tree (largest first so a parent is placed before its children)
    boxes.sort(key=lambda b: -((b.r1 - b.r0 + 1) * (b.c1 - b.c0 + 1)))
    kept, problems = [], []
    for b in boxes:
        parents = [p for p in kept if p.contains(b)]
        for p in kept:
            if p.intersects(b) and not p.contains(b):
                top, under = (p, b) if on_top(g, p, b) else (b, p)
                under.covered_by.append(top); top.z = max(top.z, under.z + 1)
                problems.append(f"overlap: {top.variant} r{top.r0}c{top.c0} drawn over {under.variant} r{under.r0}c{under.c0}")
        if parents:
            b.parent = min(parents, key=lambda p: (p.r1 - p.r0) * (p.c1 - p.c0))
            b.parent.children.append(b)
        kept.append(b)
    return [b for b in kept if b.parent is None], kept, problems


def on_top(g, a, b):
    """True if box a is drawn over box b: where their borders cross, a's glyph wins."""
    A, B = FAMILIES[a.fam], FAMILIES[b.fam]
    va = vb = 0
    for r in (b.r0, b.r1):
        for c in (a.c0, a.c1):
            if a.r0 < r < a.r1 and b.c0 < c < b.c1:
                va += g[r][c].ch == A[5]; vb += g[r][c].ch == B[4]
    for r in (a.r0, a.r1):
        for c in (b.c0, b.c1):
            if b.r0 < r < b.r1 and a.c0 < c < a.c1:
                va += g[r][c].ch == A[4]; vb += g[r][c].ch == B[5]
    if va != vb:
        return va > vb
    return (a.r1 - a.r0) * (a.c1 - a.c0) < (b.r1 - b.r0) * (b.c1 - b.c0)


def edge_groups(cells, h):
    """Text groups on a box edge (between the corners): list of (start, end) offsets, trimmed."""
    out, cur = [], None
    for i, cl in enumerate(cells):
        if cl.ch == h:
            if cur is not None: out.append(cur); cur = None
        elif cur is None:
            cur = [i, i + 1]
        else:
            cur[1] = i + 1
    if cur is not None: out.append(cur)
    res = []
    for a, b in out:
        while a < b and cells[a].ch == " ": a += 1
        while b > a and cells[b - 1].ch == " ": b -= 1
        if a < b: res.append((a, b))
    return res


# ---------------------------------------------------------------- node model
class Node:
    def __init__(self, name=None, style="", children=None, text=None, meta=None):
        self.name, self.style, self.children, self.text, self.meta = name, style, children or [], text, meta

    def html(self, open_only=False):
        ln = f' layer-name="{html.escape(self.name, quote=True)}"' if self.name else ""
        head = f'<div{ln} style="{self.style}">'
        if open_only:
            return head
        if self.text is not None:
            return head + html.escape(self.text, quote=False) + "</div>"
        return head + "".join(c.html() for c in self.children) + "</div>"

    def count(self):
        if self.text is not None:
            return (0, 1)
        f, t = 1, 0
        for c in self.children:
            a, b = c.count(); f += a; t += b
        return (f, t)


def color_css(fg, dim):
    return f"color:color-mix(in srgb, var({fg}) 42%, transparent)" if dim else f"color:var({fg})"


class Composer:
    def __init__(self, font="var(--font-term)", letter_spacing=MENLO_LS, block_font="Menlo"):
        self.font, self.ls, self.block_font = font, letter_spacing, block_font
        self.font_css = (f"font-family:{font};font-size:{FONT_PX};line-height:{LINE}px;"
                         f"letter-spacing:{letter_spacing};font-variant-ligatures:none")
        self.stats = collections.defaultdict(collections.Counter)

    # ---- text runs
    def text_nodes(self, cells, last_in_container):
        runs = []  # [kind, key, chars, cell]
        for cl in cells:
            if not on_grid(cl.ch):
                runs.append(["g", cl.key(), cl.ch, cl]); continue
            kind = "b" if is_block(cl.ch) else "t"
            if cl.plain_space():
                if runs and runs[-1][0] == "t" and not (runs[-1][1] and runs[-1][1][4]): runs[-1][2] += " "
                else: runs.append(["t", None, " ", cl])
                continue
            if runs and runs[-1][0] == kind == "t" and runs[-1][1] is None and not cl.underline:
                runs[-1][1] = cl.key(); runs[-1][2] += cl.ch; runs[-1][3] = cl; continue
            if runs and runs[-1][0] == kind and runs[-1][1] == cl.key():
                runs[-1][2] += cl.ch; continue
            runs.append([kind, cl.key(), cl.ch, cl])
        out = []
        for i, (kind, key, chars, cl) in enumerate(runs):
            w = len(chars) * CELL
            text = chars
            if kind == "t" and (key is None or not key[4]):
                text = chars.rstrip(" ")
            if not text:
                if i == len(runs) - 1 and last_in_container:
                    continue
                out.append(Node(style=f"width:{w}px;flex-shrink:0")); continue
            fg, dim, bold, italic, ul = key if key else ("--color-text-primary", False, False, False, False)
            st = [f"width:{w}px;flex-shrink:0", color_css(fg, dim)]
            if bold: st.append("font-weight:700")
            if italic: st.append("font-style:italic")
            if ul: st.append("text-decoration:underline")
            if kind == "b": st.append(f"font-family:{self.block_font};letter-spacing:{MENLO_LS}")
            if kind == "g": st.append("text-align:center")
            st.append("white-space:pre")  # never wrap: Paper's Menlo can be a hair wider than the 8px cell
            name = None
            if kind == "g" and chars in STATUS:
                name = f"StatusChip/{chars} {fg[8:] if fg.startswith('--color-') else fg}{' dim' if dim else ''}"
                self.stats["StatusChip"][(chars, fg, dim, bold, cl.bg)] += 1
            out.append(Node(name=name, style=";".join(st), text=text))
        return out

    def bg_split(self, cells, last_in_container):
        out, i = [], 0
        while i < len(cells):
            j = i
            while j < len(cells) and cells[j].bg == cells[i].bg:
                # the reference paints one background rect per source span, over the glyph before it:
                # split the frame there so a spilling glyph is covered the same way
                if j > i and cells[j].bg != DEFAULT_BG and cells[j].span != cells[j - 1].span and spills(cells[j - 1]):
                    break
                j += 1
            part, last = cells[i:j], last_in_container and j == len(cells)
            if cells[i].bg == DEFAULT_BG:
                out += self.text_nodes(part, last)
            else:
                out.append(Node(style=f"display:flex;width:{len(part) * CELL}px;height:{LINE}px;flex-shrink:0;background:var({cells[i].bg})",
                                children=self.text_nodes(part, True)))
            i = j
        return out

    def row_children(self, cells, groups):
        """groups: list of (a, b, name) offsets inside cells, sorted, not overlapping."""
        out, i = [], 0
        for a, b, name in groups + [(len(cells), len(cells), None)]:
            if i < a:
                out += self.bg_split(cells[i:a], a == len(cells))
            if name:
                out.append(Node(name=name, style=f"display:flex;width:{(b - a) * CELL}px;flex-shrink:0",
                                children=self.bg_split(cells[a:b], True)))
            i = b
        return out

    def gauge_groups(self, cells):
        gs, i = [], 0
        while i < len(cells):
            if cells[i].ch in GAUGE_CHARS:
                j = i
                while j < len(cells) and cells[j].ch in GAUGE_CHARS: j += 1
                run = cells[i:j]
                if j - i >= 2 and any(c.ch == "░" for c in run):
                    gs.append((i, j, "Gauge"))
                    fill = next((c for c in run if c.ch != "░"), None)
                    track = next(c for c in run if c.ch == "░")
                    self.stats["Gauge"][((fill.fg, fill.dim) if fill else None, (track.fg, track.dim))] += 1
                i = j
            else:
                i += 1
        return gs

    def segment(self, g, r, a, b, name, x0, y0, groups=None):
        """Cells g[r][a:b] -> absolute flex row frame (None if only plain spaces)."""
        cells = g[r][a:b]
        lo, hi = 0, len(cells)
        while lo < hi and cells[lo].plain_space() and cells[lo].bg == DEFAULT_BG: lo += 1
        while hi > lo and cells[hi - 1].plain_space() and cells[hi - 1].bg == DEFAULT_BG: hi -= 1
        if lo == hi:
            return None
        if groups is not None:
            groups = [(x - lo, y - lo, n) for x, y, n in groups]
        else:
            groups = self.gauge_groups(cells[lo:hi])
        kids = self.row_children(cells[lo:hi], groups)
        st = f"position:absolute;left:{(a + lo - x0) * CELL}px;top:{(r - y0) * LINE}px;width:{(hi - lo) * CELL}px;height:{LINE}px;display:flex"
        return Node(name=name, style=st, children=kids, meta={"r": r, "c": a + lo, "w": hi - lo})

    # ---- containers
    def free_ranges(self, r, a, b, kids):
        ranges = [(a, b)]
        for k in kids:
            if k.r0 <= r <= k.r1:
                nxt = []
                for x, y in ranges:
                    if k.c0 > x: nxt.append((x, min(y, k.c0)))
                    if k.c1 + 1 < y: nxt.append((max(x, k.c1 + 1), y))
                ranges = [(x, y) for x, y in nxt if x < y]
        return ranges

    def panel(self, g, box, x0, y0, names, comps, path):
        fam = FAMILIES[box.fam]
        holes = box.children + box.covered_by
        mask = Cell(fam[4], {"fg": "", "bg": DEFAULT_BG, "bold": False, "dim": False, "italic": False, "underline": False})
        top = [mask if any(h.r0 <= box.r0 <= h.r1 and h.c0 <= c <= h.c1 for h in box.covered_by) else g[box.r0][c]
               for c in range(box.c0 + 1, box.c1)]
        tg = edge_groups(top, fam[4])
        title = "".join(c.ch for c in top[tg[0][0]:tg[0][1]]) if tg else ""
        hint = "".join(c.ch for c in top[tg[-1][0]:tg[-1][1]]) if len(tg) > 1 else ""
        corner = g[box.r0][box.c0]
        name = uniq(f"Panel/{box.variant}" + (f" · {title}" if title else ""), names)
        here = path + [name]
        w, h = box.c1 - box.c0 + 1, box.r1 - box.r0 + 1
        info = {"type": "Panel", "variant": box.variant, "name": name, "path": " / ".join(here), "col": box.c0, "row": box.r0,
                "w": w, "h": h, "title": title, "hint": hint,
                "border": {"fg": corner.fg, "dim": corner.dim}}
        if tg:
            tc = top[tg[0][0]]
            info["title_style"] = {"fg": tc.fg, "bold": tc.bold, "dim": tc.dim, "italic": tc.italic}
            self.stats["Panel"][(box.variant, corner.fg, corner.dim, tc.fg, tc.bold, tc.dim)] += 1
        else:
            self.stats["Panel"][(box.variant, corner.fg, corner.dim, None, None, None)] += 1
        comps.append(info)
        kids, inner_names = [], {}
        items = []
        for r in range(box.r0, box.r1 + 1):
            rname = "Top" if r == box.r0 else "Bottom" if r == box.r1 else f"Row {r - box.r0:02d}"
            groups = None
            if r == box.r0:
                groups = [(1 + a, 1 + b, "Title" if i == 0 else "Hint") for i, (a, b) in enumerate(tg)
                          if i == 0 or (i == len(tg) - 1 and len(tg) > 1)]
            for k, (a, b) in enumerate(self.free_ranges(r, box.c0, box.c1 + 1, holes)):
                gr = None
                if groups is not None:
                    gr = [(x + box.c0 - a, y + box.c0 - a, n) for x, y, n in groups if a <= x + box.c0 and y + box.c0 <= b]
                n = self.segment(g, r, a, b, uniq(rname, inner_names), box.c0, box.r0, gr)
                if n: items.append(((r, a), n))
        for ch in box.children:
            items.append(((ch.z, ch.r0, ch.c0), self.panel(g, ch, box.c0, box.r0, inner_names, comps, here)))
        items = [((0,) + k if len(k) == 2 else k, n) for k, n in items]
        items.sort(key=lambda t: t[0])
        st = (f"position:absolute;left:{(box.c0 - x0) * CELL}px;top:{(box.r0 - y0) * LINE}px;"
              f"width:{w * CELL}px;height:{h * LINE}px")
        if path and len(path) == 2:  # top-level component: carries the font so it stands alone
            st += ";" + self.font_css
        return Node(name=name, style=st, children=[n for _, n in items], meta=info)

    def compose(self, rec):
        g = load_grid(rec)
        roots, allboxes, problems = find_boxes(g)
        rows, cols = rec["rows"], rec["cols"]
        screen = rec.get("variant") != "spec"
        term = f"Terminal {rec['id']}"
        path = [term, "Grid"]
        names, comps, items = {}, [], []
        for r in range(rows):
            ranges = self.free_ranges(r, 0, cols, roots)
            full = ranges == [(0, cols)]
            for a, b in ranges:
                role = row_role(g[r], r, rows, screen) if full else None
                nm = uniq(role or f"Row {r:02d}", names)
                n = self.segment(g, r, a, b, nm, 0, 0)
                if n:
                    n.style += ";" + self.font_css
                    n.meta.update(type=role or "Row", name=nm, path=" / ".join(path + [nm]), col=n.meta["c"], row=r, h=1)
                    comps.append(n.meta); items.append(((r, n.meta["c"]), n))
                    self.stats[role or "Row"]["n"] += 1
        for b in roots:
            items.append(((b.z, b.r0, b.c0), self.panel(g, b, 0, 0, names, comps, path)))
        items = [((0,) + k if len(k) == 2 else k, n) for k, n in items]
        items.sort(key=lambda t: t[0])
        for c in comps:
            for k in ("r", "c"): c.pop(k, None)
        W, H = cols * CELL, rows * LINE
        grid = Node(name="Grid", style=f"position:relative;width:{W}px;height:{H}px;flex-shrink:0",
                    children=[n for _, n in items])
        termn = Node(name=term, style=(f"display:flex;box-sizing:border-box;width:{W + 24}px;height:{H + 20}px;padding:10px 12px;"
                                       f"background:var(--color-terminal-bg);border-radius:10px;{self.font_css}"),
                     children=[grid])
        return termn, comps, problems


def row_role(cells, r, rows, screen):
    text = "".join(c.ch for c in cells)
    if text.startswith(" MAESTRO ") or sum(c.bg == "--color-surface-bar" for c in cells) * 2 >= len(cells):
        return "StatusBar"
    if re.match(r"^\s*1 \S+\s+2 \S", text):
        return "TabBar"
    if screen and r == 1:
        return "CrumbBar"
    # hint row: key (bold warning) + label pairs, at least two keys, first visible span is a key
    vis = [c for c in cells if c.ch != " "]
    keys = sum(1 for i, c in enumerate(cells) if c.ch != " " and c.bold and c.fg == "--color-accent-warning"
               and (i == 0 or not (cells[i - 1].bold and cells[i - 1].fg == "--color-accent-warning")))
    if vis and vis[0].bold and vis[0].fg == "--color-accent-warning" and keys >= 2 and any(c.fg == "--color-text-muted" for c in vis):
        return "Footer"
    if screen and r == rows - 1:
        return "Footer"
    return None


def uniq(name, names):
    names[name] = names.get(name, 0) + 1
    return name if names[name] == 1 else f"{name} #{names[name]}"


# ---------------------------------------------------------------- part splitting
def split_parts(chain, max_bytes):
    """chain: nodes from the written root down to the container that receives the components
    ([Terminal, Grid] for a screen, [Kit] for the kit).
    Returns [(mode, parent_path, html, [component names])]; part 0 is the empty shell."""
    if not isinstance(chain, (list, tuple)):
        chain = [chain, chain.children[0]]
    shell = "".join(n.html(open_only=True) for n in chain) + "</div>" * len(chain)
    parts = [("write", None, shell, [])]
    base = [n.name for n in chain]

    def add(nodes, parent):
        cur, names = "", []
        for n in nodes:
            h = n.html()
            if len(h.encode()) > max_bytes and n.children:
                if cur: parts.append(("insert-children", list(parent), cur, names)); cur, names = "", []
                split_node(n, parent)
                continue
            if cur and len((cur + h).encode()) > max_bytes:
                parts.append(("insert-children", list(parent), cur, names)); cur, names = "", []
            cur += h; names.append(n.name)
        if cur: parts.append(("insert-children", list(parent), cur, names))

    def split_node(n, parent):
        head, tail, k = n.html(open_only=True), "</div>", 0
        body = ""
        while k < len(n.children):
            h = n.children[k].html()
            if len((head + body + h + tail).encode()) > max_bytes: break
            body += h; k += 1
        parts.append(("insert-children", list(parent), head + body + tail, [n.name]))
        if k < len(n.children):
            add(n.children[k:], parent + [n.name])

    add(chain[-1].children, base)
    return parts


# ---------------------------------------------------------------- kit
def kit_recs(stats, recs_by_id):
    """Synthetic mocks, one per master. Styles come from the most common real use."""
    def span(t, fg="--color-text-primary", bg=DEFAULT_BG, bold=False, dim=False, italic=False, underline=False):
        return {"text": t, "fg": fg, "bg": bg, "bold": bold, "dim": dim, "italic": italic, "underline": underline, "reverse": False}

    def mk(id_, cols, lines):
        for l in lines:
            n = sum(len(s["text"]) for s in l)
            if n < cols: l.append(span(" " * (cols - n)))
        return {"id": id_, "variant": "spec", "section": {"id": "kit", "num": "04", "title": "Components"},
                "cols": cols, "rows": len(lines), "lines": [{"spans": l} for l in lines]}

    out = []
    out.append(mk("Kit · Terminal", 40, [[span(" ")], [span(" $ ", "--color-text-muted"), span("maestro")], [span(" ")]]))
    out.append(mk("Kit · Row", 40, [[span(" label ", "--color-text-muted"), span("value"), span("  "), span("note", "--color-accent-info")]]))
    pstats = stats["Panel"]
    for v in PANEL_VARIANTS:
        best = max((k for k in pstats if k[0] == v and k[3]), key=lambda k: pstats[k], default=None) or \
               max((k for k in pstats if k[0] == v), key=lambda k: pstats[k], default=(v, "--color-text-muted", v == "Disabled", "--color-text-primary", True, v == "Disabled"))
        _, bfg, bdim, tfg, tbold, tdim = best
        tfg = tfg or "--color-text-primary"
        fam = {"Inactive": "plain", "Disabled": "plain", "Focused": "thick", "Overlay": "round", "Danger": "double"}[v]
        tl, tr, bl, br, h, vv, _, _ = FAMILIES[fam]
        W = 34
        b = dict(fg=bfg, dim=bdim)
        title, hint = "Title", "hint"
        top = [span(tl + " ", **b), span(title, tfg, bold=bool(tbold), dim=bool(tdim)),
               span(" " + h * (W - 6 - len(title) - len(hint)) + " ", **b), span(hint, "--color-text-muted", dim=bdim), span(" " + tr, **b)]
        body = [span(vv, **b), span(" content", "--color-text-primary", dim=bdim), span(" " * (W - 2 - 8)), span(vv, **b)]
        empty = [span(vv, **b), span(" " * (W - 2)), span(vv, **b)]
        bot = [span(bl + h * (W - 2) + br, **b)]
        out.append(mk(f"Kit · Panel/{v}", W, [top, body, empty, bot]))
    for rid, nm in (("statusbar", "StatusBar"), ("tabs", "TabBar"), ("footers", "Footer")):
        out.append(mk(f"Kit · {nm}", recs_by_id[rid]["cols"], [list(recs_by_id[rid]["lines"][0]["spans"])]))
    # one chip per glyph x colour (dim counts as a colour); bold = how it is used most
    chips = collections.Counter()
    for (ch, fg, dim, bold, bg), n in stats["StatusChip"].items():
        chips[(ch, fg, dim, bg)] += 0
    bold_of = {k: max((False, True), key=lambda b: stats["StatusChip"].get(k[:3] + (b, k[3]), 0)) for k in chips}
    order = sorted(chips, key=lambda k: (list(STATUS).index(k[0]), k[3] != DEFAULT_BG, k[3], k[1], k[2]))
    lines = [[span(" "), span(ch, fg, bg, bold=bold_of[(ch, fg, dim, bg)], dim=dim),
              span(" " + fg[8:] + (" dim" if dim else "") + ("" if bg == DEFAULT_BG else " on " + bg[8:]), "--color-text-muted")]
             for ch, fg, dim, bg in order]
    out.append(mk("Kit · StatusChip", 40, lines))
    gst = stats["Gauge"]
    (ffg, fdim), (tfg, tdim) = max((k for k in gst if k[0]), key=lambda k: gst[k])
    out.append(mk("Kit · Gauge", 40, [[span(" "), span("█" * 12, ffg, dim=fdim), span("░" * 8, tfg, dim=tdim), span("  60%", "--color-text-muted")]]))
    return out


def kit_frame(terms):
    return Node(name="Kit", style="display:flex;flex-direction:column;gap:24px;padding:24px", children=terms)


# ---------------------------------------------------------------- main
def all_recs():
    return {json.load(open(f, encoding="utf-8"))["id"]: json.load(open(f, encoding="utf-8"))
            for f in sorted(glob.glob(os.path.join(HERE, "out", "*.json"))) if not f.endswith("_index.json")}


def write_screen(outdir, key, term, comps, problems, max_bytes, parts=None):
    d = os.path.join(outdir, key); os.makedirs(d, exist_ok=True)
    for f in glob.glob(os.path.join(d, "part-*.html")): os.remove(f)
    parts = parts or split_parts(term, max_bytes)
    entries = []
    for i, (mode, parent, h, names) in enumerate(parts):
        fn = f"part-{i:02d}.html"
        open(os.path.join(d, fn), "w", encoding="utf-8").write(h)
        entries.append({"file": fn, "bytes": len(h.encode()), "mode": mode, "parent": " / ".join(parent) if parent else None,
                        "parent_path": parent, "components": names})
    frames, texts = term.count()
    man = {"id": key, "terminal": term.name, "parts": entries, "max_part_bytes": max(e["bytes"] for e in entries),
           "nodes": {"frames": frames, "texts": texts, "total": frames + texts},
           "components": comps, "problems": problems}
    json.dump(man, open(os.path.join(d, "manifest.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    if not key.startswith("_"):
        open(os.path.join(outdir, key + ".html"), "w", encoding="utf-8").write(term.html())
    return man


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("ids", nargs="*")
    ap.add_argument("--out", default=os.path.join(HERE, "compose-out"))
    ap.add_argument("--font", default="var(--font-term)", help="CSS font-family value for terminal text")
    ap.add_argument("--letter-spacing", default=MENLO_LS, help="Menlo needs -0.0019em for an 8px cell; JetBrains Mono needs 0.00015em")
    ap.add_argument("--block-font", default="Menlo", help="font for block glyphs U+2580-259F (matches render_grid.py)")
    ap.add_argument("--max-bytes", type=int, default=19456)
    ap.add_argument("--no-kit", action="store_true")
    a = ap.parse_args()
    recs = all_recs()
    comp = Composer(a.font, a.letter_spacing, a.block_font)
    ids = a.ids or list(recs)
    os.makedirs(a.out, exist_ok=True)
    summary = collections.Counter(); biggest = None
    for i in ids:
        term, comps, problems = comp.compose(recs[i])
        man = write_screen(a.out, i, term, comps, problems, a.max_bytes)
        for c in comps:
            summary["Panel/" + c["variant"] if c["type"] == "Panel" else c["type"]] += 1
        for p in problems: print(f"{i}: {p}")
        if not biggest or man["nodes"]["total"] > biggest[1]["nodes"]["total"]: biggest = (i, man)
    if not a.no_kit:
        if a.ids:  # kit styles need stats from every mock
            comp2 = Composer(a.font, a.letter_spacing, a.block_font)
            for r in recs.values(): comp2.compose(r)
            stats = comp2.stats
        else:
            stats = comp.stats
        kc = Composer(a.font, a.letter_spacing, a.block_font)
        terms = [kc.compose(r)[0] for r in kit_recs(stats, recs)]
        kit = kit_frame(terms)
        open(os.path.join(a.out, "kit.html"), "w", encoding="utf-8").write(kit.html())
        parts = split_parts([kit], a.max_bytes)
        write_screen(a.out, "_kit", kit, [{"master": t.name} for t in terms], [], a.max_bytes, parts)
        json.dump([r for r in kit_recs(stats, recs)], open(os.path.join(a.out, "_kit", "kit-recs.json"), "w", encoding="utf-8"), ensure_ascii=False)
    print("components:", dict(sorted(summary.items())))
    if biggest:
        print("largest:", biggest[0], "parts", len(biggest[1]["parts"]), "nodes", biggest[1]["nodes"])
    json.dump({"components": dict(sorted(summary.items()))}, open(os.path.join(a.out, "summary.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
