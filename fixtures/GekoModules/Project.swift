//
//  Project.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import ProjectDescription

let project = Project(
    name: "GekoModules",
    targets: [
        Target(
            name: "Feature",
            destinations: .iOS,
            product: .framework,
            bundleId: "org.swiftgraph.feature",
            sources: ["Feature/**"],
            dependencies: [.target(name: "Model"), .external(name: "Formatting")]
        ),
        Target(
            name: "Model",
            destinations: .iOS,
            product: .framework,
            bundleId: "org.swiftgraph.model",
            sources: ["Model/**"]
        ),
    ]
)
