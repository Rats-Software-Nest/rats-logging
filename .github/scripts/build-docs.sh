#!/usr/bin/env bash
set -euo pipefail

target="${1:-docs/_build/html}"
cargo_target="$(cargo metadata --format-version=1 --no-deps --locked | python -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
RUSTDOCFLAGS="${RUSTDOCFLAGS:-} -D warnings" cargo doc --workspace --all-features --no-deps --locked --jobs "${CARGO_BUILD_JOBS:-5}"
python -m sphinx -W --keep-going -b html docs "$target"
mkdir -p "$target/rustdoc"
cp -a "$cargo_target/doc/." "$target/rustdoc/"
test -f "$target/rustdoc/rats_logging/index.html"
