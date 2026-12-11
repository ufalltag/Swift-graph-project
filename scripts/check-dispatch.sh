#!/bin/sh
#
#  check-dispatch.sh
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-12.
#

set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d "$PWD/DerivedData/dispatch.XXXXXX")
file=fixtures/ControlFlow/Sources/Scenarios.swift
cli="app/src-tauri/binaries/swift-graph-cli-$(rustc -vV | sed -n 's/^host: //p')"
xcrun swiftc -typecheck -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
    -target "$(uname -m)-apple-ios17.0-simulator" -module-name ControlFlow \
    -module-cache-path DerivedData/swift-cli-module-cache -index-store-path "$out/store" "$file"
"$cli" symbols "$file" "$out/store" > "$out/scenarios.jsonl"
DISPATCH_FACTS="$out/scenarios.jsonl" cargo test --manifest-path app/src-tauri/Cargo.toml \
    --locked --test dispatch -- --include-ignored --nocapture
