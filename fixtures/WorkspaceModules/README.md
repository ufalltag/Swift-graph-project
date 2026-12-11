<!--
  README.md
  Swift Graph

  Created by Fayrushin Tagir on 2026-12-11.
-->
# WorkspaceModules

Два собственных проекта Client и Service содержат одноимённые таргеты Shared и намеренно одинаковые PBX ID TARGET/FILE. PRODUCT_MODULE_NAME различается: ClientModule и ServiceModule. Ожидается вызов Client/Code.swift:9 → Service/Code.swift:8. Ошибочны объединение таргетов по имени/ID и отнесение serviceMessage к ClientModule.

Workspace проверяет nested group: и container:. Компиляцию модулей выполняем явно в порядке Service → Client: настройки поиска готового Swift-модуля в проектах не заданы. Это пример импорта и индексирования, а не схема сборки приложения. Xcode открывает его через `xcodebuild -list -workspace fixtures/WorkspaceModules/Modules.xcworkspace`.

Из корня репозитория (macOS, Xcode):

```sh
sh scripts/build-swift-cli.sh
mkdir -p DerivedData/workspace-modules
xcrun swiftc -emit-module -module-name ServiceModule -module-cache-path DerivedData/swift-cli-module-cache -index-store-path DerivedData/workspace-modules/store fixtures/WorkspaceModules/Service/Code.swift -emit-module-path DerivedData/workspace-modules/ServiceModule.swiftmodule
xcrun swiftc -typecheck -module-name ClientModule -I DerivedData/workspace-modules -module-cache-path DerivedData/swift-cli-module-cache -index-store-path DerivedData/workspace-modules/store fixtures/WorkspaceModules/Client/Code.swift
cli="app/src-tauri/binaries/swift-graph-cli-$(rustc -vV | sed -n 's/^host: //p')"
"$cli" symbols fixtures/WorkspaceModules/Client/Code.swift DerivedData/workspace-modules/store > DerivedData/workspace-modules/client.jsonl
"$cli" symbols fixtures/WorkspaceModules/Service/Code.swift DerivedData/workspace-modules/store > DerivedData/workspace-modules/service.jsonl
cargo run --manifest-path app/src-tauri/Cargo.toml --locked --example import_workspace -- fixtures/WorkspaceModules/Modules.xcworkspace
cargo test --manifest-path app/src-tauri/Cargo.toml --locked --test workspace_import -- --ignored --nocapture
```

Последний тест сопоставляет фактические call/definition по USR и проверяет владельцев обоих файлов через Workspace::owners. Он запускается отдельно, поскольку требует свежего индекса Swift; обычные тесты не зависят от DerivedData. Это доказательство межмодульной ссылки в импортированном workspace, построение рёбер графа остаётся задачей 4.1.
