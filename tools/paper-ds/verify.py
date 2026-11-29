#!/usr/bin/env python3
"""Pixel-check compose.py output against the grid reference PNGs.

For each mock: compose it, split it into parts, rebuild the screen in a page
the way a Paper agent would (write part-00, then insert-children each later
part into its parent found by layer-name path), screenshot at 2x in headless
Chrome Canary, crop, and diff against the reference.

Modes:
  jbm    (default) font JetBrains Mono, letter-spacing +0.00015em, reference = ../paper-ds-png-grid/<id>.png
  menlo  the Paper markup as shipped (Menlo, letter-spacing -0.0019em); reference = render_grid.py
         page with Menlo in place of JetBrains Mono (rendered here, same per-cell grid)
Kit masters are checked too (reference = render_grid.py page of the synthetic kit mock).

Usage: python3 verify.py [ids...] [--mode jbm|menlo] [--jobs 6] [--no-kit]
Writes compose-out/verify-<mode>.json and prints a summary.
"""
import argparse, concurrent.futures as cf, json, os, shutil, subprocess, tempfile
from PIL import Image, ImageChops
import compose, render_grid

HERE = compose.HERE
REF = os.path.join(HERE, "..", "paper-ds-png-grid")
BGPAGE = (0x16, 0x18, 0x1b)


def page(parts, font):
    ff = "".join(f"@font-face{{font-family:JBM;src:url('file://{render_grid.FONTS}/JetBrainsMono-{n}.ttf');font-weight:{w};font-style:{s}}}"
                 for n, w, s in [("Regular", 400, "normal"), ("Bold", 700, "normal"), ("Italic", 400, "italic"), ("BoldItalic", 700, "italic")])
    root = ";".join(f"{k}:{v}" for k, v in render_grid.TOKENS.items()) + f";--font-term:{font}"
    js = """const P=%s;const R=document.getElementById('r');
function find(path){let n=R;for(const seg of path){n=[...n.children].find(c=>c.getAttribute('layer-name')===seg);if(!n)throw new Error('no node '+path.join(' / '));}return n;}
for(const p of P){if(p.mode==='write')R.insertAdjacentHTML('beforeend',p.html);else find(p.parent).insertAdjacentHTML('beforeend',p.html);}""" % json.dumps(
        [{"mode": m, "parent": par, "html": h} for m, par, h, _ in parts])
    return (f"<!doctype html><meta charset=utf-8><style>{ff}:root{{{root}}}body{{margin:0;padding:20px;background:#16181b}}"
            f"#r{{display:flex}}</style><div id=r></div><script>{js}</script>")


def shoot(html_text, w, h, tag, tmp):
    hp = os.path.join(tmp, tag + ".html"); raw = os.path.join(tmp, tag + ".png")
    open(hp, "w", encoding="utf-8").write(html_text)
    prof = tempfile.mkdtemp(dir=tmp)
    subprocess.run([render_grid.CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files",
                    f"--user-data-dir={prof}", "--force-device-scale-factor=2", f"--window-size={w},{h}",
                    "--virtual-time-budget=3000", f"--screenshot={raw}", "file://" + hp], capture_output=True, timeout=120)
    shutil.rmtree(prof, ignore_errors=True)
    im = Image.open(raw).convert("RGB")
    bb = ImageChops.difference(im, Image.new("RGB", im.size, BGPAGE)).getbbox()
    return im.crop(bb)


def diff(a, b):
    if a.size != b.size:
        return {"size_mismatch": [a.size, b.size], "pass": False}
    d = ImageChops.difference(a, b)
    px = list(d.get_flattened_data()) if hasattr(d, 'get_flattened_data') else list(d.getdata())
    n = sum(1 for p in px if max(p))
    big = sum(1 for p in px if max(p) > 64)
    mx = max(max(p) for p in px)
    # pass = identical, or only light antialiasing noise: no pixel off by more than 64/255, under 0.1% touched
    return {"max": mx, "pct": round(100 * n / len(px), 4), "px_over_64": big,
            "pass": mx == 0 or (big == 0 and n / len(px) < 0.001)}


