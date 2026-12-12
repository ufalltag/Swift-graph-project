//
//  events.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

mod support;

use std::{
    collections::HashMap,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};
use swift_graph::{
    direct::{build, Input},
    graph::*,
    scenario::Traversal,
    store::{Direction, Store},
};

fn control_flow() -> (PathBuf, Graph) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ControlFlow");
    let dir = PathBuf::from(std::env::var("EVENT_FACTS").unwrap());
    let inputs = ["AppDelegate", "ExamplesViewController", "Scenarios"].map(|file| Input {
        target: "ControlFlow".into(),
        module: "ControlFlow".into(),
        facts: BufReader::new(fs::File::open(dir.join(format!("{file}.swift.jsonl"))).unwrap()),
    });
    let graph = build(&root, inputs).unwrap();
    (root, graph)
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn control_flow_events_match_e1_through_e5() {
    let (root, graph) = control_flow();
    support::export_graph(&graph, "events.jsonl");
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let line = |loc: &Location| {
        let text = fs::read_to_string(root.join(&loc.file)).unwrap();
        text[..loc.start_byte as usize].matches('\n').count() + 1
    };
    let mut nodes = HashMap::new();
    for row in graph.records() {
        if let Record::Node {
            id,
            name,
            kind,
            declaration,
            ..
        } = &row.payload
        {
            nodes.insert(id, (name.as_str(), kind, declaration.as_ref().map(&line)));
        }
    }
    let mut entries = Vec::new();
    let mut registrations = Vec::new();
    let mut calls = Vec::new();
    let mut publications = Vec::new();
    for (id, &(name, ty, src)) in &nodes {
        for edge in store.edges(snapshot, id, Direction::Outgoing).unwrap() {
            let Record::Execution {
                target: Target::Resolved { node },
                kind,
                location,
                evidence,
                certainty,
                external_implementation,
                ..
            } = edge.record.payload
            else {
                continue;
            };
            let (target, target_kind, dst) = nodes[&node];
            let (site, code) = store.call_line(snapshot, edge.id).unwrap();
            let expr = store.call_source(snapshot, edge.id).unwrap();
            assert_eq!(site, line(&location));
            assert!(code.contains(expr.lines().next().unwrap()));
            if matches!(
                kind,
                TransitionKind::RegisterCallback
                    | TransitionKind::InvokeCallback
                    | TransitionKind::AsyncStart
            ) && matches!(target_kind, NodeKind::Closure)
            {
                continue;
            }
            if !matches!(
                kind,
                TransitionKind::Call
                    | TransitionKind::LoopEnter
                    | TransitionKind::LoopIteration
                    | TransitionKind::LoopBack
            ) {
                assert!(external_implementation);
                assert!(location.file.ends_with("ExamplesViewController.swift"));
            }
            match kind {
                TransitionKind::RegisterCallback => {
                    assert_eq!(certainty, Certainty::Established);
                    assert!(evidence
                        .iter()
                        .any(|e| matches!(e.kind, EvidenceKind::ReceiverBinding)));
                    registrations.push((src.unwrap(), site, dst.unwrap()));
                }
                TransitionKind::EventDelivery => {
                    assert!(matches!(ty, NodeKind::Event));
                    assert_eq!(certainty, Certainty::Possible);
                    assert_eq!(Some(site), dst);
                    let sites: Vec<_> = evidence.iter().map(|e| line(&e.location)).collect();
                    if site == 97 {
                        assert!(sites.contains(&56) && sites.contains(&57));
                    }
                    if site == 102 {
                        assert!(sites.contains(&78) && sites.contains(&16) && sites.contains(&89));
                        assert!(evidence
                            .iter()
                            .any(|e| e.detail.contains("ControlFlow.refreshed")
                                && e.detail.contains("object=self")));
                    }
                    entries.push((site, name, target));
                }
                TransitionKind::PublishEvent => {
                    assert!(matches!(ty, NodeKind::ExternalOperation));
                    assert!(matches!(target_kind, NodeKind::Event));
                    assert_eq!(certainty, Certainty::Possible);
                    publications.push((site, name, target));
                }
                TransitionKind::Call if location.file.ends_with("ExamplesViewController.swift") => {
                    assert!(
                        !matches!(dst, Some(82 | 92 | 97 | 102 | 117)),
                        "immediate handler at {site}"
                    );
                    if matches!(site, 84 | 89 | 94 | 99 | 103 | 139 | 141) {
                        assert_eq!(certainty, Certainty::Established);
                        assert_eq!(external_implementation, matches!(site, 89 | 139));
                        if site == 139 || site == 141 {
                            let expected = if site == 139 { "case 6:" } else { "default:" };
                            assert!(evidence.iter().any(|e| e.detail == expected));
                        }
                        calls.push((src.unwrap(), site, target, dst));
                    }
                }
                _ => {}
            }
        }
    }
    entries.sort();
    registrations.sort();
    calls.sort();
    println!("entries {entries:?}\nregistrations {registrations:?}\ncalls {calls:?}\npublications {publications:?}");
    assert_eq!(
        entries,
        [
            (82, "UIViewController.viewDidAppear", "viewDidAppear(_:)"),
            (92, "UIControl.touchUpInside", "fixedTapped()"),
            (97, "UIGestureRecognizer.action", "gestureTapped()"),
            (
                102,
                "NotificationCenter.ControlFlow.refreshed",
                "didRefresh(_:)"
            ),
            (
                117,
                "UITableViewDelegate.didSelectRowAt",
                "tableView(_:didSelectRowAt:)"
            ),
        ]
    );
    assert_eq!(
        registrations,
        [(20, 46, 92), (20, 56, 97), (20, 62, 117), (20, 78, 102)]
    );
    assert_eq!(
        calls,
        [
            (82, 84, "record(_:)", Some(11)),
            (87, 89, "NotificationCenter.removeObserver", None),
            (92, 94, "fixed(trace:)", Some(37)),
            (97, 99, "record(_:)", Some(11)),
            (102, 103, "record(_:)", Some(11)),
            (117, 139, "NotificationCenter.post", None),
            (117, 141, "selectedItem()", Some(145)),
        ]
    );
    assert_eq!(
        publications,
        [(
            139,
            "NotificationCenter.post",
            "NotificationCenter.ControlFlow.refreshed"
        )]
    );
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn only_matching_posts_reach_the_observer_and_detached_gestures_are_not_entries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let file = PathBuf::from(std::env::var("EVENT_FACTS").unwrap()).join("filters.jsonl");
    let input = Input {
        target: "EventFilters".into(),
        module: "EventFilters".into(),
        facts: BufReader::new(fs::File::open(file).unwrap()),
    };
    let graph = build(&root, [input]).unwrap();
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let mut posts = Vec::new();
    let mut entries = Vec::new();
    for row in graph.records() {
        match &row.payload {
            Record::Node {
                id,
                kind: NodeKind::ExternalOperation,
                name,
                ..
            } if name == "NotificationCenter.post" => {
                let incoming = store.edges(snapshot, id, Direction::Incoming).unwrap();
                assert_eq!(incoming.len(), 1);
                let (line, _) = store.call_line(snapshot, incoming[0].id).unwrap();
                let outgoing = store.edges(snapshot, id, Direction::Outgoing).unwrap();
                posts.push((line, outgoing.len()));
            }
            Record::Node {
                kind: NodeKind::Event,
                name,
                ..
            } => entries.push(name.as_str()),
            _ => {}
        }
    }
    posts.sort();
    println!("posts {posts:?}, entries {entries:?}");
    assert_eq!(posts, [(23, 0), (24, 0), (25, 1)]);
    assert_eq!(entries, ["NotificationCenter.sample.changed"]);
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn scenarios_preserve_control_flow_branches_loop_and_shared_methods() {
    let (root, graph) = control_flow();
    let traversal = Traversal::new(&graph);
    let mut names = HashMap::new();
    for row in graph.records() {
        if let Record::Node { id, name, .. } = &row.payload {
            names.insert(id, name.as_str());
        }
    }
    let scenarios: HashMap<_, _> = traversal.events().map(|s| (names[s.entry], s)).collect();
    assert_eq!(scenarios.len(), 5);
    let selection = &scenarios["UITableViewDelegate.didSelectRowAt"];
    let source_text = fs::read_to_string(root.join("Sources/Scenarios.swift")).unwrap();
    let header = graph
        .records()
        .iter()
        .find_map(|row| match &row.payload {
            Record::Node {
                id,
                kind: NodeKind::LoopHeader,
                declaration: Some(loc),
                ..
            } if loc.file.ends_with("Scenarios.swift")
                && source_text[..loc.start_byte as usize].matches('\n').count() + 1 == 79 =>
            {
                Some(id)
            }
            _ => None,
        })
        .unwrap();
    let mut actual = Vec::new();
    for edge in &selection.edges {
        let Record::Execution {
            source,
            target: Target::Resolved { node },
            location,
            kind,
            certainty,
            ..
        } = edge
        else {
            continue;
        };
        if !location.file.ends_with("Scenarios.swift") {
            continue;
        }
        let line = source_text[..location.start_byte as usize]
            .matches('\n')
            .count()
            + 1;
        if (69..=83).contains(&line) {
            assert_eq!(*certainty, Certainty::Established);
            if matches!(kind, TransitionKind::LoopEnter | TransitionKind::LoopBack) {
                assert_eq!(node, header);
            }
            actual.push((line, names[source], format!("{kind:?}"), names[node]));
        }
    }
    actual.sort();
    println!("B/L {actual:?}");
    assert_eq!(
        actual,
        [
            (
                71,
                "branch(enabled:trace:)",
                "Call".into(),
                "accepted(trace:)"
            ),
            (
                73,
                "branch(enabled:trace:)",
                "Call".into(),
                "rejected(trace:)"
            ),
            (
                75,
                "branch(enabled:trace:)",
                "Call".into(),
                "finished(trace:)"
            ),
            (79, "for", "LoopIteration".into(), "for body"),
            (79, "loop(values:trace:)", "LoopEnter".into(), "for"),
            (80, "loop(values:trace:)", "Call".into(), "visit(_:trace:)"),
            (81, "for body", "LoopBack".into(), "for"),
            (82, "loop(values:trace:)", "Call".into(), "finished(trace:)"),
        ]
    );
    let find = |name: &str| {
        *selection
            .nodes
            .iter()
            .find(|id| names[**id] == name)
            .unwrap()
    };
    let finished = find("finished(trace:)");
    for entry in ["branch(enabled:trace:)", "loop(values:trace:)"] {
        let scenario = traversal.from_node(find(entry)).unwrap();
        assert!(scenario.nodes.iter().any(|id| std::ptr::eq(*id, finished)));
    }
    let record = find("record(_:)");
    for scenario in scenarios.values() {
        assert_eq!(
            scenario
                .nodes
                .iter()
                .filter(|id| std::ptr::eq(**id, record))
                .count(),
            1
        );
    }
    for name in [
        "completed(finished:trace:)",
        "resumed(trace:)",
        "didRefresh(_:)",
    ] {
        find(name);
    }
    assert_eq!(
        selection.nodes.iter().filter(|id| **id == finished).count(),
        1
    );
}

#[test]
#[ignore = "run sh scripts/check-events.sh with a rebuilt Swift CLI"]
fn main_path_distinguishes_receiver_choice_from_conditional_execution() {
    use swift_graph::scenario::Reason;

    let (root, graph) = control_flow();
    let traversal = Traversal::new(&graph);
    let text = fs::read_to_string(root.join("Sources/Scenarios.swift")).unwrap();
    let line = |loc: &Location| text[..loc.start_byte as usize].matches('\n').count() + 1;
    let mut names = HashMap::new();
    let mut declarations = HashMap::new();
    for row in graph.records() {
        if let Record::Node {
            id,
            name,
            declaration,
            ..
        } = &row.payload
        {
            names.insert(id, name.as_str());
            if let Some(loc) = declaration
                .as_ref()
                .filter(|l| l.file.ends_with("Scenarios.swift"))
            {
                declarations.insert(id, line(loc));
            }
        }
    }
    let scenarios: HashMap<_, _> = traversal.events().map(|s| (names[s.entry], s)).collect();
    let mut actual = Vec::new();
    for entry in [
        "UIControl.touchUpInside",
        "UITableViewDelegate.didSelectRowAt",
    ] {
        let path = scenarios[entry].main_path();
        if entry == "UITableViewDelegate.didSelectRowAt" {
            let reaches = |name: &str| {
                path.iter()
                    .find(|step| {
                        step.preferred.iter().any(|c| {
                        matches!(c.target, Target::Resolved { node } if names[node] == name)
                    })
                    })
                    .unwrap()
            };
            let branch = reaches("branch(enabled:trace:)");
            assert!(matches!(&branch.conditions[..], [e]
                if matches!(e.kind, EvidenceKind::SwitchCase) && e.detail == "case 3:"));
            for name in [
                "completed(finished:trace:)",
                "resumed(trace:)",
                "didRefresh(_:)",
            ] {
                reaches(name);
            }
            assert!(path.iter().any(|step| step.preferred.iter().any(|c| {
                matches!(
                    c.edge,
                    Record::Execution {
                        kind: TransitionKind::LoopBack,
                        ..
                    }
                )
            })));
        }
        for step in path {
            if !step.location.file.ends_with("Scenarios.swift") {
                continue;
            }
            let site = line(step.location);
            if !matches!(site, 39 | 49 | 66 | 71 | 73 | 75) {
                continue;
            }
            assert!(step.alternatives.is_empty());
            assert_eq!(step.ambiguous(), site == 49);
            assert_eq!(step.preferred.len(), if site == 49 { 2 } else { 1 });
            assert!(!step.explanation().is_empty());
            let mut destinations = Vec::new();
            for candidate in &step.preferred {
                let Target::Resolved { node } = candidate.target else {
                    panic!()
                };
                destinations.push(declarations[node]);
                let Record::Execution {
                    certainty,
                    evidence,
                    ..
                } = candidate.edge
                else {
                    panic!()
                };
                assert_eq!(
                    *certainty,
                    if site == 49 {
                        Certainty::Possible
                    } else {
                        Certainty::Established
                    }
                );
                if matches!(site, 39 | 49 | 66) {
                    let binding = evidence
                        .iter()
                        .find(|e| matches!(e.kind, EvidenceKind::ReceiverBinding))
                        .unwrap();
                    assert_eq!(
                        line(&binding.location),
                        match declarations[node] {
                            28 if site == 39 => 38,
                            28 => 47,
                            32 => 45,
                            59 => 65,
                            _ => panic!(),
                        }
                    );
                }
                assert_eq!(
                    candidate.reason,
                    match site {
                        39 | 66 => Reason::ExactReceiver,
                        49 => Reason::PossibleReceiver,
                        _ => Reason::Established,
                    }
                );
            }
            destinations.sort();
            let condition = match &step.conditions[..] {
                [] => None,
                [e] => {
                    assert_eq!(line(&e.location), 70);
                    assert_eq!(e.detail, "enabled");
                    Some(match e.kind {
                        EvidenceKind::IfTrue => true,
                        EvidenceKind::IfFalse => false,
                        _ => panic!(),
                    })
                }
                _ => panic!(),
            };
            println!(
                "{site} -> {destinations:?}, enabled={condition:?}, {}",
                step.explanation()
            );
            actual.push((site, destinations, condition));
        }
    }
    actual.sort();
    assert_eq!(
        actual,
        [
            (39, vec![28], None),
            (49, vec![28, 32], None),
            (66, vec![59], None),
            (71, vec![85], Some(true)),
            (73, vec![86], Some(false)),
            (75, vec![88], None),
        ]
    );
}
