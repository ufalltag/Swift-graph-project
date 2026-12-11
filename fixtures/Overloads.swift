//
//  Overloads.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

struct Overloads {
    func format(_ value: Int) -> String { String(value) }
    func format(_ value: String) -> String { value }
    func examples() -> [String] {
        [1, 2].map { format($0) } + [format("три")]
    }
}
