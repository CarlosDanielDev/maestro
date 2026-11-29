#!/usr/bin/env python3
"""Print the Paper work list (markdown) from out/_index.json + compose-out/*/manifest.json.

One line per artboard: name, mocks, parts, nodes, then the mock ids in placement order.
Base artboards exist in Paper today; variant artboards are new (one per screen x breakpoint).
Offline only. Usage: python3 worklist.py  (prints to stdout)
"""
import json
from collections import OrderedDict
from pathlib import Path

ROOT = Path(__file__).resolve().parent

# Artboard names in Paper (get_basic_info, 2026-11-27). Section -> artboard.
ARTBOARDS = OrderedDict([
    ("04", "04 Components"),
    ("03", "03 Modifiers, borders & layout"),
    ("02", "02 Home: Mission Control"),
    ("02.1", "02.1 Dashboard: operations cockpit"),
    ("02.2", "02.2 Create issue (wizard)"),
    ("02.3", "02.3 Create milestone (wizard)"),
    ("02.4", "02.4 Project stats"),
    ("02.5", "02.5 PRD"),
    ("02.6", "02.6 Roadmap"),
    ("02.7", "02.7 Milestone review"),
    ("02.8", "02.8 Issues browser: choosing work for agents"),
    ("02.9", "02.9 Milestones: work a milestone"),
    ("02.10", "02.10 Run a prompt (composer)"),
    ("02.11", "02.11 Adapt project"),
    ("02.12", "02.12 Review PRs"),
    ("02.13", "02.13 Status: session views"),
    ("02.14", "02.14 Usage: cost, tokens and TurboQuant"),
    ("02.15", "02.15 Settings"),
    ("02.16", "02.16 Teams: entry, Compose, Manage"),
    ("02.17", "02.17 Teams: Launch"),
    ("02.18", "02.18 Fleet board"),
    ("02.19", "02.19 Adopt session"),
    ("02.20", "02.20 Agent graph"),
    ("02.21", "02.21 Interaction: chat with an agent"),
    ("02.22", "02.22 Run loop: queue execution, continuous pause, hollow retry"),
    ("02.23", "02.23 Diagnostics: gate output, CI error review, call log"),
    ("02.24", "02.24 Guards, release notes and small modals"),
])
BP_ORDER = ["Wide 168", "Regular 120", "Compact 88"]


def manifest(mid):
    p = ROOT / "compose-out" / mid / "manifest.json"
    if not p.exists():
        return None
    return json.loads(p.read_text())


def totals(ids):
    parts = nodes = 0
    missing = []
    for mid in ids:
        m = manifest(mid)
        if m is None:
            missing.append(mid)
            continue
        parts += len(m["parts"])
        nodes += m["nodes"]["total"]
    return parts, nodes, missing


def line(name, ids, note=""):
    parts, nodes, missing = totals(ids)
    extra = f" — no compose output: {', '.join(missing)}" if missing else ""
    return (f"- **{name}** — {len(ids)} mocks, {parts} parts, {nodes} nodes{extra}{note}\n"
            f"  - {', '.join('`'+i+'`' for i in ids)}")


def main():
    mocks = json.loads((ROOT / "out" / "_index.json").read_text())["mocks"]
    by_sec = {}
    for m in mocks:
        by_sec.setdefault(m["section"], []).append(m)

    out = ["### Base artboards (exist in Paper)", ""]
    grand = [0, 0, 0]
    for sec, name in ARTBOARDS.items():
        ms = by_sec.get(sec, [])
        if sec == "04":
            # Node map: 16 spec mocks + panels (shared with 03) + chips (StatusChip table, no grid mock).
            ids = [m["id"] for m in ms if m["variant"] == "spec"] + ["panels", "chips"]
            note = " (`panels` also on 03; `chips` is the StatusChip table PNG, no grid mock and no compose output; it keeps its v4 image per CONTINUE)"
        elif sec == "03":
            ids = [m["id"] for m in ms if m["variant"] == "spec"]
            note = ""
        else:
            screens = [m["id"] for m in ms if m["variant"] in ("wide168", "compact88")]
            screens.sort(key=lambda i: 0 if i.endswith("wide168") else 1)
            ids = screens + [m["id"] for m in ms if m["variant"] == "spec"]
            note = ""
        out.append(line(name, ids, note))
        p, n, _ = totals(ids)
        grand[0] += len(ids); grand[1] += p; grand[2] += n

    out += ["", "### Variant artboards (NEW — create below the existing rows)", "",
            "One per screen × breakpoint. States in one row, left → right in this order, "
            "each Terminal labelled with its state.", ""]
    vgrand = [0, 0, 0]
    for sec, name in ARTBOARDS.items():
        vs = [m for m in by_sec.get(sec, []) if m["variant"] == "state"]
        if not vs:
            continue
        screen = vs[0]["id"].split(".")[1]
        for bp in BP_ORDER:
            row = [m for m in vs if m["combo"].get("Breakpoint") == bp]
            if not row:
                continue
            ids = [m["id"] for m in row]
            states = [next(v for k, v in m["combo"].items() if k != "Breakpoint") for m in row]
            art = f"{sec} {screen} · {bp} variants"
            out.append(line(art, ids) + f"\n  - states: {' → '.join(states)}")
            p, n, _ = totals(ids)
            vgrand[0] += len(ids); vgrand[1] += p; vgrand[2] += n

    out += ["", f"Totals: base {grand[0]} mocks / {grand[1]} parts / {grand[2]} nodes; "
            f"variants {vgrand[0]} mocks / {vgrand[1]} parts / {vgrand[2]} nodes."]
    print("\n".join(out))


if __name__ == "__main__":
    main()
