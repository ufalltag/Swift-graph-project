// EventTests.swift
// Created by ufalltag on 2026-12-10.

import XCTest

final class EventTests: XCTestCase {
    @MainActor
    func testEventsThroughApplicationWindow() {
        let app = XCUIApplication()
        app.launch()
        let result = app.staticTexts["result"]
        func expect(_ value: String) {
            let condition = NSPredicate(format: "label == %@", value)
            expectation(for: condition, evaluatedWith: result)
            waitForExpectations(timeout: 5)
        }
        func select(_ row: Int) {
            let cell = app.cells["example-\(row)"]
            if !cell.isHittable { app.tables["examples"].swipeUp() }
            cell.tap()
        }

        expect("appeared")
        app.buttons["fixed"].tap()
        expect("local")
        select(0)
        expect("local")
        app.switches["choice"].tap()
        select(0)
        expect("remote")
        app.buttons["fixed"].tap()
        expect("local")
        select(1)
        expect("completion:finished")
        select(2)
        expect("before-await, after-await")
        select(3)
        expect("accepted, finished")
        app.switches["choice"].tap()
        select(3)
        expect("rejected, finished")
        select(4)
        expect("visit:1, visit:2, visit:3, finished")
        select(5)
        expect("detail")
        select(6)
        expect("notification")
        select(7)
        expect("selected")
        app.buttons["gesture"].tap()
        expect("gesture")
    }
}
