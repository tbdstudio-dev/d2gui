"""Run from the repo root after dependency changes. Use --check to detect stale notices."""
import argparse
import json
from pathlib import Path
import re
import subprocess

LICENSES = Path("src/windows/about/licenses")
OUTPUT = Path("THIRD_PARTY_LICENSES.txt")
TARGET = "wasm32-unknown-unknown"


def read(path):
    return "\n".join(line.rstrip() for line in path.read_text(encoding="utf8").splitlines()).strip()


def rust_notices():
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET
    ]))
    packages = sorted(metadata["packages"], key=lambda p: (p["name"], p["version"]))
    # Some crates omit their workspace's license file from the published archive.
    fallback = {
        "Apache-2.0": "bevy/LICENSE-APACHE",
        "MIT-0": "encase/LICENSE",
    }
    dirs = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    texts = {}
    yield f"Cargo dependency inventory ({TARGET}, including build tools)\n"
    for package in packages:
        if package["id"] == metadata["resolve"]["root"]:
            continue
        name = package["name"]
        label = f"{name}-{package['version']}"
        root = Path(package["manifest_path"]).parent
        files = sorted(f for f in root.rglob("*") if
                       re.match(r"^(LICENSE|COPYING|NOTICE|COPYRIGHT|UNLICENSE)", f.name)
                       and f.is_file())
        expression = package["license"]
        if not files:
            if expression == "MIT":
                files = [LICENSES / f"{label}-MIT.txt"]
            else:
                choice = "Apache-2.0" if expression in (
                    "MIT OR Apache-2.0", "Apache-2.0 OR MIT"
                ) else expression
                crate, filename = fallback[choice].split("/")
                files = [dirs[crate] / filename]
        refs = []
        notices = [read(file) for file in files]
        if name == "bevy_mikktspace":
            # The Zlib notice is in the source header, not either LICENSE file.
            header = read(root / "src/math.rs").split("\n\n", 1)[0]
            notices.append("\n".join(re.findall(r"^//! > ?(.*)$", header, re.M)))
        for text in notices:
            if not text:
                raise ValueError(f"Empty license for {label}")
            refs.append(str(texts.setdefault(text, len(texts) + 1)))
        yield f"{label} | {expression} | notices {', '.join(refs)}"
    for text, number in texts.items():
        yield f"\n--- Rust notice {number} ---\n{text}\n"


def generate():
    about = read(Path("src/windows/about.rs"))
    version = re.search(r'VERSION="([^"]+)"', read(Path("download-d2.sh")))[1]
    commit = re.search(r"https://github.com/d2lang/d2/tree/[0-9a-f]{40}", about)[0]
    if f"D2.js {version} " not in about or not commit.split("/")[-1].startswith(version.split(".g")[-1]):
        raise ValueError("D2 package version and About source URL disagree")
    yield "Third-party licenses and notices"
    yield f"D2.js {version} source code (MPL-2.0): {commit}"
    yield "Go runtime wrapper (wasm_exec.js): Copyright 2018 The Go Authors. All rights reserved."
    entries = re.findall(r'"([^"\n]+  ·  [^"\n]+)",\s*include_str!\("([^"]+)"\)', about)
    if not entries or len(entries) != about.count('include_str!("about/licenses/') + 1:
        raise ValueError("Check About notice format before generating licenses")
    for title, path in entries:
        yield f"\n--- {title} ---\n{read(Path('src/windows') / path)}\n"
    yield read(LICENSES / "D2-THIRD-PARTY.txt") + "\n"
    yield from rust_notices()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    output = "\n".join(generate()).rstrip() + "\n"
    if parser.parse_args().check:
        if not OUTPUT.exists() or OUTPUT.read_text(encoding="utf8") != output:
            raise SystemExit("Run python3 scripts/licenses.py to refresh notices")
    else:
        OUTPUT.write_text(output, encoding="utf8")
