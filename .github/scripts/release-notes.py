"""Print the changelog section for the verified package version."""

from pathlib import Path
import re
import sys

version = re.escape(sys.argv[1])
changelog = Path("CHANGELOG.md").read_text(encoding="utf-8")
section = re.search(rf"^## \[?{version}\]?(?:[ \t]+[^\n]*)?$\n(.*?)(?=^## |\Z)", changelog, re.M | re.S)
if section is None or not section[1].strip():
    sys.exit("The package version needs a non-empty changelog section.")
print(section[1].strip())
