"""Builds a signed installer and publishes it as a GitHub release the in-app updater sees.

    python scripts/release.py "What changed (release notes)"

Needs: the updater key in ~/.tauri/nuitori.key (never commit it; losing it means
installed copies can no longer update), `gh` logged in. Version = tauri.conf.json "version";
bump it (and package.json / Cargo.toml) first.
"""
import datetime
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPO = "Snorklefudge/nuitori"
KEY = pathlib.Path.home() / ".tauri" / "nuitori.key"


def main():
    notes = sys.argv[1] if len(sys.argv) > 1 else ""
    ver = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
    tag = f"v{ver}"
    env = dict(os.environ, TAURI_SIGNING_PRIVATE_KEY=KEY.read_text().strip(), TAURI_SIGNING_PRIVATE_KEY_PASSWORD="")
    subprocess.run("npx tauri build", shell=True, check=True, cwd=ROOT, env=env)

    nsis = ROOT / "src-tauri" / "target" / "release" / "bundle" / "nsis"
    exe = nsis / f"Nuitori_{ver}_x64-setup.exe"
    sig = exe.with_name(exe.name + ".sig")
    latest = nsis / "latest.json"
    latest.write_text(json.dumps({
        "version": ver,
        "notes": notes,
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {"windows-x86_64": {
            "signature": sig.read_text().strip(),
            "url": f"https://github.com/{REPO}/releases/download/{tag}/{exe.name}",
        }},
    }, indent=2), encoding="utf-8")

    subprocess.run(["gh", "release", "create", tag, str(exe), str(sig), str(latest),
                    "--repo", REPO, "--title", f"Nuitori {ver}", "--notes", notes or f"Nuitori {ver}"],
                   check=True, cwd=ROOT)
    print(f"released {tag}")


if __name__ == "__main__":
    main()
