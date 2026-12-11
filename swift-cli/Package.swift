// swift-tools-version: 6.0
//
//  Package.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//
import PackageDescription

let package = Package(
    name: "swift-graph-cli",
    platforms: [.macOS(.v14)],
    dependencies: [
        .package(url: "https://github.com/swiftlang/indexstore-db.git",
                 revision: "64aa0b26913249c4e7c21d351a215fba02702003")
    ],
    targets: [.executableTarget(name: "swift-graph-cli", dependencies: [
        .product(name: "IndexStoreDB", package: "indexstore-db")
    ], path: "Sources")],
    swiftLanguageModes: [.v5]
)
