"""Refresh the embedded Windows dependency notices after a Cargo.lock change."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"


def cargo(cmd, *args):
    return subprocess.check_output(
        ["cargo", cmd, "--offline", "--locked", *args], cwd=ROOT
    ).decode("utf-8")


used = set(cargo("tree", "--target", TARGET, "--prefix", "none", "--format", "{p}",
                 "--edges", "normal,build", "--no-dedupe").splitlines())
packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
texts = []
entries = []
for pkg in packages["packages"]:
    name = pkg["name"] + " v" + pkg["version"]
    if not pkg["source"] or name not in used:
        continue
    root = Path(pkg["manifest_path"]).parent
    ids = []
    for f in sorted(root.iterdir()):
        if not f.is_file() or not f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")):
            continue
        text = f.read_text(encoding="utf-8").strip()
        if text not in texts:
            texts.append(text)
        ids.append(texts.index(text))
    repo = (pkg["repository"] or "").split("/tree/")[0]
    if not repo.startswith("https://"):
        repo = "https://crates.io/crates/" + pkg["name"] + "/" + pkg["version"]
    entries.append([name, pkg["license"], repo, ids])

output = ROOT / "assets" / "dependencies.json"
output.write_text(json.dumps([entries, texts], ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(f"{len(entries)} packages, {len(texts)} unique notices")
