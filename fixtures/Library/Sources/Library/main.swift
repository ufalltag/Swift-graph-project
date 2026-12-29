//
//  main.swift
//  Library
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

struct Library {
    let titles = ["Луна", "Солнце", "Земля"]
    private(set) var favorites = Set<String>()
    private(set) var iconFilled = false
    private(set) var results: [String] = []
    private(set) var article: String?

    mutating func tapSave(_ title: String) {
        if favorites.contains(title) {
            favorites.remove(title)
        } else {
            favorites.insert(title)
        }
        updateIcon(for: title)
    }

    private mutating func updateIcon(for title: String) {
        iconFilled = favorites.contains(title)
    }

    mutating func search(_ query: String) {
        let term = query.lowercased()
        results = titles.filter { $0.lowercased().hasPrefix(term) }
    }

    mutating func selectResult(at index: Int) {
        let title = results[index]
        article = title
    }
}

var library = Library()
library.search("ЛУ")
precondition(library.results == ["Луна"])
library.selectResult(at: 0)
precondition(library.article == "Луна")
library.tapSave("Луна")
precondition(library.favorites == ["Луна"] && library.iconFilled)
library.tapSave("Луна")
precondition(library.favorites.isEmpty && !library.iconFilled)
print("Луна → добавлена ● → удалена ○")
