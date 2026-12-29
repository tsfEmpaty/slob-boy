"""Build notes and checksums from the tag's tree and the final installers."""
import hashlib
import re
import sys
from pathlib import Path

tag, folder = sys.argv[1:]
if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
    raise SystemExit("Expected a tag like v1.2.1")

root = Path(__file__).resolve().parents[2]
directory = Path(folder)
custom = root / ".github" / "releases" / f"{tag}.md"
if custom.is_file():
    notes = custom.read_text(encoding="utf-8").strip()
else:
    history = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    sections = re.split(r"^## \[([^\]]+)\].*$", history, flags=re.MULTILINE)
    versions = dict(zip(sections[1::2], sections[2::2]))
    notes = versions.get(tag[1:], "").strip()
if not notes:
    raise SystemExit(f"Write changelog entries for {tag} before releasing")

platforms = ["Linux-amd64.deb", "Linux-x86_64.AppImage", "macOS-AppleSilicon.dmg",
             "macOS-Intel.dmg", "Windows-Setup.exe"]
names = [f"SlobBoy-{tag}-{suffix}" for suffix in platforms]
if {p.name for p in directory.iterdir()} - {"SHA256SUMS"} != set(names):
    raise SystemExit(f"Expected exactly five installers for {tag}")

lines = []
for name in names:
    file = directory / name
    if not file.is_file() or not file.stat().st_size:
        raise SystemExit(f"Empty or missing installer: {name}")
    digest = hashlib.sha256(file.read_bytes()).hexdigest()
    lines.append(f"{digest}  {name}\n")
(directory / "SHA256SUMS").write_bytes("".join(lines).encode("ascii"))
Path("release-notes.md").write_text(notes + "\n", encoding="utf-8")
