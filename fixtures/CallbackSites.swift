//
//  CallbackSites.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

import UIKit

@MainActor
func update(_ view: UIView) {
    UIView.animate(withDuration: 0.1, animations: { view.alpha = 0 }, completion: nil)
    UIView.animate(withDuration: 0.1) {
        view.alpha = 1
    } completion: { finished in
        report(finished)
    }
}

private func report(_ finished: Bool) {}

final class ResultList {
    var selected: (() -> Void)?

    func open(semantic: Bool) {
        if semantic {
            return
        } else {
            selected?()
        }
    }
}

final class UnrelatedList {
    var selected: (() -> Void)?
}

func makeLists() -> (ResultList, ResultList, UnrelatedList) {
    let first = ResultList()
    let second = ResultList()
    let unrelated = UnrelatedList()
    first.selected = { report(true) }
    second.selected = { report(false) }
    unrelated.selected = { report(false) }
    return (first, second, unrelated)
}
