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

build_cli() {
  swift build --package-path swift-cli --scratch-path DerivedData/swift-cli-build \
    -Xswiftc -I -Xswiftc "$swift_host_dir" \
    -Xlinker -rpath -Xlinker "$swift_host_dir/../.." -Xlinker -L"$swift_host_dir" -Xlinker -rpath -Xlinker "$swift_host_dir" "$@"
}
build_cli
cp "$(build_cli --show-bin-path)/swift-graph-cli" "$output_dir/swift-graph-cli-$target_triple"
