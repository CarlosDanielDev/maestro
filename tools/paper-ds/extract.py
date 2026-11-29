#!/usr/bin/env python3
"""Extract every terminal mock in docs/design-system/index.html to JSON.

Re-runnable: when index.html changes, run again and diff out/ (git diff --no-index
or `diff -r`). See README.md.
"""
import argparse, html, json, os, re, subprocess, sys
from html.parser import HTMLParser

HERE = os.path.dirname(os.path.abspath(__file__))
# Repo-relative default: this script lives at <repo>/tools/paper-ds/. Override with --src.
DEFAULT_SRC = os.path.join(HERE, "..", "..", "docs", "design-system", "index.html")
CHROME = "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary"

# Mock CSS class -> Paper token name (tokens live in the Paper file "maestro").
FG = {
    "fg": "--color-text-primary", "mu": "--color-text-muted",
    "a": "--color-accent-success", "w": "--color-accent-warning",
    "i": "--color-accent-info", "e": "--color-accent-error",
    "bl": "--color-status-completed", "mg": "--color-status-retrying",
}
REV = {"rv-a": "--color-accent-success", "rv-w": "--color-accent-warning",
       "rv-i": "--color-accent-info", "rv-e": "--color-accent-error",
       "rv-fg": "--color-text-primary"}
BG = {"bar": "--color-surface-bar", "pn": "--color-surface-overlay"}
KNOWN = set(FG) | set(REV) | set(BG) | {"b", "d", "it", "u", "sel", "cw", "term", "spec", ""}
DEFAULT_FG, DEFAULT_BG = "--color-text-primary", "--color-terminal-bg"

# Clicks "Compact 88" in every screen demo after load, so one DOM dump holds compact views.
COMPACT_JS = """<script>window.addEventListener('load',()=>setTimeout(()=>{
document.querySelectorAll('.screen-demo').forEach(d=>{const b=[...d.querySelectorAll('button')]
.find(x=>/^Compact/.test(x.textContent.trim()));if(b)b.click();});},500));</script></body>"""


class Spans(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack, self.lines, self.unknown = [], [[]], set()

    def handle_starttag(self, tag, attrs):
        self.stack.append((dict(attrs).get("class") or "").split())

    def handle_endtag(self, tag):
        if self.stack:
            self.stack.pop()

    def handle_data(self, data):
        cls = [c for level in self.stack for c in level]
        st = {"fg": DEFAULT_FG, "bg": DEFAULT_BG, "bold": False, "dim": False,
              "italic": False, "underline": False, "reverse": False}
        for c in cls:
            if c in FG: st["fg"] = FG[c]
            elif c in BG: st["bg"] = BG[c]
            elif c in REV: st.update(bg=REV[c], fg=DEFAULT_BG, reverse=True)
            elif c == "sel": st.update(bg="--color-selection-bg", fg="--color-selection-fg", reverse=True)
            elif c == "b": st["bold"] = True
            elif c == "d": st["dim"] = True
            elif c == "it": st["italic"] = True
            elif c == "u": st["underline"] = True
            elif c not in KNOWN: self.unknown.add(c)
        parts = data.split("\n")
        for i, p in enumerate(parts):
            if i: self.lines.append([])
            if p:
                cur = self.lines[-1]
                if cur and all(cur[-1][k] == v for k, v in st.items()):
                    cur[-1]["text"] += p
                else:
                    cur.append(dict(text=p, **st))


# Clicks every Breakpoint x State combination of every screen demo and copies each
# rendered <pre> into a hidden holder, so one DOM dump holds all variants.
VARIANTS_JS = """<script>window.addEventListener('load',()=>setTimeout(()=>{
const hold=document.createElement('div');hold.id='__variants';hold.hidden=true;document.body.appendChild(hold);
document.querySelectorAll('.screen-demo').forEach(d=>{
 const groups=[...d.querySelectorAll('.ctl .seg')].map(s=>[...s.querySelectorAll('button')]);
 const labels=[...d.querySelectorAll('.ctl label')].map(l=>l.textContent.trim());
 const combos=groups.reduce((acc,g)=>acc.flatMap(a=>g.map(b=>a.concat([b]))),[[]]);
 combos.forEach(c=>{c.forEach(b=>b.click());const pre=d.querySelector('pre.term');
  const box=document.createElement('div');box.className='__v';box.dataset.screen=d.dataset.screen;
  box.dataset.combo=JSON.stringify(c.map((b,i)=>[labels[i]||('g'+i),b.textContent.trim()]));
  box.appendChild(pre.cloneNode(true));hold.appendChild(box);});
 groups.forEach(g=>g[0]&&g[0].click());});
},500));</script></body>"""


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")


def parse_pre(inner):
    p = Spans(); p.feed(inner)
    lines = p.lines
    while lines and not lines[-1]: lines.pop()
    cols = max((sum(len(s["text"]) for s in l) for l in lines), default=0)
    return {"cols": cols, "rows": len(lines), "lines": [{"spans": l} for l in lines]}, p.unknown


def dump_dom(src, compact, tmpdir):
    path = src
    if compact:
        path = os.path.join(tmpdir, "compact.html")
        with open(src, encoding="utf-8") as f: s = f.read()
        with open(path, "w", encoding="utf-8") as f: f.write(s.replace("</body>", COMPACT_JS, 1))
    out = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--virtual-time-budget=15000",
                          "--dump-dom", "file://" + path], capture_output=True, text=True, check=True)
    return out.stdout


