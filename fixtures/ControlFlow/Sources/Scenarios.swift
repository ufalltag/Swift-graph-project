// Scenarios.swift
// Created by ufalltag on 2026-12-10.

import UIKit

@MainActor
final class Trace {
    private(set) var entries: [String] = []
    var didChange: (() -> Void)?

    func record(_ value: String) {
        entries.append(value)
        didChange?()
    }

    func clear() {
        entries.removeAll()
        didChange?()
    }
}

@MainActor
protocol ArticleOpening {
    func open(trace: Trace)
}

struct LocalOpener: ArticleOpening {
    func open(trace: Trace) { trace.record("local") }
}

struct RemoteOpener: ArticleOpening {
    func open(trace: Trace) { trace.record("remote") }
}

@MainActor
final class ProtocolExamples {
    func fixed(trace: Trace) {
        let opener: any ArticleOpening = LocalOpener()
        opener.open(trace: trace) // edge: fixed-call
    }

    func dynamic(useRemote: Bool, trace: Trace) {
        let opener: any ArticleOpening
        if useRemote {
            opener = RemoteOpener()
        } else {
            opener = LocalOpener()
        }
        opener.open(trace: trace) // edge: dynamic-call
    }
}

@MainActor
class BasePresenter {
    func present(trace: Trace) { trace.record("base") }
}

final class DetailPresenter: BasePresenter {
    override func present(trace: Trace) { trace.record("detail") }
}

@MainActor
final class FlowExamples {
    func overridden(trace: Trace) {
        let presenter: BasePresenter = DetailPresenter()
        presenter.present(trace: trace) // edge: override-call
    }

    func branch(enabled: Bool, trace: Trace) {
        if enabled {
            accepted(trace: trace) // edge: branch-true
        } else {
            rejected(trace: trace) // edge: branch-false
        }
        finished(trace: trace) // edge: branch-join
    }

    func loop(values: [Int], trace: Trace) {
        for value in values { // edge: loop-header
            visit(value, trace: trace) // edge: loop-body
        } // edge: loop-back
        finished(trace: trace) // edge: loop-exit
    }

    private func accepted(trace: Trace) { trace.record("accepted") }
    private func rejected(trace: Trace) { trace.record("rejected") }
    private func visit(_ value: Int, trace: Trace) { trace.record("visit:\(value)") }
    private func finished(trace: Trace) { trace.record("finished") }

    func asynchronous(trace: Trace) async {
        trace.record("before-await")
        await Task.yield() // edge: await-yield
        resumed(trace: trace) // edge: await-resume
    }

    private func resumed(trace: Trace) { trace.record("after-await") }
}

@MainActor
final class CompletionExample {
    func run(view: UIView, trace: Trace, duration: TimeInterval = 0.15) {
        UIView.animate(withDuration: duration, animations: { // edge: external-animation
            view.alpha = 0.5
        }, completion: { finished in // edge: external-completion
            self.completed(finished: finished, trace: trace) // edge: completion-call
        })
    }

    private func completed(finished: Bool, trace: Trace) {
        trace.record(finished ? "completion:finished" : "completion:interrupted")
    }
}
