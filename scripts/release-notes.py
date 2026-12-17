"""Validate the workspace release tag and print its changelog section."""

import re
import sys
import tomllib
from pathlib import Path

tag = sys.argv[1]
manifest = tomllib.loads(Path("Cargo.toml").read_text())
version = manifest["workspace"]["package"]["version"]
if tag != f"v{version}" or not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
    sys.exit(f"Tag {tag} does not match workspace version {version}")

changelog = Path("CHANGELOG.md").read_text()
sections = re.split(r"^## ", changelog, flags=re.MULTILINE)
for section in sections:
    if section.startswith(f"[{tag}] - "):
        notes = section.partition("\n")[2].strip()
        if notes:
            print(notes)
            break
else:
    sys.exit(f"Missing release notes for {tag}")
