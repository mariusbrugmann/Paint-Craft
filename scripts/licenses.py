#!/usr/bin/env python3
"""Writes THIRD-PARTY.txt: every library that is compiled into Paint-Craft, with its license.

Run it from the repository after a change to Cargo.lock, once `cargo fetch` has them all."""
import glob, json, os, re, subprocess

found = {}
for target in ("x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu"):
    m = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]))
    packages = {p["id"]: p for p in m["packages"]}
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo, seen = [m["resolve"]["root"]], set()
    while todo:
        k = todo.pop()
        if k in seen:
            continue
        seen.add(k)
        # What only builds the program isn't in it.
        todo += [d["pkg"] for d in nodes[k]["deps"] if any(x["kind"] is None for x in d["dep_kinds"])]
        if k != m["resolve"]["root"] and not any("proc-macro" in t["kind"] for t in packages[k]["targets"]):
            found[k] = packages[k]

out = ["Libraries in Paint-Craft", "", "Paint-Craft is compiled with the libraries below. Where a library has a choice of licenses, it's used under",
       "the first of these that it offers: MIT, BSD, Zlib, Apache-2.0, or else the one named. The full texts follow the list.",
       "The source of each is at https://crates.io/crates/NAME/VERSION.", ""]
texts = {}
for p in sorted(found.values(), key=lambda p: p["name"].lower()):
    out.append("%s %s  (%s)" % (p["name"], p["version"], p["license"] or "see its license"))
    folder = os.path.dirname(p["manifest_path"])
    files = [f for f in glob.glob(folder + "/*") + glob.glob(folder + "/LICENSES/*") if os.path.isfile(f) and re.match(r"(?i)(licen[cs]e|copying|copyright|notice|patents)", os.path.basename(f))]
    simple = [f for f in files if re.search(r"(?i)mit|bsd|zlib", os.path.basename(f))]
    for f in simple if simple and "MIT" in (p["license"] or "") else files:
        t = "\n".join(l.rstrip() for l in open(f, encoding="utf-8", errors="replace").read().strip().splitlines())
        texts.setdefault(t, []).append(p["name"])
    if not files:
        print("no license file:", p["name"], p["license"], "/".join(p["authors"]))
        texts.setdefault("(%s, by %s: its package holds no copy of the license.)" % (p["license"], ", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"]) or p["name"] + "'s authors"), []).append(p["name"])
for t, names in sorted(texts.items(), key=lambda x: x[1]):
    out += ["", "=" * 100, ", ".join(sorted(set(names))), "=" * 100, "", t]
open("THIRD-PARTY.txt", "w", encoding="utf-8").write("\n".join(out) + "\n")
print(len(found), "libraries,", len(texts), "texts")
