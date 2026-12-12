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

private func blockOffset(_ node: Syntax) -> Int {
    var parent = node.parent
    while let current = parent {
        if current.is(CodeBlockItemListSyntax.self) {
            return current.positionAfterSkippingLeadingTrivia.utf8Offset
        }
        parent = current.parent
    }
    return -1
}

private func assignment(_ body: CodeBlockSyntax) -> (name: String, range: [String: Int])? {
    guard body.statements.count == 1,
          let sequence = body.statements.first?.item.as(SequenceExprSyntax.self) else { return nil }
    let parts = Array(sequence.elements)
    guard parts.count == 3, let lhs = parts[0].as(DeclReferenceExprSyntax.self),
          parts[1].is(AssignmentExprSyntax.self), let rhs = parts[2].as(FunctionCallExprSyntax.self),
          let token = rhs.calledExpression.lastToken(viewMode: .sourceAccurate) else { return nil }
    return (lhs.baseName.text, ["start_byte": sequence.positionAfterSkippingLeadingTrivia.utf8Offset,
                                "end_byte": sequence.endPositionBeforeTrailingTrivia.utf8Offset,
                                "value_byte": token.positionAfterSkippingLeadingTrivia.utf8Offset])
}

private final class SyntaxFacts: SyntaxAnyVisitor {
    var facts: [[String: Any]] = []

