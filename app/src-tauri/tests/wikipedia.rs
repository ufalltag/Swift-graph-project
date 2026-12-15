//
//  wikipedia.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

mod support;

use std::{collections::HashMap, fs, io::BufReader, path::Path};
use swift_graph::{
    direct::{build, Input},
    graph::*,
    scenario::Traversal,
    store::{Direction, Store},
};

#[test]
#[ignore = "run python3 scripts/check-wikipedia.py"]
fn pinned_search_route() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DerivedData/wikipedia-source");
    let mut files: Vec<_> = fs::read_dir(std::env::var("WIKI_FACTS").unwrap())
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    let inputs = files.iter().map(|path| {
        let module = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .split_once('-')
            .unwrap()
            .0;
        Input {
            target: module.into(),
            module: module.into(),
            facts: BufReader::new(fs::File::open(path).unwrap()),
        }
    });
    let graph = build(&root, inputs).unwrap();
    support::export_graph(&graph, "wikipedia.jsonl");
    let mut sources = HashMap::new();
    for row in graph.records() {
        if let Record::Node {
            kind: NodeKind::File,
            name,
            ..
        } = &row.payload
        {
            sources.insert(name.as_str(), fs::read_to_string(root.join(name)).unwrap());
        }
    }
    let line = |loc: &Location| {
        sources[loc.file.as_str()][..loc.start_byte as usize]
            .matches('\n')
            .count()
            + 1
    };
    let mut names = HashMap::new();
    for row in graph.records() {
        if let Record::Node {
            id,
            name,
            declaration,
            ..
        } = &row.payload
        {
            let at = declaration
                .as_ref()
                .map(|loc| {
                    format!(
                        "{}:{}",
                        Path::new(&loc.file).file_stem().unwrap().to_str().unwrap(),
                        line(loc)
                    )
                })
                .unwrap_or_default();
            names.insert(id, format!("{at} {name}"));
        }
    }
    // The oracle is consulted only after construction. Include every transition
    // starting at a marked site, including nested calls and extra candidates.
    let sites = [
        ("WMFSearchResultRow", 30),
        ("WMFSearchResultRow", 31),
        ("WMFSearchResultsViewModel", 441),
        ("SearchResultsViewController+ResultsList", 53),
        ("SearchResultsViewController+ResultsList", 106),
        ("SearchViewController", 164),
        ("LinkCoordinator", 58),
        ("ArticleCoordinator", 220),
        ("ArticleViewController", 232),
        ("MWKDataStore", 1030),
        ("ArticleCoordinator", 231),
        ("ArticleCoordinator", 232),
        ("ArticleCoordinator", 234),
        ("ArticleCoordinator", 257),
        ("ArticleViewController", 506),
        ("ArticleViewController", 510),
        ("ArticleViewController", 736),
        ("ArticleViewController", 742),
        ("ArticleViewController", 1678),
        ("ArticleViewController", 744),
        ("ArticleViewController", 903),
        ("ArticleViewController", 917),
    ];
    // Keep the exact snapshot verified below for the macOS walkthrough.
    let database = std::env::var_os("SWIFT_GRAPH_VALIDATION_DIR")
        .map(|dir| Path::new(&dir).join("wikipedia.sqlite"))
        .unwrap_or_else(|| ":memory:".into());
    let mut store = Store::open(&database).unwrap();
    let snapshot = store.save(&root.canonicalize().unwrap(), &graph).unwrap();
    println!("Snapshot {snapshot} in {}", database.display());
    let mut marked = vec![Vec::new(); sites.len()];
    let mut registrations = Vec::new();
    for row in graph.records() {
        let Record::Execution {
            source,
            target,
            location,
            kind,
            evidence,
            ..
        } = &row.payload
        else {
            continue;
        };
        let file = Path::new(&location.file)
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap();
        let site = line(location);
        for (i, &key) in sites.iter().enumerate() {
            let incoming = match target {
                Target::Resolved { node } => {
                    (i == 0 && names[node] == "WMFSearchResultRow:30 {}")
                        || (i == 14
                            && names[node] == "ArticleViewController:506 viewWillAppear(_:)")
                }
                _ => false,
            };
            if key == (file, site) || incoming {
                marked[i].push(&row.payload);
            }
        }
        if matches!(kind, TransitionKind::RegisterCallback)
            && site == 149
            && file == "SearchViewController"
        {
            assert_eq!(names[source], "SearchViewController:129 {}");
            assert!(evidence
                .iter()
                .any(|e| matches!(e.kind, EvidenceKind::ReceiverBinding)
                    && line(&e.location) == 130
                    && e.detail.contains("let vc = SearchResultsViewController(")));
            registrations.push(target);
        }
    }
    for (i, edges) in marked.iter().enumerate() {
        println!("E{:02} {:?} {} edges", i + 1, sites[i], edges.len());
        for edge in edges {
            let Record::Execution {
                source,
                target,
                location,
                kind,
                certainty,
                evidence,
                external_implementation,
            } = edge
            else {
                panic!()
            };
            let dest = match target {
                Target::Resolved { node } => names[node].clone(),
                Target::Unresolved { reference, reason } => {
                    format!("{} {reason}", reference.lines().next().unwrap())
                }
            };
            println!(
                "{} @{} {kind:?} -> {dest} {certainty:?} external={external_implementation} {:?}",
                names[source],
                line(location),
                evidence
                    .iter()
                    .map(|e| format!("{:?}@{}", e.kind, line(&e.location)))
                    .collect::<Vec<_>>()
            );
        }
    }
    let node = |key: &str| {
        let found: Vec<_> = names
            .iter()
            .filter_map(|(&id, name)| (name == key).then_some(id))
            .collect();
        assert_eq!(found.len(), 1, "{key}");
        found[0]
    };
    let entry = node("SearchResultsViewController+ResultsList:100 openArticle(for:needsNewTab:)");
    let callback = node("SearchViewController:149 {}");
    let link = node("LinkCoordinator:40 start()");
    let article = node("ArticleCoordinator:208 start()");
    let editor = node("InsertLinkViewController:54 {}");
    let traversal = Traversal::new(&graph);
    assert!(matches!(registrations.as_slice(), [Target::Resolved{node}] if node==callback));
    let contexts: HashMap<_, _> = traversal
        .by_receiver(entry)
        .map(|(loc, scenario)| ((loc.file.as_str(), line(loc)), scenario))
        .collect();
    assert_eq!(contexts.len(), 2);
    let search = &contexts[&("Wikipedia/Code/SearchViewController.swift", 130)];
    let other = &contexts[&("Wikipedia/Code/InsertLinkViewController.swift", 47)];
    assert!(other.nodes.contains(&editor) && !other.nodes.contains(&callback));
    assert!(!search.nodes.contains(&editor));
    // The project tree opens an unfiltered scenario, including the editor callback.
    let canvas = traversal.from_node(entry).unwrap();
    assert!(canvas.nodes.contains(&editor));
    let path = search.main_path();
    for (i, from, to, binding) in [
        (4, entry, callback, 130),
        (5, callback, link, 156),
        (6, link, article, 48),
    ] {
        let at = sites[i].1;
        let found: Vec<_> = path
            .iter()
            .filter(|step| step.source == from && line(step.location) == at)
            .collect();
        assert_eq!(found.len(), 1, "E0{}", i + 1);
        let step = found[0];
        assert_eq!(step.preferred.len(), 1);
        assert!(step.alternatives.is_empty());
        let edge = step.preferred[0].edge;
        assert!(canvas.edges.iter().any(|e| std::ptr::eq(*e, edge)));
        assert!(marked[i].iter().any(|e| std::ptr::eq(*e, edge)));
        let Record::Execution {
            target: Target::Resolved { node },
            kind,
            evidence,
            certainty,
            external_implementation: false,
            ..
        } = edge
        else {
            panic!()
        };
        assert_eq!(node, to);
        assert!(evidence.iter().any(
            |e| matches!(e.kind, EvidenceKind::ReceiverBinding) && line(&e.location) == binding
        ));
        let index = evidence
            .iter()
            .find(|e| matches!(e.kind, EvidenceKind::Index))
            .unwrap();
        assert_eq!(line(&index.location), at);
        let conditions = &step.conditions;
        match i {
            4 => {
                assert!(matches!(kind, TransitionKind::InvokeCallback));
                assert_eq!(*certainty, Certainty::Possible);
                assert!(conditions
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::IfFalse) && line(&e.location) == 101));
                assert!(conditions
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::CallbackBinding)
                        && line(&e.location) == 149
                        && e.detail.contains("vc.articleTappedAction")
                        && e.detail
                            .contains(index.detail.strip_prefix("property USR ").unwrap())));
            }
            5 => {
                assert!(conditions.iter().any(
                    |e| matches!(e.kind, EvidenceKind::GuardPassed) && line(&e.location) == 150
                ));
                assert!(conditions
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::IfFalse)
                        && line(&e.location) == 152
                        && e.detail.contains("customAction")));
            }
            _ => {
                assert!(conditions
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::SwitchCase)
                        && e.detail == "case .article:"))
            }
        }
        if i != 4 {
            assert!(matches!(kind, TransitionKind::Call));
            assert_eq!(*certainty, Certainty::Established);
            let Record::Node { identity, .. } = store.node(snapshot, to).unwrap().unwrap().payload
            else {
                panic!()
            };
            assert_eq!(index.detail, format!("call USR {identity}"));
        }
        let stored = store
            .edges(snapshot, from, Direction::Outgoing)
            .unwrap()
            .into_iter()
            .find(|r| {
                matches!(&r.record.payload, Record::Execution {
                target: Target::Resolved { node }, location, ..
            } if node == to && location == step.location)
            })
            .unwrap();
        println!("Canvas E0{} edge {}", i + 1, stored.id);
        let (actual, code) = store.call_line(snapshot, stored.id).unwrap();
        assert_eq!(actual, at);
        println!(
            "E0{} {}:{} {} [{}]",
            i + 1,
            step.location.file,
            actual,
            code.trim(),
            index.detail
        );
    }
}
