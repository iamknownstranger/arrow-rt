#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
: "${RATTLE_ROOT:?Set RATTLE_ROOT to the pinned Rattle checkout}"
if [[ $(uname -s) != Linux || $(uname -m) != x86_64 ]]; then
  printf '%s\n' 'An x86-64 Linux userspace is required.' >&2
  exit 1
fi
"$repo_root/scripts/fetch_arrow_testing.sh"
cargo test --locked --manifest-path "$repo_root/rust-bridge/Cargo.toml"

"$repo_root/scripts/stage_native.sh"

(
  cd "$RATTLE_ROOT/rattle"
  options=(--define checked=off --spawn_strategy=local)
  if [[ -n ${BAZEL_DISK_CACHE_DIR:-} ]]; then
    options+=("--disk_cache=$BAZEL_DISK_CACHE_DIR")
  fi
  bazel build "${options[@]}" //arrow_rt:arrow_rt
)

verdict="$RATTLE_ROOT/rattle/bazel-bin/arrow_rt/arrow_rt.verdict"
if [[ ! -x $verdict ]]; then
  printf '%s\n' 'The verified executable was not produced.' >&2
  exit 1
fi
if [[ -s $verdict.axioms ]]; then
  cat "$verdict.axioms" >&2
  exit 1
fi

ARROW_RT_NATIVE="$verdict" cargo test --locked --features native-tests \
  --manifest-path "$repo_root/rust-bridge/Cargo.toml" --test float64 native::
