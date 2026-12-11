#!/bin/sh
#
#  build-swift-cli.sh
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-11.
#

set -eu

repo_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
swiftc_path=$(xcrun --find swiftc)
swift_host_dir=$(dirname -- "$(dirname -- "$swiftc_path")")/lib/swift/host
target_triple=$(rustc -vV | sed -n 's/^host: //p')
output_dir="$repo_dir/app/src-tauri/binaries"
mkdir -p "$output_dir"
cd "$repo_dir"

swiftc \
  -module-cache-path DerivedData/swift-cli-module-cache \
  -I "$swift_host_dir" -L "$swift_host_dir" \
  -Xlinker -rpath -Xlinker "$swift_host_dir" \
  swift-cli/Sources/main.swift \
  -o "app/src-tauri/binaries/swift-graph-cli-$target_triple"
