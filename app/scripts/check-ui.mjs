//
//  check-ui.mjs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

import { readFileSync, readdirSync } from "node:fs";
import { posix as path } from "node:path";
import { fileURLToPath } from "node:url";
import { color } from "d3-color";
import postcss from "postcss";
import ts from "typescript";

const layers = {
  domain: [], "design-system": [], services: ["domain"], demo: ["domain"],
  features: ["domain", "design-system"],
  app: ["domain", "design-system", "features", "services", "demo"],
  dev: ["app", "domain", "features", "design-system", "demo"],
};
const legacy = new Set([
  "Chat.tsx", "Graph.tsx", "Inspector.tsx", "Logic.tsx", "Navigator.tsx",
  "Network.tsx", "ProjectTree.tsx", "Usage.tsx", "Workspace.tsx", "main.tsx",
  "tokenUsage.ts", "legacy/style.css", "legacy/navigator.css", "legacy/workspace.css",
]);

function allowed(file, spec) {
  const [layer, feature] = file.split("/");
  if (!spec.startsWith(".") && !spec.startsWith("/src/")) {
    if (/^@tauri-apps\//.test(spec)) return layer === "services";
    if (/^(@xyflow\/|d3-)/.test(spec)) return layer === "features" && feature === "graph";
    return /^(react|react-dom)(\/|$)/.test(spec) &&
      ["app", "features", "dev", "design-system"].includes(layer);
  }
  const target = spec.startsWith("/src/") ? path.normalize(spec.slice(5)) :
    path.join(path.dirname(file), spec);
  if (layer === "dev" && target === "../../docs/concept/icons.js") return true;
  const [other, sibling] = target.split("/");
  if (file === "dev/Samples.tsx" && other !== "design-system" && target !== "dev/Samples.module.css") return false;
  if (layer === other) return layer !== "features" || sibling === feature;
  return layers[layer]?.includes(other);
}

const spacing = /^(?:(?:grid-)?(?:row-|column-)?gap$|(?:padding|margin)(?:-|$))/;
const spaceToken = /^--(?:space-(?:[1-6]|8|10|12)|(?:content|group|section)-gap|(?:page|panel|control|segment)-inset|focus-width|indent|dot)$/;
function validSpacing(value) {
  const rest = value.replace(/var\(\s*([\w-]+)\s*\)/g,
    (match, name) => spaceToken.test(name) ? " " : match);
  return !rest.replace(/\b(?:calc|min|max|clamp)\(|\b(?:auto|0)\b|[\s()+-]/g, "");
}

function literalColor(value) {
  const cleaned = value.replace(/url\([^)]*\)|--[\w-]+/gi, "");
  return /#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|(?:ok)?l(?:ab|ch)|color)\(/i.test(cleaned) ||
    cleaned.match(/[a-z-]+/gi)?.some(word => word.toLowerCase() !== "transparent" && color(word));
}

export function check(file, source) {
  const errors = [];
  const fail = (line, rule, detail) => errors.push(file + ":" + line + " [" + rule + "] " + detail);
  if (!Object.hasOwn(layers, file.split("/")[0])) fail(1, "layer", "Unknown UI layer");
  const dependency = (line, spec) => {
    if (!spec || !allowed(file, spec.split(/[?#]/)[0])) fail(line, "import", spec || "dynamic");
  };
  function style(line, prop, value) {
    if (literalColor(value)) fail(line, "color", prop + ": " + value);
    const tokenOverride = spaceToken.test(prop) && !file.startsWith("design-system/tokens/");
    if ((spacing.test(prop) || tokenOverride) && !validSpacing(value)) fail(line, "spacing", prop + ": " + value);
  }

  if (file.endsWith(".css")) {
    if (!file.endsWith(".module.css") && !/^design-system\/tokens\/(base|roles|components|index)\.css$/.test(file))
      fail(1, "global", "Use CSS Modules");
    const root = postcss.parse(source, { from: file });
    root.walkAtRules("import", rule => {
      const match = /^(?:url\(\s*)?["']?([^"')\s]+)/.exec(rule.params);
      const spec = match?.[1];
      dependency(rule.source.start.line, spec && /^[\w-]/.test(spec) ? "./" + spec : spec);
    });
    root.walkDecls(decl => {
      if (file === "design-system/tokens/base.css" && decl.prop.startsWith("--")) return;
      style(decl.source.start.line, decl.prop, decl.value);
    });
    return errors;
  }

  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  function visit(node) {
    const line = () => tree.getLineAndCharacterOfPosition(node.getStart()).line + 1;
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node) && node.moduleSpecifier)
      dependency(line(), node.moduleSpecifier.text);
    if (ts.isImportTypeNode(node)) dependency(line(), node.argument.literal?.text);
    if (ts.isExternalModuleReference(node)) dependency(line(), node.expression.text);
    if (ts.isCallExpression(node) && (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
        ts.isIdentifier(node.expression) && node.expression.text === "require"))
      dependency(line(), node.arguments[0] && ts.isStringLiteralLike(node.arguments[0]) ? node.arguments[0].text : undefined);
    if (ts.isPropertyAssignment(node) || ts.isJsxAttribute(node)) {
      const prop = node.name.text?.replace(/[A-Z]/g, c => "-" + c.toLowerCase());
      const init = node.initializer;
      const value = init && ts.isJsxExpression(init) ? init.expression : init;
      const gapPreset = ts.isJsxAttribute(node) && prop === "gap" &&
        /^(content|group|section)$/.test(value?.text);
      if (!gapPreset && prop && value && (spacing.test(prop) || /^(color|fill|stroke|background|border|outline|box-shadow)(-|$)/.test(prop)))
        style(line(), prop, value.text ?? value.getText());
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
  return errors;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const src = new URL("../src/", import.meta.url);
  const files = readdirSync(src, { recursive: true }).filter(file =>
    /\.(?:[cm]?[jt]sx?|css)$/.test(file) && !legacy.has(file));
  const errors = files.flatMap(file => check(file, readFileSync(new URL(file, src), "utf8")));
  for (const error of errors) console.error(error);
  console.log(files.length + " files, " + errors.length + " violations");
  if (errors.length) process.exitCode = 1;
}
