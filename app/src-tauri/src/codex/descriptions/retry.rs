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

// Exercise stdio and the actual description writer without an account or network.
#[tokio::test]
async fn failed_turn_and_bad_citation_retry_only_the_missing_event() {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("codex");
    fs::write(&cli, r#"#!/usr/bin/env python3
import sys,json
def emit(**data):
    print(json.dumps(data),flush=True)
attempt=0
for line in sys.stdin:
    r=json.loads(line)
    m=r['method']
    if m=='initialized': continue
    p=r['params']
    result={}
    if m=='initialize': result=dict(userAgent='swift_graph/0.177.3')
    elif m=='account/read': result=dict(account=dict(type='chatgpt'))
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
    assert_eq!(
        events[0]["error"]["httpConnectionFailed"]["httpStatusCode"],
        503
    );
    server.shutdown().await.unwrap();
}
