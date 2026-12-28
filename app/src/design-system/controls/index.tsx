//
//  index.tsx
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-28.
//
import { useEffect, useId, useLayoutEffect, useRef, useState, type ComponentPropsWithRef, type ReactNode } from "react";
import styles from "./Controls.module.css";

export function Button({ busy = false, onClick, className = "", ...props }:
  ComponentPropsWithRef<"button"> & { busy?: boolean }) {
  // A pending action keeps keyboard focus and the original label width.
  return <button type="button" {...props} className={`${styles.button} ${className}`}
    aria-busy={busy} aria-disabled={busy || props["aria-disabled"]}
    onClick={busy ? event => event.preventDefault() : onClick}/>;
}

export function TextField({ label, className = "", ...props }:
  ComponentPropsWithRef<"input"> & { label: string }) {
  return <input {...props} aria-label={label} className={`${styles.field} ${className}`}/>;
}

export function Switch({ label, ...props }:
  Omit<ComponentPropsWithRef<"input">, "type" | "role"> & { label: string }) {
  return <label className={styles.toggle}>
    <input {...props} type="checkbox" role="switch"/>{label}
  </label>;
}

type ChoiceProps = {
  label: string;
  options: readonly { id: string; label: string; icon?: ReactNode }[];
  value: string;
  onChange: (id: string) => void;
};

export function ChoiceList({ label, options, value, onChange }: ChoiceProps) {
  const name = useId();
  return <div role="radiogroup" aria-label={label} className={styles.list}>
    {options.map(item => <label key={item.id} className={styles.row}>
      <input type="radio" name={name} value={item.id} checked={value === item.id}
        onChange={() => onChange(item.id)}/>
      <span title={item.label}>{item.label}</span>{item.icon}
    </label>)}
  </div>;
}

export function Menu({ label, options, value, onChange }: ChoiceProps) {
  const id = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const items = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);

  const initial = useRef(0);
  useLayoutEffect(() => {
    if (open) focus(initial.current);
  }, [open]);

  function focus(index: number) {
    const buttons = items.current?.querySelectorAll("button");
    if (buttons?.length) buttons[(index + buttons.length) % buttons.length].focus();
  }
  function close() {
    setOpen(false);
    trigger.current?.focus();
  }

  return <div className={styles.anchor} onBlur={event => {
    if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false);
  }}>
    <Button ref={trigger} aria-haspopup="menu" aria-expanded={open} aria-controls={open ? id : undefined}
      disabled={!options.length} onClick={() => { initial.current = 0; setOpen(!open); }}
      onKeyDown={event => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          setOpen(true);
          if (open) focus(event.key === "ArrowUp" ? -1 : 0);
          else initial.current = event.key === "ArrowUp" ? -1 : 0;
        }
      }}>{label}<span aria-hidden="true">▾</span></Button>
    {open && <div role="menu" aria-label={label} id={id} className={styles.menu} ref={items}>
      {options.map((item, index) =>
        <button type="button" key={item.id} role="menuitemradio" aria-checked={item.id === value}
          tabIndex={-1} onMouseDown={event => event.preventDefault()} onClick={() => { close(); onChange(item.id); }}
          onKeyDown={event => {
            switch (event.key) {
              case "ArrowDown": focus(index + 1); break;
              case "ArrowUp": focus(index - 1); break;
              case "Home": focus(0); break;
              case "End": focus(-1); break;
              case "Escape": close(); break;
              case "Tab": close(); return;
              default: return;
            }
            event.preventDefault();
            event.stopPropagation();
          }}>{item.label}</button>)}
    </div>}
  </div>;
}

export function Tooltip({ text, children }: { text: string; children: (id: string) => ReactNode }) {
  const id = useId();
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    if (!visible) return;
    // A pointer-triggered hint can be open while focus stays in another control.
    function dismiss(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      setVisible(false);
    }
    document.addEventListener("keydown", dismiss, true);
    return () => document.removeEventListener("keydown", dismiss, true);
  }, [visible]);

  return <div className={styles.anchor}
    onFocus={() => setVisible(true)} onMouseEnter={() => setVisible(true)}
    onMouseLeave={event => {
      if (!event.currentTarget.matches(":focus-within")) setVisible(false);
    }}
    onBlur={event => {
      if (!event.currentTarget.matches(":hover")) setVisible(false);
    }}
    onClick={() => setVisible(false)}>
    {children(id)}
    <div role="tooltip" id={id} hidden={!visible} className={styles.tip}>{text}</div>
  </div>;
}

export function Progress({ label, value }: { label: string; value?: number }) {
  return <progress className={styles.progress} aria-label={label} max={100} value={value}/>;
}
