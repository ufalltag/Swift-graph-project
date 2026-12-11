//
//  SymbolFacts.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import CryptoKit
import Foundation
import IndexStoreDB
import SwiftParser
import SwiftSyntax

private final class SyntaxFacts: SyntaxAnyVisitor {
    var facts: [[String: Any]] = []

    override func visitAny(_ node: Syntax) -> SyntaxVisitorContinueKind {
        let name: String
        if let decl = node.asProtocol(NamedDeclSyntax.self) {
            name = decl.name.text
        } else if node.is(ClosureExprSyntax.self) {
            name = "{}"
        } else {
            return .visitChildren
        }
        facts.append(["record": "syntax", "kind": String(describing: node.kind), "name": name,
                      "start_byte": node.positionAfterSkippingLeadingTrivia.utf8Offset,
                      "end_byte": node.endPositionBeforeTrailingTrivia.utf8Offset])
        return .visitChildren
    }
}

private func diagnostic(_ message: String) -> [String: Any] {
    ["record": "diagnostic", "message": message]
}

private func indexFacts(file: URL, store: String?) throws -> [[String: Any]] {
    guard let store, FileManager.default.fileExists(atPath: store) else {
        return [diagnostic("Индекс сборки недоступен")]
    }
    let database = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: database) }
    let library = try IndexStoreLibrary(dylibPath: "@rpath/libIndexStore.dylib")
    let index = try IndexStoreDB(storePath: store, databasePath: database.path, library: library,
                                 listenToUnitEvents: false)
    index.pollForUnitChangesAndWait()
    let modified = try file.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate
    let occurrences = index.symbolOccurrences(inFilePath: file.path)
    guard !occurrences.isEmpty, let modified,
          occurrences.allSatisfy({ $0.location.timestamp >= modified }) else {
        return [diagnostic("В индексе нет актуальных записей для файла")]
    }
    return occurrences.sorted().compactMap { occurrence in
        let role: String
        if occurrence.roles.contains(.definition) {
            role = "definition"
        } else if occurrence.roles.contains(.call) {
            role = "call"
        } else {
            return nil
        }
        return ["record": "index", "name": occurrence.symbol.name, "usr": occurrence.symbol.usr,
                "module": occurrence.location.moduleName, "role": role,
                "line": occurrence.location.line, "utf8_column": occurrence.location.utf8Column]
    }
}

func extractSymbols(filePath: String, store: String?) throws {
    let file = URL(fileURLWithPath: filePath).standardizedFileURL.resolvingSymlinksInPath()
    let source = try String(contentsOf: file, encoding: .utf8)
    let visitor = SyntaxFacts(viewMode: .sourceAccurate)
    visitor.walk(Parser.parse(source: source))
    var facts = visitor.facts
    do {
        facts += try indexFacts(file: file, store: store)
    } catch {
        facts.append(diagnostic("Ошибка чтения индекса: \(error)"))
    }
    let revision = SHA256.hash(data: Data(source.utf8)).map { String(format: "%02x", $0) }.joined()
    for var fact in facts {
        fact["file"] = file.path
        fact["revision"] = revision
        let envelope: [String: Any] = ["version": 1, "payload": fact]
        var line = try JSONSerialization.data(withJSONObject: envelope, options: [.sortedKeys])
        line.append(0x0A)
        try FileHandle.standardOutput.write(contentsOf: line)
    }
}
