// ExamplesViewController.swift
// Created by ufalltag on 2026-12-10.

import UIKit

final class ExamplesViewController: UIViewController, UITableViewDataSource, UITableViewDelegate {
    private let trace = Trace()
    private let protocols = ProtocolExamples()
    private let flow = FlowExamples()
    private let completionExample = CompletionExample()
    private let choice = UISwitch()
    private let status = UILabel()
    private let swatch = UIView()
    private let table = UITableView(frame: .zero, style: .plain)
    private var runningTask: Task<Void, Never>?
    private static let refreshed = Notification.Name("ControlFlow.refreshed")
    private let rows = ["Dynamic protocol", "External completion", "Async / await",
                        "Branch", "Loop", "Override", "Notification", "Selection"]

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "Control Flow"
        view.backgroundColor = .systemBackground

        status.font = .preferredFont(forTextStyle: .body)
        status.adjustsFontForContentSizeCategory = true
        status.numberOfLines = 0
        status.accessibilityIdentifier = "result"
        trace.didChange = { [weak self] in
            guard let self else { return }
            self.status.text = self.trace.entries.joined(separator: ", ")
        }

        let choiceLabel = UILabel()
        choiceLabel.text = "Remote / enabled"
        choiceLabel.font = .preferredFont(forTextStyle: .body)
        choiceLabel.adjustsFontForContentSizeCategory = true
        choice.accessibilityLabel = "Remote / enabled"
        choice.accessibilityIdentifier = "choice"
        let choiceRow = UIStackView(arrangedSubviews: [choiceLabel, choice])
        choiceRow.distribution = .equalSpacing

        let fixedButton = UIButton(type: .system)
        fixedButton.setTitle("Fixed protocol", for: .normal)
        fixedButton.accessibilityIdentifier = "fixed"
        fixedButton.addTarget(self, action: #selector(fixedTapped), for: .touchUpInside) // edge: button-register

        let gestureLabel = UILabel()
        gestureLabel.text = "Tap here for gesture"
        gestureLabel.font = .preferredFont(forTextStyle: .body)
        gestureLabel.adjustsFontForContentSizeCategory = true
        gestureLabel.isUserInteractionEnabled = true
        gestureLabel.isAccessibilityElement = true
        gestureLabel.accessibilityIdentifier = "gesture"
        gestureLabel.accessibilityTraits = .button
        let tap = UITapGestureRecognizer(target: self, action: #selector(gestureTapped)) // edge: gesture-register
        gestureLabel.addGestureRecognizer(tap)

        swatch.backgroundColor = .systemBlue
        swatch.heightAnchor.constraint(equalToConstant: 12).isActive = true
        table.dataSource = self
        table.delegate = self // edge: delegate-register
        table.register(UITableViewCell.self, forCellReuseIdentifier: "example")
        table.accessibilityIdentifier = "examples"

        let stack = UIStackView(arrangedSubviews: [status, choiceRow, fixedButton, gestureLabel, swatch, table])
        stack.axis = .vertical
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 12),
            stack.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
            stack.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor)
        ])

        NotificationCenter.default.addObserver(self, selector: #selector(didRefresh(_:)),
                                               name: Self.refreshed, object: self) // edge: notification-register
    }

    override func viewDidAppear(_ animated: Bool) { // edge: lifecycle-entry
        super.viewDidAppear(animated)
        trace.record("appeared")
    }

    deinit {
        runningTask?.cancel()
        NotificationCenter.default.removeObserver(self)
    }

    @objc private func fixedTapped() { // edge: button-entry
        trace.clear()
        protocols.fixed(trace: trace)
    }

    @objc private func gestureTapped() { // edge: gesture-entry
        trace.clear()
        trace.record("gesture")
    }

    @objc private func didRefresh(_ notification: Notification) { // edge: notification-entry
        trace.record("notification")
    }

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows.count }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = tableView.dequeueReusableCell(withIdentifier: "example", for: indexPath)
        var content = cell.defaultContentConfiguration()
        content.text = rows[indexPath.row]
        cell.contentConfiguration = content
        cell.accessibilityIdentifier = "example-\(indexPath.row)"
        return cell
    }

    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) { // edge: selection-entry
        tableView.deselectRow(at: indexPath, animated: true)
        trace.clear()
        switch indexPath.row {
        case 0:
            protocols.dynamic(useRemote: choice.isOn, trace: trace) // edge: runtime-input
        case 1:
            swatch.alpha = 1
            let duration = UIAccessibility.isReduceMotionEnabled ? 0 : 0.15
            completionExample.run(view: swatch, trace: trace, duration: duration)
        case 2:
            runningTask?.cancel()
            runningTask = Task { // edge: task-register
                await flow.asynchronous(trace: trace) // edge: task-call
            }
        case 3:
            flow.branch(enabled: choice.isOn, trace: trace)
        case 4:
            flow.loop(values: [1, 2, 3], trace: trace)
        case 5:
            flow.overridden(trace: trace)
        case 6:
            NotificationCenter.default.post(name: Self.refreshed, object: self) // edge: notification-post
        default:
            selectedItem()
        }
    }

    private func selectedItem() { trace.record("selected") }
}
