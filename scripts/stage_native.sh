#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
: "${RATTLE_ROOT:?Set RATTLE_ROOT to the pinned Rattle checkout}"
destination="$RATTLE_ROOT/rattle/arrow_rt"
mkdir -p "$destination"
cp "$repo_root/BUILD.bazel" "$destination/BUILD.bazel"

cd "$repo_root"
while IFS= read -r -d '' source; do
  target="$destination/${source%.rattle}.rt"
  if [[ $source == *.rt ]]; then
    target="$destination/$source"
  fi
  mkdir -p "$(dirname "$target")"
  cp "$source" "$target"
done < <(find src -type f \( -name '*.rattle' -o -name '*.rt' \) -print0)

while IFS= read -r -d '' source; do
  mkdir -p "$destination/$(dirname "$source")"
  sed -e '1s|^// SPDX|-- SPDX|' \
      -e 's/ArrowRt\.lemmas\./Rattle.arrow_rt.specs.Lemmas./g' \
      -e 's/ArrowRt\.specs\./Rattle.arrow_rt.specs./g' \
      "$source" > "$destination/$source"
done < <(find specs lemmas proofs -type f -name '*.antt' -print0)
