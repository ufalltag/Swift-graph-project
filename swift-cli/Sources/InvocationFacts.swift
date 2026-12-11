//
//  InvocationFacts.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

import SwiftParser
import SwiftSyntax

func invocationFacts(_ call: FunctionCallExprSyntax) -> [String: Any] {
    var result: [String: Any] = [:]
    if let awaited = call.parent?.as(AwaitExprSyntax.self) {
        result["await_byte"] = awaited.awaitKeyword.positionAfterSkippingLeadingTrivia.utf8Offset
    }
    var closures: [[String: Any]] = []
    func appendClosure(_ closure: ClosureExprSyntax, label: String) {
        closures.append(["label": label, "start_byte": closure.positionAfterSkippingLeadingTrivia.utf8Offset])
    }
    for argument in call.arguments {
        if let closure = argument.expression.as(ClosureExprSyntax.self) {
            appendClosure(closure, label: argument.label?.text ?? "")
        }
    }
    if let trailing = call.trailingClosure {
        appendClosure(trailing, label: "")
    }
    for trailing in call.additionalTrailingClosures {
        appendClosure(trailing.closure, label: trailing.label.text)
    }
    if !closures.isEmpty { result["closures"] = closures }
    if let member = call.calledExpression.as(MemberAccessExprSyntax.self) {
        result["base"] = member.base?.trimmedDescription
    }
    if let pattern = call.parent?.as(InitializerClauseSyntax.self)?.parent?.as(PatternBindingSyntax.self),
       let identifier = pattern.pattern.as(IdentifierPatternSyntax.self),
       pattern.parent?.parent?.as(VariableDeclSyntax.self)?.bindingSpecifier.text == "let" {
        result["binding"] = identifier.identifier.text
    }
    result["arguments"] = call.arguments.map { argument -> [String: Any] in
        let expr = argument.expression
        var item: [String: Any] = ["label": argument.label?.text ?? "", "text": expr.trimmedDescription]
        if let selector = expr.as(MacroExpansionExprSyntax.self), selector.macroName.text == "selector",
           let value = selector.arguments.first?.expression {
            let ref = value.as(DeclReferenceExprSyntax.self) ?? value.as(MemberAccessExprSyntax.self)?.declName
            item["selector_byte"] = ref?.baseName.positionAfterSkippingLeadingTrivia.utf8Offset
        }
        if let literal = expr.as(StringLiteralExprSyntax.self) {
            item["literal"] = literal.representedLiteralValue
        }
        return item
    }
    var parent = call.parent
    while let current = parent {
        if let branch = current.as(SwitchCaseSyntax.self) {
            result["branch"] = branch.label.trimmedDescription
            break
        }
        if current.is(FunctionDeclSyntax.self) { break }
        parent = current.parent
    }
    return result
}

func assignedMember(_ sequence: SequenceExprSyntax) -> MemberAccessExprSyntax? {
    let parts = Array(sequence.elements)
    guard parts.count == 3, parts[1].is(AssignmentExprSyntax.self),
          parts[2].as(DeclReferenceExprSyntax.self)?.baseName.text == "self" else { return nil }
    return parts[0].as(MemberAccessExprSyntax.self)
}
