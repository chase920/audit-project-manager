import { useEffect, useId, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { Check, ChevronDown } from "lucide-react";

export type DropdownOption = { value: string; label: string };

type Props = {
  value: string;
  options: DropdownOption[];
  onChange: (value: string) => void;
  ariaLabel?: string;
  className?: string;
  style?: CSSProperties;
  disabled?: boolean;
};

export function toOptions(items: readonly string[]): DropdownOption[] {
  return items.map(item => ({ value: item, label: item }));
}

export default function Dropdown({ value, options, onChange, ariaLabel, className, style, disabled }: Props) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);
  const selected = options.find(item => item.value === value);

  useEffect(() => {
    if (!open) return;
    const idx = Math.max(0, options.findIndex(item => item.value === value));
    setActiveIndex(idx);
    const onPointerDown = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setOpen(false);
        trigger.current?.focus();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        setActiveIndex(i => Math.min(options.length - 1, i + 1));
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActiveIndex(i => Math.max(0, i - 1));
      } else if (event.key === "Home") {
        event.preventDefault();
        setActiveIndex(0);
      } else if (event.key === "End") {
        event.preventDefault();
        setActiveIndex(Math.max(0, options.length - 1));
      } else if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        const item = options[activeIndex];
        if (item) { onChange(item.value); setOpen(false); trigger.current?.focus(); }
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, options, value, activeIndex, onChange]);

  useEffect(() => {
    if (open) list.current?.children[activeIndex]?.scrollIntoView({ block: "nearest" });
  }, [open, activeIndex]);

  const toggle = () => {
    if (disabled) return;
    setOpen(v => !v);
  };

  return <div className={"dropdown " + (className || "")} style={style} ref={root}>
    <button ref={trigger} type="button" className="dropdown__trigger" disabled={disabled}
      aria-haspopup="listbox" aria-expanded={open} aria-controls={id} aria-label={ariaLabel}
      onClick={toggle}
      onKeyDown={event => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          setOpen(true);
        }
      }}>
      <span className="dropdown__value">{selected?.label ?? options[0]?.label ?? "请选择"}</span>
      <ChevronDown size={16} className="dropdown__caret" aria-hidden="true" />
    </button>
    {open && <ul className="dropdown__menu" id={id} role="listbox" ref={list} aria-label={ariaLabel}>
      {options.map((item, index) => {
        const isSelected = item.value === value;
        return <li key={item.value} role="option" aria-selected={isSelected}
          className="dropdown__option" onMouseEnter={() => setActiveIndex(index)}
          onMouseDown={event => event.preventDefault()}
          onClick={() => { onChange(item.value); setOpen(false); trigger.current?.focus(); }}>
          <span>{item.label}</span>
          {isSelected && <Check size={15} className="check" aria-hidden="true" />}
        </li>;
      })}
    </ul>}
  </div>;
}
