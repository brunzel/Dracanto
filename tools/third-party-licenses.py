#!/usr/bin/env python3
"""Write the licenses of all Rust crates that end up in the game.

    python3 tools/third-party-licenses.py TARGET OUTPUT

TARGET is a Rust target triple, for example aarch64-apple-darwin. Only crates
that are linked for it are listed, without build and test dependencies. Every
package ships this file. Needs cargo and the crates of Cargo.lock.
"""
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
NAMES = ("license", "licence", "copying", "notice", "copyright", "unlicense")
# These crates were published without the text of their only license. It comes
# from their source repositories; for block and dispatch, which have none there
# either, from the later crate of the same author. demucs-core names MIT in its
# manifest and README only, so its file is the usual text of that license.
TEXTS = ROOT / "packaging" / "licenses" / "crates"
SUPPLIED = {
    "block": "objc2",
    "block2": "objc2",
    "demucs-core": "demucs-core",
    "dispatch": "objc2",
    "harfrust": "harfrust",
    "malloc_buf": "malloc_buf",
    "objc-sys": "objc2",
    "objc2": "objc2",
    "objc_exception": "malloc_buf",
    "v4l2-sys-mit": "v4l",
}
# Their licenses ask for the text in every copy, and nothing else can be chosen.
NEED_TEXT = {"MIT", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause"}


def supplied_text(crate):
    name = crate["name"]
    file = SUPPLIED.get("objc2" if name.startswith("objc2-") else name)
    return [(TEXTS / f"{file}.txt").read_text(encoding="utf-8").strip()] if file else []


def license_texts(crate):
    folder = Path(crate["manifest_path"]).parent
    named = crate.get("license_file")
    files = [folder / named] if named else []
    files += sorted(f for f in folder.iterdir() if f.name.lower().startswith(NAMES))
    texts = []
    for file in files:
        if file.is_file() and file.suffix not in (".rs", ".toml", ".html"):
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            if text and text not in texts:
                texts.append(text)
    return texts


def linked_crates(target):
    command = ["cargo", "metadata", "--locked", "--format-version", "1"]
    command += ["--filter-platform", target]
    data = json.loads(subprocess.check_output(command, cwd=ROOT))
    crates = {crate["id"]: crate for crate in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    todo = [i for i, crate in crates.items() if crate["name"] == "rsing-bin"]
    seen = set(todo)
    while todo:
        for dependency in nodes[todo.pop()]["deps"]:
            linked = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if linked and dependency["pkg"] not in seen:
                seen.add(dependency["pkg"])
                todo.append(dependency["pkg"])
    # Crates without a source are part of this workspace.
    found = (crates[i] for i in seen)
    return sorted((c for c in found if c["source"]), key=lambda c: (c["name"], c["version"]))


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    target, output = sys.argv[1], Path(sys.argv[2])
    crates = linked_crates(target)
    out = [
        "Dracanto contains the following Rust crates. Thank you to their authors.",
        "Where a crate offers several licenses, each of them may be chosen.",
        "",
    ]
    by_text = {}
    for crate in crates:
        name = f"{crate['name']} {crate['version']}"
        source = crate.get("repository") or f"https://crates.io/crates/{crate['name']}"
        out.append(f"{name}  ({crate.get('license') or 'see its text below'})  {source}")
        texts = license_texts(crate) or supplied_text(crate)
        if not texts:
            if crate.get("license") in NEED_TEXT:
                sys.exit(f"{name} came without the text of its license; add it to {TEXTS}")
            by_text.setdefault(None, []).append(name)
        for text in texts:
            by_text.setdefault(text, []).append(name)
    missing = by_text.pop(None, [])
    if missing:
        out += ["", "Published without a separate license text, under the license named above:"]
        out += [f"  {name}" for name in missing]
    for text, names in by_text.items():
        out += ["", "=" * 78, ", ".join(names), "-" * 78, text]
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{len(crates)} crates, {len(by_text)} license texts, {len(missing)} without: {output}")


if __name__ == "__main__":
    main()
