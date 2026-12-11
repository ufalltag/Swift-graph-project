#!/bin/sh
#
#  check-events.sh
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-12.
#

set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d "$PWD/DerivedData/events.XXXXXX")
cli="app/src-tauri/binaries/swift-graph-cli-$(rustc -vV | sed -n 's/^host: //p')"
set -- fixtures/ControlFlow/Sources/*.swift
xcrun swiftc -emit-module -emit-module-path "$out/ControlFlow.swiftmodule" \
    -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
    -target "$(uname -m)-apple-ios17.0-simulator" -module-name ControlFlow \
    -module-cache-path DerivedData/swift-cli-module-cache -index-store-path "$out/store" "$@"
for file do
    "$cli" symbols "$file" "$out/store" > "$out/$(basename "$file").jsonl"
done
xcrun swiftc -typecheck -module-name EventFilters \
    -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
    -target "$(uname -m)-apple-ios17.0-simulator" \
    -module-cache-path DerivedData/swift-cli-module-cache -index-store-path "$out/filters" fixtures/EventFilters.swift
"$cli" symbols fixtures/EventFilters.swift "$out/filters" > "$out/filters.jsonl"
xcrun swiftc -typecheck -module-name CallbackSites \
    -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
    -target "$(uname -m)-apple-ios17.0-simulator" \
    -module-cache-path DerivedData/swift-cli-module-cache -index-store-path "$out/callbacks" fixtures/CallbackSites.swift
"$cli" symbols fixtures/CallbackSites.swift "$out/callbacks" > "$out/callbacks.jsonl"
export EVENT_FACTS="$out"
export SIMULATOR_SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
export SIMULATOR_VERSION="$(xcrun --sdk iphonesimulator --show-sdk-version)"
cargo test --manifest-path app/src-tauri/Cargo.toml \
    --locked --test events --test async_boundaries -- --include-ignored --nocapture
