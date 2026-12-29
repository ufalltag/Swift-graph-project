//
//  startup-native.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

// macOS. Pass the ControlFlow database from 10.5, as in native-12-7.mjs.
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { copyFileSync, writeFileSync, mkdirSync, readFileSync, realpathSync, rmdirSync, unlinkSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";

assert.equal(process.platform, "darwin");
const source = realpathSync(process.argv[2]);
const original = readFileSync(source);
const identifier = "dev.ufalltag.swiftgraph.start-" + randomUUID().toLowerCase();
const profile = join(homedir(), "Library/Application Support", identifier);
const folder = join(profile, "Sample");
const projects = [join(profile, "A", "Library"), join(profile, "B", "Library")];
const database = join(profile, "graph.sqlite");
const dist = new URL("../dist/", import.meta.url);
const html = readFileSync(new URL("index.html", dist), "utf8");
let run;

async function check(stage, folder, projects) {
  const invoke = window.__TAURI_INTERNALS__.invoke;
  async function wait(read) {
    for (let i = 0; i < 120; i++) {
      if (read()) return;
      await new Promise(done => setTimeout(done, 40));
    }
    throw Error(stage + " " + read.toString() + " " + document.querySelector(".mode-switch")?.outerHTML + " " + document.body.innerText.slice(0,800));
  }
  const has = text => document.body?.innerText.includes(text);
  if (stage === 0) {
    await wait(() => has("Пример проекта"));
    await invoke("remember_workspace", {folder});
  } else if (stage === 1) {
    await wait(() => has(folder));
  } else if (stage === 2 || stage === 4) {
    await wait(() => has(stage === 2 ? "Папка проекта удалена" : "База снимков недоступна") && has("Выбрать проект"));
    await invoke("remember_workspace", stage === 2 ? {local:true, snapshot:1} : {});
  } else if (stage === 3 || stage === 6) {
    const rows = () => [...document.querySelectorAll(".hits button strong")].map(el => el.textContent);
    const history = () => document.querySelector('button[aria-label="История анализа"]');
    const change = async number => {
      history().click();
      const panel = document.querySelector("dialog[open]");
      const item = [...panel.querySelectorAll("button")].find(el => el.innerText.includes("Анализ " + number));
      if (!item) throw Error(panel.innerText);
      const old = document.querySelector(".hits");
      item.click();
      await wait(() => !old.isConnected && rows().length === 5);
      const saved = await invoke("recent_workspaces");
      if (saved.snapshot !== number || saved.local !== (stage === 3)) throw Error(JSON.stringify(saved));
    };
    await wait(() => rows().length === 5);
    const first = rows();
    await change(2);
    if (JSON.stringify(first) !== JSON.stringify(rows())) throw Error("Different ControlFlow events");
    const entry = () => [...document.querySelectorAll(".hits button")].find(el => el.innerText.includes("Выбор строки"));
    entry().click();
    await wait(() => document.querySelector(".canvas-bar.footer span") && document.querySelector(".mode-switch button:disabled"));
    const technical = document.querySelector(".canvas-bar.footer span").innerText;
    document.querySelector('[aria-label="Закрыть граф"]').click();
    await change(1);
    if (JSON.stringify(first) !== JSON.stringify(rows())) throw Error("Wrong return");
    if (stage === 3) return {stage, title:[first,technical,"local copy"]};
    entry().click();
    await wait(() => document.querySelector('.mode-switch button[aria-pressed=true]')?.innerText === "Логика");
    return {stage, title:[first,technical,"Логика"]};
  } else {
    const [a, b] = projects;
    const turn = Number(sessionStorage.getItem("switch") ?? 0);
    if (turn === 0 || turn === 3) await wait(() => has("Пример проекта"));
    if (turn === 0) {
      for (const path of projects) await invoke("remember_workspace", {folder:path});
    }
    if (turn === 1 || turn === 2) {
      await wait(() => has(turn === 1 ? a : b));
      if (has(turn === 1 ? b : a)) throw Error("Previous project still visible");
    }
    document.querySelector('[aria-haspopup="dialog"]').click();
    await wait(() => has(a) && has(b));
    const list = await invoke("recent_workspaces");
    const order = list.recent.slice(0, 2).map(item => item.path);
    if (order.join() !== (turn === 1 ? [a,b] : [b,a]).join()) throw Error("Incorrect order");
    if (turn < 3) {
      const target = [a,b,"Пример проекта"][turn];
      sessionStorage.setItem("switch", String(turn + 1));
      const button = [...document.querySelectorAll("dialog button")].find(el => el.innerText.includes(target));
      button.click();
      await wait(() => false); // A successful switch replaces this document.
    }
    if (list.kind !== "example") throw Error("Example was not persisted");
    console.log("Projects A, B and example restored");
  }
  return {stage, title:document.querySelector("h1")?.textContent};
}

let stage = 0;
const server = createServer((req,res) => {
  if (req.url === "/" || req.url === "/index.html") {
    res.setHeader("Content-Type","text/html; charset=utf-8");
    res.setHeader("Cache-Control", "no-store");
    res.end(html.replace("<head>", '<head><script src="/check.js"></script>'));
  } else if (req.url === "/check.js") {
    res.setHeader("Content-Type","text/javascript");
    res.setHeader("Cache-Control", "no-store");
    res.end('(' + check.toString() + ')(' + stage + ',' + JSON.stringify(folder) + ',' + JSON.stringify(projects) + ')' +
      '.catch(e=>({error:String(e)})).then(data=>fetch("/done",{method:"POST",body:JSON.stringify(data)}))');
  } else if (/^\/assets\/[\w.-]+\.(js|css)$/.test(req.url)) {
    res.setHeader("Content-Type",req.url.endsWith(".js") ? "text/javascript" : "text/css");
    res.end(readFileSync(new URL(req.url.slice(1), dist)));
  } else if (req.method === "POST" && req.url === "/done") {
    let body = "";
    req.on("data", chunk => { body += chunk; });
    req.on("end", () => {
      try {
        const result = JSON.parse(body);
        if (result.error) throw Error(result.error);
        assert.equal(result.stage, stage);
        console.log(stage, result.title);
        if (stage === 3) assert.ok(readFileSync(database).equals(original));
        if (stage === 6) assert.ok(readFileSync(source).equals(original));
        res.end();
        run.resolve();
      } catch (e) { res.end(); run.reject(e); }
    });
  } else res.writeHead(404).end();
});
const cwd = new URL("../src-tauri/", import.meta.url);
const build = env => execFileSync("cargo", ["build","--offline","--locked","--bin","swift-graph"],
  {cwd, env, stdio:"inherit"});
mkdirSync(profile);
try {
  mkdirSync(folder);
  for (const project of projects) mkdirSync(project, {recursive:true});
  copyFileSync(source, database);
  await new Promise(done => server.listen(0, "127.0.0.1", done));
  const devUrl = "http://127.0.0.1:" + server.address().port;
  build({...process.env, TAURI_CONFIG: JSON.stringify({identifier, build:{devUrl}})});
  for (stage = 0; stage < 7; stage++) {
    if (stage === 6) {
      // Explanations are bound to the canonical path of the original database.
      const db = new DatabaseSync(source, {readOnly:true});
      const {root} = db.prepare("SELECT root FROM snapshots WHERE id = 1").get();
      db.close();
      writeFileSync(join(profile,"workspace-v1.json"), JSON.stringify({
        kind:"snapshot", local:false, path:source, snapshot:1, root,
      }));
    }
    run = Promise.withResolvers();
    const child = spawn("target/debug/swift-graph", [], {cwd, stdio:"inherit"});
    child.on("error", run.reject);
    const exited = new Promise(done => child.once("close", code => {
      run.reject(Error("Tauri exited " + code));
      done();
    }));
    const timer = setTimeout(() => run.reject(Error("No result at stage " + stage)), 15000);
    try {
      await run.promise;
    } finally {
      clearTimeout(timer);
      child.kill();
      await exited;
    }
    if (stage === 1) rmdirSync(folder);
    if (stage === 3) unlinkSync(database);
  }
} finally {
  server.close();
  for (const project of projects) { rmdirSync(project); rmdirSync(join(project, "..")); }
  for (const path of [database, join(profile, "workspace-v1.json"), folder, profile]) {
    try { (path === folder || path === profile ? rmdirSync : unlinkSync)(path); }
    catch (e) { if (e.code !== "ENOENT") throw e; }
  }
  build(process.env);
}
