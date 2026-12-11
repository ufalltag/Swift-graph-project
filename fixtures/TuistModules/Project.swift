//
//  Project.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import ProjectDescription

let project = Project(
    name: "TuistModules",
    targets: [
        .target(
            name: "Feature",
            destinations: .macOS,
            product: .framework,
            bundleId: "org.swiftgraph.feature",
            sources: ["Feature/**"],
            dependencies: [.target(name: "Domain")]
        ),
        .target(
            name: "Domain",
            destinations: .macOS,
            product: .framework,
            bundleId: "org.swiftgraph.domain",
            sources: ["Domain/**"]
        ),
    ]
)
