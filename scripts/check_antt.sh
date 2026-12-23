#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
: "${ANTT_LIB_DIR:?Set ANTT_LIB_DIR to the upstream antt/lib directory}"
stdlib=$(cd -- "$ANTT_LIB_DIR" && pwd)
checker=${ANTT_BIN:-antt}

staging=$(mktemp -d "${TMPDIR:-/tmp}/arrow-rt-antt.XXXXXXXX")
trap 'rm -rf -- "$staging"' EXIT
mkdir -p -- "$staging/src/specs" "$staging/src/lemmas" "$staging/src/proofs"
ln -s -- "$stdlib" "$staging/std"
cat > "$staging/antt-project.json" <<'PROJECT'
{
  "name": "ArrowRt",
  "native-extensions": ["nat"],
  "mounts": { "std": "std" }
}
PROJECT

printf '%s\n' 'pub mod specs' 'pub mod lemmas' 'pub mod proofs' > "$staging/src/Lib.antt"
printf '%s\n' 'pub mod arrow_primitive' > "$staging/src/specs/Lib.antt"
printf '%s\n' 'pub mod simd_bounds' > "$staging/src/lemmas/Lib.antt"
printf '%s\n' 'pub mod end_to_end' > "$staging/src/proofs/Lib.antt"

for file in specs/arrow_primitive.antt lemmas/simd_bounds.antt proofs/end_to_end.antt; do
  input="$repo_root/$file"
  if ! IFS= read -r header < "$input" || [[ $header != '// SPDX-License-Identifier: Apache-2.0' ]]; then
    printf 'Missing Apache-2.0 SPDX header in %s\n' "$file" >&2
    exit 1
  fi
  sed '1s|^//|--|' "$input" > "$staging/src/$file"
done

"$checker" check --no-cache "$staging/src"