def check(rec, mode, tmp, outdir, max_bytes):
    if mode == "jbm":
        comp, font = compose.Composer("var(--font-term)", compose.JBM_LS), "JBM, monospace"
    else:
        comp, font = compose.Composer("var(--font-term)", compose.MENLO_LS), "Menlo, monospace"
    term, comps, problems = comp.compose(rec)
    parts = compose.split_parts(term, max_bytes)
    tag = rec["id"].replace("/", "_").replace(" ", "_").replace("·", "")
    w, h = rec["cols"] * compose.CELL + 80, rec["rows"] * compose.LINE + 80
    got = shoot(page(parts, font), w, h, tag + "." + mode, tmp)
    ref_png = os.path.join(REF, rec["id"] + ".png")
    if mode == "jbm" and os.path.exists(ref_png):
        ref = Image.open(ref_png).convert("RGB")
    else:
        ref_html = render_grid.page(rec)
        if mode == "menlo":
            ref_html = ref_html.replace("JBM,monospace", "Menlo,monospace")
        ref = shoot(ref_html, w, h, tag + ".ref." + mode, tmp)
    res = diff(got, ref)
    if not res["pass"]:
        got.save(os.path.join(outdir, tag + ".got.png")); ref.save(os.path.join(outdir, tag + ".ref.png"))
        if "max" in res:
            ImageChops.difference(got, ref).point(lambda v: 255 if v else 0).save(os.path.join(outdir, tag + ".diff.png"))
    res.update(id=rec["id"], parts=len(parts), max_part_bytes=max(len(p[2].encode()) for p in parts))
    return res


def check_kit_assembly(tmp):
    """Rebuild compose-out/_kit from its parts in Chrome; the DOM must equal compose-out/kit.html."""
    d = os.path.join(HERE, "compose-out", "_kit")
    man = json.load(open(os.path.join(d, "manifest.json"), encoding="utf-8"))
    parts = [(p["mode"], p["parent_path"], open(os.path.join(d, p["file"]), encoding="utf-8").read(), None) for p in man["parts"]]
    whole = open(os.path.join(HERE, "compose-out", "kit.html"), encoding="utf-8").read()
    pg = page(parts, "JBM, monospace").replace("</script>", "const W=document.createElement('div');W.innerHTML=%s;"
            "document.title=(W.innerHTML===R.innerHTML)?'SAME':'DIFF';</script>" % json.dumps(whole))
    hp = os.path.join(tmp, "kit-assembly.html"); open(hp, "w", encoding="utf-8").write(pg)
    prof = tempfile.mkdtemp(dir=tmp)
    out = subprocess.run([render_grid.CHROME, "--headless=new", "--disable-gpu", f"--user-data-dir={prof}", "--allow-file-access-from-files",
                          "--virtual-time-budget=2000", "--dump-dom", "file://" + hp], capture_output=True, text=True, timeout=120).stdout
    shutil.rmtree(prof, ignore_errors=True)
    same = "<title>SAME</title>" in out
    return {"id": "_kit (parts rebuild == kit.html)", "pass": same, "max": 0 if same else None, "parts": len(parts)}


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("ids", nargs="*")
    ap.add_argument("--mode", default="jbm", choices=["jbm", "menlo"])
    ap.add_argument("--jobs", type=int, default=6); ap.add_argument("--no-kit", action="store_true")
    ap.add_argument("--max-bytes", type=int, default=19456)
    a = ap.parse_args()
    recs = compose.all_recs()
    todo = [recs[i] for i in (a.ids or recs)]
    if not a.no_kit:
        st = compose.Composer()
        for r in recs.values(): st.compose(r)
        todo += compose.kit_recs(st.stats, recs)
    outdir = os.path.join(HERE, "compose-out", "_verify", a.mode); os.makedirs(outdir, exist_ok=True)
    for f in os.listdir(outdir):  # drop images from an earlier run
        if f.endswith(".png"): os.remove(os.path.join(outdir, f))
    tmp = os.path.join(HERE, ".tmp", "verify"); os.makedirs(tmp, exist_ok=True)
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        results = list(ex.map(lambda r: check(r, a.mode, tmp, outdir, a.max_bytes), todo))
    if not a.no_kit:
        results.append(check_kit_assembly(tmp))
    results.sort(key=lambda r: (r["pass"], r["id"]))
    ok = sum(r["pass"] for r in results)
    for r in results:
        if not r["pass"] or r.get("max"):
            print(json.dumps(r, ensure_ascii=False))
    ident = sum(1 for r in results if r.get("max") == 0)
    print(f"{a.mode}: {ok}/{len(results)} pass, {ident} pixel-identical")
    json.dump(results, open(os.path.join(HERE, "compose-out", f"verify-{a.mode}.json"), "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
