"""Collects third-party licenses shipped in Nuitori into THIRD_PARTY_LICENSES.txt.

Rust: every crate in the Windows build graph (cargo metadata, no dev-dependencies), with the
LICENSE*/COPYING*/NOTICE* files from its source folder. Frontend: npm packages that end up in
the bundle (runtime dependencies + Svelte runtime). Run from the repo root:

    python scripts/licenses.py
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "THIRD_PARTY_LICENSES.txt"
TARGET = "x86_64-pc-windows-msvc"
NPM = ["svelte", "@tauri-apps/api", "@fontsource-variable/space-grotesk"]
PREFIXES = ("license", "licence", "copying", "notice", "copyright", "unlicense")


def license_files(folder: pathlib.Path):
    return sorted(p for p in folder.iterdir() if p.is_file() and p.name.lower().startswith(PREFIXES))


def rust_packages():
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET],
        cwd=ROOT / "src-tauri"))
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    own = set(meta["workspace_members"])
    # Only normal + build dependencies of our crates (no dev-dependencies).
    seen, stack = set(), list(own)
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    return sorted((pkgs[i] for i in seen - own), key=lambda p: (p["name"], p["version"]))


def main():
    parts, missing = [], []
    for p in rust_packages():
        folder = pathlib.Path(p["manifest_path"]).parent
        files = license_files(folder)
        head = f"{p['name']} {p['version']} — {p.get('license') or p.get('license_file') or '?'}"
        if p.get("repository"):
            head += f"\n{p['repository']}"
        if not files:
            missing.append(p["name"])
        parts.append((head, [f.read_text(encoding="utf-8", errors="replace") for f in files]))
    for name in NPM:
        folder = ROOT / "node_modules" / name
        pj = json.loads((folder / "package.json").read_text(encoding="utf-8"))
        files = license_files(folder)
        if not files:
            missing.append(name)
        parts.append((f"{name} {pj['version']} — {pj.get('license', '?')} (npm)",
                      [f.read_text(encoding="utf-8", errors="replace") for f in files]))

    sep = "=" * 78
    text = ["Nuitori uses the following third-party software.", ""]
    for head, bodies in parts:
        text += [sep, head, sep, ""]
        text += [b.strip() + "\n" for b in bodies] or ["(no license file in the package; see the SPDX id above)\n"]
    OUT.write_text("\n".join(text), encoding="utf-8")
    print(f"{len(parts)} packages -> {OUT}")
    if missing:
        print(f"no license file ({len(missing)}): {', '.join(sorted(set(missing)))}")


if __name__ == "__main__":
    main()
