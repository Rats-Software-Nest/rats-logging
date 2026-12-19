#!/usr/bin/env bash
set -euo pipefail

output="$(realpath -m "$1")"
mkdir -p "$output/develop"
bash .github/scripts/build-docs.sh "$output/develop"

worktrees="$(mktemp -d)"
trap 'rm -rf -- "$worktrees"' EXIT
while IFS= read -r release; do
    if [[ ! "$release" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        continue
    fi
    commit="$(git rev-parse "refs/tags/$release^{commit}")"
    git merge-base --is-ancestor "$commit" origin/main
    checkout="$worktrees/$release"
    git worktree add --detach "$checkout" "$commit"
    (
        cd "$checkout"
        bash .github/scripts/build-docs.sh "$output/$release"
    )
    git worktree remove "$checkout"
done <<< "${RATS_LOGGING_RELEASE_TAGS:-}"

python - "$output" <<'PY'
from pathlib import Path
import re
import sys

out = Path(sys.argv[1])
versions = [p.name for p in out.iterdir() if re.fullmatch(r"v\d+\.\d+\.\d+", p.name)]
versions.sort(key=lambda v: tuple(map(int, v[1:].split("."))), reverse=True)
items = ['<li><a href="develop/">Desenvolvimento</a></li>']
items.extend(f'<li><a href="{tag}/">{tag}</a></li>' for tag in versions)
(out / "index.html").write_text(
    '<!doctype html><html lang="pt-BR"><meta charset="utf-8">'
    '<title>rats-logging</title><h1>rats-logging</h1><ul>'
    + "".join(items) + '</ul></html>\n', encoding="utf-8",
)
PY
