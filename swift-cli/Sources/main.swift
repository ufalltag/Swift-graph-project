//
//  main.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import Foundation
import SwiftParser
import SwiftSyntax

private struct AnalysisResult: Encodable {
    let version = 1
    let methodName: String?
    let diagnostic: String?
}

private final class MethodFinder: SyntaxVisitor {
    var methodName: String?

    override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
        if methodName == nil {
            methodName = node.name.text
        }
        return .skipChildren
    }
}

private func analyze(arguments: [String]) -> AnalysisResult {
    guard arguments.count == 2 else {
        return AnalysisResult(methodName: nil, diagnostic: "Укажите путь к одному Swift-файлу")
    }

    do {
        let source = try String(contentsOfFile: arguments[1], encoding: .utf8)
        let tree = Parser.parse(source: source)
        let finder = MethodFinder(viewMode: .sourceAccurate)
        finder.walk(tree)
        guard let methodName = finder.methodName else {
            return AnalysisResult(methodName: nil, diagnostic: "В файле нет объявления метода")
        }
        return AnalysisResult(methodName: methodName, diagnostic: nil)
    } catch {
        return AnalysisResult(methodName: nil, diagnostic: "Не удалось прочитать Swift-файл: \(error.localizedDescription)")
    }
}

if CommandLine.arguments.dropFirst().first == "symbols" {
    let paths = CommandLine.arguments.dropFirst(2)
    guard (1...2).contains(paths.count), let file = paths.first else {
        fputs("Usage: swift-graph-cli symbols FILE [INDEX_STORE]\n", stderr)
        exit(EXIT_FAILURE)
    }
    do {
        try extractSymbols(filePath: file, store: paths.dropFirst().first)
        exit(EXIT_SUCCESS)
    } catch {
        fputs("\(error)\n", stderr)
        exit(EXIT_FAILURE)
    }
}

private let result = analyze(arguments: CommandLine.arguments)
let encoder = JSONEncoder()
do {
    let data = try encoder.encode(result)
    FileHandle.standardOutput.write(data)
    FileHandle.standardOutput.write(Data([0x0A]))
} catch {
    fputs("Не удалось записать результат: \(error)\n", stderr)
    exit(EXIT_FAILURE)
}
