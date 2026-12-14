//
//  ProjectTree.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useMemo } from "react";
import { symbols, type Names, type SymbolInfo } from "./Graph";

type Branch = { name: string; info?: SymbolInfo; children: Map<string, Branch> };
function group(parent: Branch, key: string, name: string) {
  if (!parent.children.has(key)) parent.children.set(key, { name, children: new Map() });
  return parent.children.get(key)!;
}

function tree(names: Names, labels: Map<string, string>) {
  const root: Branch = { name: "", children: new Map() };
  const nodes = new Map<string, Branch>();
  for (const info of names.values()) nodes.set(info.id, { info, name: info.name, children: new Map() });
  for (const info of names.values()) {
    const branch = nodes.get(info.id)!;
    const owner = info.parent && nodes.get(info.parent);
    if (owner && owner !== branch) {
      owner.children.set(info.id, branch);
      continue;
    }
    let folder = group(root, info.module, labels.get(info.module) ?? info.module);
    if (info.kind === "file") {
      const path = info.name.split("/");
      branch.name = path.pop()!;
      for (const part of path) folder = group(folder, "folder:" + part, part);
    } else if (info.kind === "event") folder = group(folder, "events:", "События");
    else if (info.kind === "external_operation") folder = group(folder, "api:", "Внешние API");
    folder.children.set("node:" + info.id, branch);
  }
  return root;
}

export function ProjectTree({ names, labels, open }: {
  names: Names; labels: Map<string, string>; open: (symbol: SymbolInfo) => void;
}) {
  const root = useMemo(() => tree(names, labels), [names, labels]);
  function render(branch: Branch, depth: number): React.ReactNode {
    return Array.from(branch.children, ([key, child]) => {
      const { info, name } = child;
      const title = info ? symbols[info.kind] + " · " + name : name;
      return child.children.size ? <details key={key} open={depth < 2}>
        <summary title={title}>{name}</summary>
        {info && <button onClick={() => open(info)}>Открыть узел</button>}
        {render(child, depth + 1)}
      </details> : info && <button title={title} key={key} onClick={() => open(info)}>
        <small>{symbols[info.kind]}</small> {name}
      </button>;
    });
  }
  return <div className="tree">{render(root, 0)}</div>;
}
