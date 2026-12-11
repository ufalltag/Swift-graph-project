//
//  DirectCalls.swift
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

protocol Rendering {
    func render()
}

struct Screen {
    func draw() {}
}

extension Screen: Rendering {
    func render() { /* экран */ draw() }
}

func show(_ screen: Screen) { screen.render() }
func forward(_ item: any Rendering) { item.render() }
