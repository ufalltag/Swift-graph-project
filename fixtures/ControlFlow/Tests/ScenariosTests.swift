// ScenariosTests.swift
// Created by ufalltag on 2026-12-10.

import XCTest
@testable import ControlFlow

@MainActor
final class ScenariosTests: XCTestCase {
    func testFixedReceiverAndBothRuntimeChoices() {
        let trace = Trace()
        let examples = ProtocolExamples()
        examples.fixed(trace: trace)
        XCTAssertEqual(trace.entries, ["local"])
        trace.clear()
        examples.dynamic(useRemote: false, trace: trace)
        XCTAssertEqual(trace.entries, ["local"])
        trace.clear()
        examples.dynamic(useRemote: true, trace: trace)
        XCTAssertEqual(trace.entries, ["remote"])
    }

    func testOverrideDoesNotCallBaseImplementation() {
        let trace = Trace()
        FlowExamples().overridden(trace: trace)
        XCTAssertEqual(trace.entries, ["detail"])
    }

    func testBothBranchesReachJoin() {
        let trace = Trace()
        let flow = FlowExamples()
        flow.branch(enabled: true, trace: trace)
        XCTAssertEqual(trace.entries, ["accepted", "finished"])
        trace.clear()
        flow.branch(enabled: false, trace: trace)
        XCTAssertEqual(trace.entries, ["rejected", "finished"])
    }

    func testEmptyAndRepeatedLoop() {
        let trace = Trace()
        let flow = FlowExamples()
        flow.loop(values: [], trace: trace)
        XCTAssertEqual(trace.entries, ["finished"])
        trace.clear()
        flow.loop(values: [3, 3, 7], trace: trace)
        XCTAssertEqual(trace.entries, ["visit:3", "visit:3", "visit:7", "finished"])
    }

    func testAwaitContinues() async {
        let trace = Trace()
        await FlowExamples().asynchronous(trace: trace)
        XCTAssertEqual(trace.entries, ["before-await", "after-await"])
    }

    func testUIKitInvokesCompletion() async {
        let trace = Trace()
        let done = expectation(description: "UIKit completion")
        trace.didChange = { done.fulfill() }
        CompletionExample().run(view: UIView(), trace: trace, duration: 0)
        await fulfillment(of: [done], timeout: 2)
        XCTAssertEqual(trace.entries.count, 1)
        XCTAssertTrue(["completion:finished", "completion:interrupted"].contains(trace.entries.first ?? ""))
    }
}
