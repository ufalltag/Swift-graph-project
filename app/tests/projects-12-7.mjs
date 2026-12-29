//
//  projects-12-7.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";
import { demoProjects } from "../src/demo/projects.ts";
import { readTransition } from "../src/domain/readTransition.ts";

export function checkProof(result) {
  const { project, snapshot, entry, step, transition, status, link, proof } = result;
  assert.equal(project.split("/").pop(),"ControlFlow");
  assert.deepEqual([snapshot,entry,step.id,transition.from,transition.to,transition.edge],
    [1,"n53","n53","n53","n84",186]);
  assert.deepEqual([link.id,link.source,link.target.node,status.target,status.path],
    [186,"n30","n84","established","possible"]);
  assert.equal(proof.location.file,"Sources/ExamplesViewController.swift");
  const source = readFileSync(new URL("../../fixtures/ControlFlow/Sources/ExamplesViewController.swift",import.meta.url));
  const code = source.subarray(proof.location.start_byte,proof.location.end_byte).toString();
  assert.deepEqual(proof.source,{ line:122, text:code });
  assert.equal(code,"protocols.dynamic(useRemote: choice.isOn, trace: trace)");
  assert.ok(proof.evidence.some(item=>item.kind==="syntax" && item.detail===code));
  return [snapshot,entry,step.id,transition.condition,link.id,link.source,link.target.node,
    status.target,status.path,proof.location.revision,proof.source.line,code];
}

export async function checkDemo() {
  const choice = { local:true, snapshot:1 };
  const expected = checkProof(await readTransition(demoProjects,choice,"n53",186));
  const project = await demoProjects.openProject(choice);
  await assert.rejects(project.inspectEdge(999),/снимок/);
  await project.close();
  await project.close();
  await assert.rejects(project.savedActions("n53"),/закрыт/);
  await assert.rejects(demoProjects.openProject({...choice,local:false}));
  let closed = 0;
  const broken = { openProject:async () => ({ ...await demoProjects.openProject(choice),
    close:async () => { closed++; } }) };
  await assert.rejects(readTransition(broken,choice,"n53",999),/Переход/);
  assert.equal(closed,1);
  console.log("demo",expected);
  return expected;
}

if (process.argv[1]===fileURLToPath(import.meta.url)) {
  await checkDemo();
  const server = await createServer({root:fileURLToPath(new URL("../",import.meta.url)),
    server:{host:"127.0.0.1",port:0}});
  const browser = await chromium.launch({channel:"chrome",headless:false});
  try {
    await server.listen();
    const origin = server.resolvedUrls.local[0];
    const page = await browser.newPage({viewport:{width:980,height:580}});
    const errors = [];
    page.on("pageerror",e=>errors.push(e.message));
    await page.route("**/*",route=>{
      const url = route.request().url();
      if (!url.startsWith(origin) || /\/services\/|tauri-apps/.test(url)) {
        errors.push(url);
        return route.abort();
      }
      return route.continue();
    });
    await page.goto(origin+"shell.html?proof");
    await page.getByRole("button",{name:"ControlFlow"}).click();
    await page.getByText("Строка 122").waitFor({timeout:4000});
    assert.equal(await page.locator("pre").innerText(),"protocols.dynamic(useRemote: choice.isOn, trace: trace)");
    assert.deepEqual(errors,[]);
    console.log("Chrome: offline preview OK");
  } finally { await browser.close(); await server.close(); }
}
