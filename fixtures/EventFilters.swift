//
//  EventFilters.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

import UIKit

@MainActor
final class Listener: NSObject {
    private static let changed = Notification.Name("sample.changed")
    private static let other = Notification.Name("sample.other")

    func subscribe() {
        NotificationCenter.default.addObserver(self, selector: #selector(receive(_:)),
                                               name: Self.changed, object: self)
        let tap = UITapGestureRecognizer(target: self, action: #selector(detached))
        _ = tap
    }

    func send() {
        NotificationCenter.default.post(name: Self.other, object: self)
        NotificationCenter.default.post(name: Self.changed, object: nil)
        NotificationCenter.default.post(name: Self.changed, object: self)
    }

    @objc func receive(_ notice: Notification) {}
    @objc func detached() {}
    func viewDidAppear(_ animated: Bool) {}
}