def section_of(dom, pos):
    """Nearest preceding <h2> (id, number, title) for a mock at byte offset pos."""
    best = None
    for m in re.finditer(r'<h2(?: id="([^"]*)")?><span class="n">([^<]*)</span>(.*?)</h2>', dom[:pos]):
        best = m
    if not best: return {"id": None, "num": None, "title": None}
    return {"id": best.group(1), "num": best.group(2), "title": re.sub(r"<[^>]+>", "", html.unescape(best.group(3))).strip()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=DEFAULT_SRC)
    ap.add_argument("--out", default=os.path.join(HERE, "out"))
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    tmp = os.path.join(HERE, ".tmp"); os.makedirs(tmp, exist_ok=True)
    unknown, index = set(), []

    for compact in (False, True):
        dom = dump_dom(a.src, compact, tmp)
        pres = []
        if not compact:  # spec mocks only need one pass
            for m in re.finditer(r'<pre class="term spec[^"]*" data-spec="([^"]+)"[^>]*>(.*?)</pre>', dom, re.S):
                pres.append((m.group(1), "spec", m.start(), m.group(2)))
        for m in re.finditer(r'<div class="screen-demo" data-screen="([^"]+)">.*?<pre class="term"[^>]*>(.*?)</pre>', dom, re.S):
            pres.append(("screen." + m.group(1), "compact88" if compact else "wide168", m.start(), m.group(2)))
        for mid, variant, pos, inner in pres:
            data, unk = parse_pre(inner)
            unknown |= unk
            fid = mid if variant == "spec" else f"{mid}.{variant}"
            rec = {"id": fid, "variant": variant, "section": section_of(dom, pos), **data}
            with open(os.path.join(a.out, fid + ".json"), "w", encoding="utf-8") as f:
                json.dump(rec, f, ensure_ascii=False, indent=1)
            index.append({k: rec[k] for k in ("id", "variant", "cols", "rows")} | {"section": rec["section"]["num"]})

    # Every Breakpoint x State variant: out/variant.<screen>.<breakpoint>.<state>.json
    path = os.path.join(tmp, "variants.html")
    with open(a.src, encoding="utf-8") as f: s = f.read()
    with open(path, "w", encoding="utf-8") as f: f.write(s.replace("</body>", VARIANTS_JS, 1))
    dom = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--virtual-time-budget=60000",
                          "--dump-dom", "file://" + path], capture_output=True, text=True, check=True).stdout
    nvar = 0
    for m in re.finditer(r'<div class="__v" data-screen="([^"]+)" data-combo="([^"]+)"><pre class="term"[^>]*>(.*?)</pre>', dom, re.S):
        screen, combo = m.group(1), json.loads(html.unescape(m.group(2)))
        data, unk = parse_pre(m.group(3)); unknown |= unk
        fid = "variant." + screen + "." + ".".join(slug(v) for _, v in combo)
        sec = section_of(dom, dom.find(f'data-screen="{screen}"'))
        rec = {"id": fid, "variant": "state", "screen": screen, "combo": dict(combo), "section": sec, **data}
        with open(os.path.join(a.out, fid + ".json"), "w", encoding="utf-8") as f:
            json.dump(rec, f, ensure_ascii=False, indent=1)
        index.append({"id": fid, "variant": "state", "cols": rec["cols"], "rows": rec["rows"], "section": sec["num"], "combo": dict(combo)})
        nvar += 1
    print(f"{nvar} screen variants (breakpoint x state)")

    with open(os.path.join(a.out, "_index.json"), "w", encoding="utf-8") as f:
        json.dump({"mocks": index, "untokenized_classes": sorted(unknown)}, f, ensure_ascii=False, indent=1)
    print(f"{len(index)} mocks -> {a.out}")
    if unknown: print("classes with no token mapping:", sorted(unknown))


if __name__ == "__main__":
    sys.exit(main())
