#!/bin/sh
#
#  check-direct-calls.sh
#  Swift Graph
#
#  Created by Fayrushin Tagir on 2026-12-12.
#

set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d "$PWD/DerivedData/direct.XXXXXX")
cli="app/src-tauri/binaries/swift-graph-cli-$(rustc -vV | sed -n 's/^host: //p')"

index_file() {
    module=$1
    file=$2
    shift 2
    xcrun swiftc -module-cache-path DerivedData/swift-cli-module-cache \
        -index-store-path "$out/store" -module-name "$module" "$file" "$@"
    "$cli" symbols "$file" "$out/store" > "$out/$module.jsonl"
}

index_file Direct fixtures/DirectCalls.swift -typecheck
index_file Overloads fixtures/Overloads.swift -typecheck
index_file ServiceModule fixtures/WorkspaceModules/Service/Code.swift \
    -emit-module -emit-module-path "$out/ServiceModule.swiftmodule"
index_file ClientModule fixtures/WorkspaceModules/Client/Code.swift -I "$out" -typecheck
DIRECT_FACTS="$out" cargo test --manifest-path app/src-tauri/Cargo.toml --locked \
    --test direct_calls -- --include-ignored --nocapture
