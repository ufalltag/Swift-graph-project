//
//  native-12-7.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
// macOS only. Pass the ControlFlow database produced by task 10.5.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, realpathSync, symlinkSync, unlinkSync, rmdirSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { checkDemo, checkProof } from "./projects-12-7.mjs";

assert.equal(process.platform,"darwin");
const database = realpathSync(process.argv[2]);
assert.equal(database.split("/").pop(),"events.sqlite");
const expected = await checkDemo();
const root = fileURLToPath(new URL("../",import.meta.url));
const cwd = join(root,"src-tauri");
const identifier = "dev.ufalltag.swiftgraph.test-" + randomUUID().toLowerCase();
const profile = join(homedir(),"Library/Application Support",identifier);
const link = join(profile,"graph.sqlite");
const bundle = await build({absWorkingDir:root, bundle:true, write:false, stdin:{resolveDir:root, contents:`
  import { getIdentifier } from "@tauri-apps/api/app";
  import { nativeProjects } from "./src/services/projects";
  import { readTransition } from "./src/domain/readTransition";
  async function check() {
    if (await getIdentifier() !== "${identifier}") throw Error("Unexpected application identifier");
    const result = await readTransition(nativeProjects,{local:true,snapshot:1},"n53",186);
    document.querySelector("pre").textContent = JSON.stringify(result.proof.source);
    return {result};
  }
  check().catch(error=>({error:String(error)})).then(body=>
    fetch("/${identifier}", {method:"POST",body:JSON.stringify(body)}));
`}});

const {promise,resolve,reject} = Promise.withResolvers();
const server = createServer((req,res)=>{
  if (req.method==="GET" && req.url==="/") {
    res.setHeader("Content-Type","text/html; charset=utf-8");
    res.end('<!doctype html><meta charset="utf-8"><h1>ControlFlow · № 186</h1><pre>Читаем снимок…</pre><script src="/test.js"></script>');
  } else if (req.url==="/test.js") {
    res.setHeader("Content-Type","text/javascript");
    res.end(bundle.outputFiles[0].contents);
  } else if (req.method==="POST" && req.url==="/"+identifier) {
    let json = "";
    req.on("data",chunk=>{json+=chunk;});
    req.on("end",()=>{res.end(); resolve(json);});
  } else {res.writeHead(404).end();}
});
await new Promise(done=>server.listen(0,"127.0.0.1",done));
const devUrl = "http://127.0.0.1:"+server.address().port;
const args = ["build","--offline","--locked","--bin","swift-graph"];
let child, timer;
try {
  const env = {...process.env,TAURI_CONFIG:JSON.stringify({identifier,build:{devUrl}})};
  execFileSync("cargo",args,{cwd,env,stdio:"inherit"});
  mkdirSync(profile);
  symlinkSync(database,link);
  try {
    child = spawn(join(cwd,"target/debug/swift-graph"),[],{cwd,env,stdio:"inherit"});
    child.on("error",reject);
    child.on("exit",code=>reject(Error("Tauri exited: "+code)));
    timer = setTimeout(()=>reject(Error("No result from Tauri")),20000);
    const {result,error} = JSON.parse(await promise);
    if (error) throw Error(error);
    assert.deepEqual(checkProof(result),expected);
    console.log("Tauri: identical transition, certainty, revision, line and Swift text");
  } finally {
    clearTimeout(timer);
    child?.kill();
    unlinkSync(link);
    rmdirSync(profile);
  }
} finally {
  server.close();
  execFileSync("cargo",args,{cwd,stdio:"inherit"});
}
