//
//  retry.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

use super::*;
use crate::{
    codex::Server,
    graph::read_json_lines,
    store::{revision, Store},
};
use std::{fs, os::unix::fs::PermissionsExt};

pub(in crate::codex) fn fixture() -> (tempfile::TempDir, Store, i64) {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("codex");
    fs::write(&cli, r#"#!/usr/bin/env python3
import sys,json,pathlib
mode=pathlib.Path(__file__).with_name("mode")
def emit(**data):
    print(json.dumps(data),flush=True)
attempt=0
for line in sys.stdin:
    r=json.loads(line)
    m=r['method']
    if m=='initialized': continue
    p=r['params']
    result={}
    fault=mode.read_text() if mode.exists() else None
    if m=='initialize': result=dict(userAgent='swift_graph/0.177.3')
    elif m=='account/read': result=dict(account=None if fault=='signed-out' else dict(type='chatgpt'))
    elif m=='config/read': result=dict(config={})
    elif m=='thread/start':
        name=p['permissions']
        tools=p['config']['mcp_servers'][name]['enabled_tools']
        result=dict(thread=dict(id=name,ephemeral=True),model=p['model'],modelProvider='openai',
            cwd=p['cwd'],runtimeWorkspaceRoots=[],instructionSources=[],approvalPolicy='never',
            activePermissionProfile=dict(id=name),sandbox=dict(type='readOnly',networkAccess=False))
    elif m=='mcpServerStatus/list':
        result=dict(data=[dict(name=name,serverInfo=dict(name='swift-graph'),runtimeStatus='connected',
            tools={k:{} for k in tools},resources=[],resourceTemplates=[])])
    elif m=='turn/start':
        if fault is not None:
            emit(id=r['id'],result=dict(turn=dict(id='test')))
            if fault=='crash': sys.exit(1)
            turn=dict(id='test',status='completed')
            if fault=='chat':
                emit(method='thread/tokenUsage/updated',params=dict(threadId=name,turnId='test',
                    tokenUsage=dict(total=dict(inputTokens=11,outputTokens=7))))
                emit(method='item/completed',params=dict(threadId=name,turnId='test',
                    item=dict(type='agentMessage',text='recovered')))
            elif fault=='unauthorized':
                turn.update(status='failed',error=dict(codexErrorInfo='unauthorized'))
            elif fault=='ok':
                answer=dict(title='Тест',summary='Проверка',citations=[0])
                emit(method='item/completed',params=dict(threadId=name,turnId='test',
                    item=dict(type='agentMessage',text=json.dumps(answer))))
            else:
                turn.update(status='failed',error=dict(codexErrorInfo=
                    'usageLimitExceeded' if fault=='limit' else dict(responseStreamDisconnected={})))
            emit(method='turn/completed',params=dict(threadId=name,turn=turn))
            continue
        attempt+=1
        assert attempt<=4
        assert ('"event":"cancel"' in p['input'][0]['text']) == (attempt==2)
        turn=dict(id=str(attempt),status='completed')
        emit(id=r['id'],result=dict(turn=dict(id=turn['id'])))
        if attempt==1:
            turn.update(status='failed',error=dict(codexErrorInfo=dict(httpConnectionFailed=dict(httpStatusCode=503))))
        else:
            answer=dict(title='Отмена' if attempt==2 else 'Запуск',summary='Описание',citations=[99 if attempt==3 else 0])
            emit(method='item/completed',params=dict(threadId=name,turnId=turn['id'],
                item=dict(type='agentMessage',text=json.dumps(answer))))
        emit(method='turn/completed',params=dict(threadId=name,turn=turn))
        continue
    else: assert m=='thread/unsubscribe'
    emit(id=r['id'],result=result)
"#).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    let source = "func start() { /**/ finish() }\nfunc cancel() {}";
    fs::write(dir.path().join("Example.swift"), source).unwrap();
    let hash = revision(source.as_bytes());
    let rows = include_str!("../../../../../fixtures/graph/example.jsonl")
        .replacen(r#""kind": "method""#, r#""kind": "event""#, 1)
        .replace("fixture-v1", &hash);
    let leaf = json!({"version":1,"payload":{
        "record":"node","id":"cancel","module":"Example","identity":"syntax:cancel",
        "name":"cancel","kind":"event","declaration":{
            "file":"Example.swift","revision":hash,
            "start_byte":source.find("func cancel").unwrap(),"end_byte":source.len()
        }
    }});
    let graph = read_json_lines(format!("{}\n{leaf}", rows.trim_end()).as_bytes()).unwrap();
    let db = dir.path().join("graph.sqlite");
    let mut store = Store::open(&db).unwrap();
    let id = store.save(dir.path(), &graph).unwrap();
    (dir, store, id)
}

// Exercise stdio and the actual description writer without an account or network.
#[tokio::test]
async fn failed_turn_and_bad_citation_retry_only_the_missing_event() {
    let (dir, store, id) = fixture();
    let graph = store.graph(id).unwrap();
    let cli = dir.path().join("codex");
    let db = dir.path().join("graph.sqlite");
    let server = Server::default();
    let client = server.start(&cli, Duration::from_secs(5)).await.unwrap();
    let mut events = Vec::new();
    for expected in [(1, 0, 1), (0, 1, 1), (1, 1, 0), (0, 2, 0)] {
        let report = describe_snapshot(&client, &cli, &db, id, |v| events.push(v))
            .await
            .unwrap();
        println!("{report:?}");
        assert_eq!(
            (report.created, report.skipped, report.failures.len()),
            expected
        );
        if expected == (1, 0, 1) {
            assert_eq!(report.failures[0].1, limits::NETWORK);
        }
        assert!(report.failures.iter().all(|(entry, _)| entry.0 == "start"));
        assert_eq!(
            store.graph(id).unwrap().records().len(),
            graph.records().len()
        );
        assert_eq!(
            store.descriptions(id).unwrap().len(),
            expected.0 + expected.1
        );
    }
    assert_eq!(events.iter().filter(|v| v["status"] == "failed").count(), 1);
    server.shutdown().await.unwrap();
}

#[tokio::test]
async fn codex_failures_recover_on_the_same_snapshot() {
    for (fault, expected) in [
        ("signed-out", limits::AUTH),
        ("limit", limits::LIMIT),
        ("network", limits::NETWORK),
        ("crash", limits::STOPPED),
    ] {
        let (dir, store, id) = fixture();
        let cli = dir.path().join("codex");
        let db = dir.path().join("graph.sqlite");
        let mode = dir.path().join("mode");
        fs::write(&mode, fault).unwrap();
        let server = Server::default();
        let client = server.start(&cli, Duration::from_secs(5)).await.unwrap();
        let message = match describe_snapshot(&client, &cli, &db, id, |_| {}).await {
            Err(error) => error.to_string(),
            Ok(report) => report.failures[0].1.clone(),
        };
        assert_eq!(message, expected);
        assert!(store.descriptions(id).unwrap().is_empty());
        assert_eq!(store.call_source(id, 5).unwrap(), "finish");
        fs::write(mode, "ok").unwrap();
        let next = server.start(&cli, Duration::from_secs(5)).await.unwrap();
        let recovered = describe_snapshot(&next, &cli, &db, id, |_| {})
            .await
            .unwrap();
        println!("{fault} → {message} → {recovered:?}");
        assert_eq!(recovered.created, 2);
        assert!(recovered.failures.is_empty());
        server.shutdown().await.unwrap();
    }
}
