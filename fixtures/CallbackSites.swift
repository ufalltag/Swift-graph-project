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
