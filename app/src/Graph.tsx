//
//  Graph.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

import { useMemo } from "react";
import { Network, type NetworkProps, type Connection, type Vertex } from "./Network";
export type { Camera } from "./Network";

export const kinds = {
  call: "Вызов", register_callback: "Регистрация", invoke_callback: "Обработчик",
  async_start: "Асинхронно", event_delivery: "Событие", publish_event: "Публикация",
  loop_enter: "Вход в цикл", loop_iteration: "Итерация", loop_back: "Повтор",
};
export const certainty = { established: "Установлен", possible: "Возможен", unresolved: "Цель неизвестна" };
export const symbols = {
  module: "Модуль", folder: "Папка", file: "Файл", type: "Тип", method: "Метод",
  protocol: "Протокол", extension: "Расширение", event: "Событие", closure: "Замыкание",
  external_operation: "Внешний API", loop_header: "Цикл", loop_body: "Тело цикла",
};
export type SymbolInfo = {
  id: string; name: string; kind: keyof typeof symbols; module: string; parent?: string; file?: string;
  api?: { summary: string; sdk: string; path: string; line: number };
};
export type Link = {
  id: number; source: string;
  target: { kind: "resolved"; node: string } | { kind: "unresolved"; reference: string; reason: string };
  kind: keyof typeof kinds; certainty: keyof typeof certainty; external: boolean; preferred?: string;
};
export type Names = Map<string, SymbolInfo>;
export function fullName(info: SymbolInfo, names: Names) {
  const parent = info.parent && names.get(info.parent);
  return info.kind === "method" && parent && ["type", "extension", "protocol"].includes(parent.kind)
    ? parent.name + "." + info.name : info.name;
}
export function targetName(link: Link, names: Names) {
  return link.target.kind === "resolved" ? fullName(names.get(link.target.node)!, names) : link.target.reference;
}

type GraphProps = Pick<NetworkProps, "camera" | "restore" | "root" | "positions"> & {
  links: Link[]; names: Names; selected?: number; node?: string;
  inspect: (link: Link) => void; focus: (id: string) => void;
};

export function Graph({ links, names, node, selected, inspect, focus, ...props }: GraphProps) {
  const { vertices, connections } = useMemo(() => {
    const vertices = new Map<string, Vertex>();
    function add(id: string) {
      const info = names.get(id)!;
      const caption = info.kind === "closure" ? symbols.closure : info.name.replace(/\(.*/, "()");
      vertices.set(id, { id, title: fullName(info, names), caption, kind: info.kind });
    }
    add(props.root);
    const connections: Connection[] = links.map(link => {
      add(link.source);
      const target = link.target.kind === "resolved" ? link.target.node : "unknown:" + link.id;
      if (link.target.kind === "resolved") add(target);
      else vertices.set(target, { id: target, kind: "unknown", title: link.target.reference, edge: link.id });
      return { id: link.id, source: link.source, target, status: link.certainty,
        label: kinds[link.kind] + " · " + certainty[link.certainty],
        description: kinds[link.kind] + " · " + certainty[link.certainty] + " · № " + link.id + " → " + targetName(link, names) };
    });
    return { vertices: [...vertices.values()], connections };
  }, [links, names, props.root]);
  return <Network {...props} vertices={vertices} connections={connections} selected={node}
    edge={selected} focus={focus} inspect={id => inspect(links.find(link => link.id === id)!)} />;
}
