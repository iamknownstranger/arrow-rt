#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
fixture_root=${ARROW_TESTING_DIR:-"$repo_root/.arrow-testing"}
revision=5a26d35785ff8761e56d79eebff971f6f737e18c
relative_path=data/arrow-ipc-stream/integration/cpp-21.0.0
destination="$fixture_root/$relative_path"
source_url="https://raw.githubusercontent.com/apache/arrow-testing/$revision/$relative_path"

mkdir -p -- "$destination"
staging=$(mktemp -d "$destination/.fetch.XXXXXXXX")
trap 'rm -rf -- "$staging"' EXIT

for fixture in generated_primitive.stream generated_primitive.json.gz; do
  curl --fail --silent --show-error --location --retry 3 \
    --output "$staging/$fixture" "$source_url/$fixture"
  test -s "$staging/$fixture"
done
gzip -t "$staging/generated_primitive.json.gz"

for fixture in generated_primitive.stream generated_primitive.json.gz; do
  mv -f -- "$staging/$fixture" "$destination/$fixture"
done

printf '%s\n' "$fixture_root"
