//
//  index.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import type { ComponentPropsWithRef } from "react";
import styles from "./Layout.module.css";

type Box = ComponentPropsWithRef<"div">;
type Group = Box & { gap?: "none" | "content" | "group" | "section" };

export function Stack({ gap = "group", className = "", ...props }: Group) {
  return <div {...props} className={`${styles.stack} ${className}`} data-gap={gap} />;
}

export function Inline({ gap = "content", className = "", ...props }: Group) {
  return <div {...props} className={`${styles.inline} ${className}`} data-gap={gap} />;
}

export function Pane({ gap = "group", className = "", ...props }: Group) {
  return <div {...props} className={`${styles.pane} ${className}`} data-gap={gap} />;
}

export function Section({ gap = "content", className = "", children, ...props }:
  ComponentPropsWithRef<"section"> & Pick<Group, "gap">) {
  if (typeof children === "string" && !children.trim()) return null;
  return <section {...props} className={`${styles.section} ${className}`} data-gap={gap}>{children}</section>;
}

export function ScrollArea({ className = "", ...props }: Box & { "aria-label": string }) {
  return <div role="region" tabIndex={0} {...props} className={`${styles.scroll} ${className}`} />;
}

export function Divider({ orientation = "horizontal" }: { orientation?: "horizontal" | "vertical" }) {
  return <div role="separator" aria-orientation={orientation} className={styles.divider} />;
}
