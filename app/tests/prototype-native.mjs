//
//  prototype-native.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { libraryScenarios } from "../src/demo/library.ts";

const sizes = [[980,580],[1240,760],[1440,900],[1728,1117]];
const cwd = new URL("../src-tauri/", import.meta.url);
const config = JSON.parse(readFileSync(new URL("tauri.prototype.conf.json", cwd)));
const dist = new URL("../dist/", import.meta.url);
const html = readFileSync(new URL("prototype.html", dist), "utf8");

// Runs only in the test window. No automation hooks ship in the release build.
async function exercise(scenarios) {
  async function wait(read, label) {
    for (let i = 0; i < 100; ++i) {
      const result = read();
      if (result) return result;
      await new Promise(done => setTimeout(done, 30));
    }
    throw Error(label);
  }
  const find = selector => document.querySelector(selector);
  async function click(text) {
    const button = await wait(() => [...document.querySelectorAll("button")]
      .find(el => el.textContent.trim() === text && !el.disabled), text);
    button.click();
  }
  const colors = [];
  for (const theme of ["light", "dark"]) {
    document.documentElement.style.colorScheme = theme;
    await wait(() => find("main"), "AppShell");
    colors.push(getComputedStyle(find("main").parentElement).backgroundColor);
    for (const scenario of scenarios) {
      await click(scenario.title);
      await wait(() => find("h1")?.textContent === scenario.title, scenario.title);
      if (scenario.id === "favorites") await click("Показать оба варианта");
      for (const step of scenario.steps) {
        const button = await wait(() => find('[data-focus="' + step.id + '"]'), step.id);
        button.click();
        await wait(() => find("article").textContent.includes(step.detail), step.detail);
        await click("Код шага");
        await wait(() => find("dialog[open] code")?.textContent === step.text, step.text);
        await click("×");
        await wait(() => !find("dialog"), "Close inspector");
      }
      await click("Граф");
      await wait(() => scenario.steps.every(step => step.next.every(edge =>
        find('[data-id="' + step.id + '-' + edge.to + '"] path')?.getTotalLength() > 0)), "Graph edges");
      await click("Шаги");
      await wait(() => find("article h2"), "Return to steps");
    }
  }
  if (colors[0] === colors[1]) throw Error("Theme did not change");
  return { width: innerWidth, height: innerHeight, colors };
}

const { promise, resolve, reject } = Promise.withResolvers();
async function matrix(sizes) {
  const frame = document.createElement("iframe");
  frame.style.border = "none";
  document.body.style.margin = "0";
  document.body.append(frame);
  const results = [];
  for (const [width, height] of sizes) {
    frame.width = width;
    frame.height = height;
    await new Promise(resolve => {
      frame.onload = resolve;
      frame.src = "/prototype.html?size=" + width;
    });
    results.push(await frame.contentWindow.runScenarios());
  }
  return results;
}
const script = '(' + matrix.toString() + ')(' + JSON.stringify(sizes) + ')' +
  '.catch(e=>({error:String(e)})).then(data=>fetch("/result",{method:"POST",body:JSON.stringify(data)}))';
const probe = 'window.runScenarios = () => (' + exercise.toString() + ')(' + JSON.stringify(libraryScenarios) + ')';
const server = createServer((req, res) => {
  if (req.url === "/" || req.url === "/index.html") {
    res.setHeader("Content-Type","text/html; charset=utf-8");
    res.end('<!doctype html><body><script type="module" src="/test.js"></script></body>');
  } else if (req.url.startsWith("/prototype.html?size=")) {
    res.setHeader("Content-Type","text/html; charset=utf-8");
    res.end(html.replace("</body>", '<script src="/probe.js"></script></body>'));
  } else if (req.url === "/test.js" || req.url === "/probe.js") {
    res.setHeader("Content-Type","text/javascript");
    res.end(req.url === "/test.js" ? script : probe);
  } else if (/^\/assets\/[\w.-]+\.(js|css)$/.test(req.url)) {
    res.setHeader("Content-Type",req.url.endsWith(".js") ? "text/javascript" : "text/css");
    res.end(readFileSync(new URL(req.url.slice(1), dist)));
  } else if (req.method === "POST" && req.url === "/result") {
    let body = "";
    req.on("data", chunk => { body += chunk; });
    req.on("end", () => {
      res.end();
      const result = JSON.parse(body);
      if (result.error) return reject(Error(result.error));
      console.log("WKWebView", result);
      resolve(result.map(({ width, height }) => [width, height]));
    });
  } else res.writeHead(404).end();
});
await new Promise(done => server.listen(0, "127.0.0.1", done));
config.build = { devUrl: "http://127.0.0.1:" + server.address().port };
config.identifier += ".test";
config.app.windows[0].url = "index.html";
const build = env => execFileSync("cargo", ["build","--offline","--locked","--bin","swift-graph"],
  { cwd, env, stdio: "inherit" });
let child, timer;
try {
  build({ ...process.env, TAURI_CONFIG: JSON.stringify(config) });
  child = spawn("target/debug/swift-graph", [], {cwd, stdio:"inherit"});
  child.on("error", reject);
  child.on("exit", code => reject(Error("Tauri exited " + code)));
  timer = setTimeout(() => reject(Error("No result from Tauri")), 45000);
  assert.deepEqual(await promise, sizes);
} finally {
  clearTimeout(timer);
  child?.kill();
  server.close();
  build(process.env);
}