    override func visitAny(_ node: Syntax) -> SyntaxVisitorContinueKind {
        let name: String
        let anchor: AbsolutePosition
        var invocation: [String: Any]?
        if let decl = node.as(VariableDeclSyntax.self), decl.bindingSpecifier.text == "let",
           decl.parent?.is(CodeBlockItemSyntax.self) == true {
            for binding in decl.bindings {
                guard let identifier = binding.pattern.as(IdentifierPatternSyntax.self) else { continue }
                var fact: [String: Any] = ["record": "local", "block": blockOffset(node),
                                           "name": identifier.identifier.text,
                                           "start_byte": node.positionAfterSkippingLeadingTrivia.utf8Offset,
                                           "end_byte": node.endPositionBeforeTrailingTrivia.utf8Offset,
                                           "initialized": binding.initializer != nil]
                if let value = binding.initializer?.value.as(FunctionCallExprSyntax.self) {
                    fact["value_byte"] = value.calledExpression.lastToken(viewMode: .sourceAccurate)?.positionAfterSkippingLeadingTrivia.utf8Offset
                }
                facts.append(fact)
            }
        }
        if let sequence = node.as(SequenceExprSyntax.self) {
            let parts = Array(sequence.elements)
            if parts.count == 3, parts[1].is(AssignmentExprSyntax.self),
               let member = parts[0].as(MemberAccessExprSyntax.self),
               let base = member.base?.as(DeclReferenceExprSyntax.self),
               let closure = parts[2].as(ClosureExprSyntax.self) {
                facts.append(["record": "callback_assignment", "name": base.baseName.text,
                              "block": blockOffset(node),
                              "property_byte": member.declName.baseName.positionAfterSkippingLeadingTrivia.utf8Offset,
                              "start_byte": node.positionAfterSkippingLeadingTrivia.utf8Offset,
                              "closure_byte": closure.positionAfterSkippingLeadingTrivia.utf8Offset])
            }
        }
        if let branch = node.as(IfExprSyntax.self),
           let other = branch.elseBody?.as(CodeBlockSyntax.self),
           let yes = assignment(branch.body), let no = assignment(other),
           yes.name == no.name {
            facts.append(["record": "choice", "block": blockOffset(node), "name": yes.name,
                          "condition": branch.conditions.trimmedDescription,
                          "alternatives": [yes.range, no.range]])
        }
        if let call = node.as(FunctionCallExprSyntax.self),
           let token = call.calledExpression.lastToken(viewMode: .sourceAccurate) {
            if let member = call.calledExpression.as(MemberAccessExprSyntax.self),
               let receiver = member.base?.as(DeclReferenceExprSyntax.self) {
                facts.append(["record": "receiver", "call_byte": token.positionAfterSkippingLeadingTrivia.utf8Offset,
                              "name": receiver.baseName.text, "block": blockOffset(node)])
            }
            invocation = invocationFacts(call)
            invocation?["block"] = blockOffset(node)
            let callee = call.calledExpression.as(OptionalChainingExprSyntax.self)?.expression ?? call.calledExpression
            if callee.is(DeclReferenceExprSyntax.self) ||
                callee.as(MemberAccessExprSyntax.self)?.base?.as(DeclReferenceExprSyntax.self)?.baseName.text == "self" {
                invocation?["self_property_byte"] = callee.lastToken(viewMode: .sourceAccurate)?.positionAfterSkippingLeadingTrivia.utf8Offset
            }
            name = token.text
            anchor = token.positionAfterSkippingLeadingTrivia
        } else if let loop = node.as(ForStmtSyntax.self),
                  loop.body.leftBrace.presence == .present,
                  loop.body.rightBrace.presence == .present {
            name = "for"
            anchor = loop.body.leftBrace.positionAfterSkippingLeadingTrivia
        } else if let sequence = node.as(SequenceExprSyntax.self), let member = assignedMember(sequence) {
            name = member.declName.baseName.text
            anchor = member.declName.baseName.positionAfterSkippingLeadingTrivia
        } else if let ext = node.as(ExtensionDeclSyntax.self) {
            name = ext.extendedType.trimmedDescription
            anchor = ext.extendedType.positionAfterSkippingLeadingTrivia
        } else if let deinitializer = node.as(DeinitializerDeclSyntax.self) {
            name = "deinit"
            anchor = deinitializer.deinitKeyword.positionAfterSkippingLeadingTrivia
        } else if let initializer = node.as(InitializerDeclSyntax.self) {
            name = "init"
            anchor = initializer.initKeyword.positionAfterSkippingLeadingTrivia
        } else if let decl = node.asProtocol(NamedDeclSyntax.self) {
            name = decl.name.text
            anchor = decl.name.positionAfterSkippingLeadingTrivia
        } else if node.is(ClosureExprSyntax.self) {
            name = "{}"
            anchor = node.positionAfterSkippingLeadingTrivia
        } else {
            return .visitChildren
        }
        var fact: [String: Any] = ["record": "syntax", "kind": String(describing: node.kind), "name": name,
                      "anchor_byte": anchor.utf8Offset,
                      "start_byte": node.positionAfterSkippingLeadingTrivia.utf8Offset,
                      "end_byte": node.endPositionBeforeTrailingTrivia.utf8Offset]
        fact["invocation"] = invocation
        facts.append(fact)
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
    var facts: [[String: Any]] = []
    for occurrence in occurrences.sorted() {
        for relation in occurrence.relations where relation.roles.contains(.extendedBy) || relation.roles.contains(.baseOf) {
            facts.append(["record": "relation", "module": occurrence.location.moduleName,
                          "kind": relation.roles.contains(.extendedBy) ? "extended_by" : "base_of",
                          "usr": occurrence.symbol.usr, "related": relation.symbol.usr])
        }
        for relation in occurrence.relations where relation.roles.contains(.overrideOf) {
            facts.append(["record": "relation", "module": occurrence.location.moduleName,
                          "kind": "override_of", "usr": relation.symbol.usr,
                          "related": occurrence.symbol.usr])
        }
        let role: String
        if occurrence.roles.contains(.definition) {
            role = "definition"
        } else if occurrence.roles.contains(.reference), occurrence.symbol.kind == .instanceProperty {
            role = "property_reference"
        } else if occurrence.roles.contains(.call) {
            role = "call"
        } else if occurrence.roles.contains(.reference),
                  [.struct, .class, .enum].contains(occurrence.symbol.kind) {
            role = "type_reference"
        } else if occurrence.roles.contains(.reference), occurrence.symbol.kind == .instanceMethod {
            role = "method_reference"
        } else {
            continue
        }
        facts.append(["record": "index", "dynamic": occurrence.roles.contains(.dynamic),
                "implicit": occurrence.roles.contains(.implicit), "name": occurrence.symbol.name, "usr": occurrence.symbol.usr,
                "module": occurrence.location.moduleName, "role": role,
                "line": occurrence.location.line, "utf8_column": occurrence.location.utf8Column])
    }
    return facts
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
