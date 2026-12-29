//
//  services.test.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";
import test, { afterEach } from "node:test";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { desktop } from "../src/services/desktop.ts";
import { nativeProjects } from "../src/services/projects.ts";

globalThis.window = {crypto:globalThis.crypto};
afterEach(clearMocks);

test("the navigator owns its resource, including node chat, and closes it once",async()=>{
  const calls = [];
  mockIPC((command,args)=>{
    calls.push([command,args]);
    if (command==="open_navigator") return {rid:77,snapshot:2};
    if (command==="ask_codex") args.stream.onmessage({delta:"ответ"});
  });
  const reader = await nativeProjects.openProject({local:false,snapshot:2});
  assert.equal("rid" in reader,false);
  const updates = [];
  await reader.askCodex("вопрос",message=>updates.push(message));
  assert.deepEqual(updates,[{delta:"ответ"}]);
  await Promise.all([reader.close(),reader.close()]);
  await assert.rejects(reader.inspectEdge(186),/закрыт/);
  assert.deepEqual(calls.map(([cmd,args])=>[cmd,args.rid]),[
    ["open_navigator",undefined],["ask_codex",77],["plugin:resources|close",77],
  ]);
});

test("analysis streams progress until completion and propagates errors",async()=>{
  let send;
  const stages = [];
  mockIPC((command,args)=>{
    assert.equal(command,"analyze_project");
    assert.equal(args.folder,"Example");
    assert.equal(args.codex,false);
    send = args.progress.onmessage;
    send("чтение");
    throw Error("нет проекта");
  });
  await assert.rejects(desktop.analyze("Example",false,stage=>stages.push(stage)),/нет проекта/);
  send("опоздавшее сообщение");
  assert.deepEqual(stages,["чтение"]);
});

test("workspace changes are saved in order, even after a failed write", async () => {
  const { startup } = await import("../src/services/startup.ts");
  const calls = [];
  const first = Promise.withResolvers();
  mockIPC(async (command, args) => {
    assert.equal(command, "remember_workspace");
    calls.push(args);
    if (args.snapshot === 2) await first.promise;
  });
  const a = startup.remember({local:true, snapshot:2});
  const b = startup.remember(null);
  await new Promise(done => setImmediate(done));
  assert.deepEqual(calls, [{local:true, snapshot:2}]);
  first.reject(Error("write failed"));
  await assert.rejects(a, /write failed/);
  await b;
  assert.deepEqual(calls, [{local:true, snapshot:2}, {}]);
});
