import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { createPortal } from "react-dom";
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

type MenuPlace = { top: number; left: number; width: number; maxHeight: number; up: boolean; zoom: number };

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
  const [place, setPlace] = useState<MenuPlace | null>(null);
  const selected = options.find(item => item.value === value);

  const measure = useCallback(() => {
    const el = trigger.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const gap = 6;
    const edge = 8;
    const width = Math.max(rect.width, 160);
    const desired = Math.min(260, options.length * 36 + 8);
    const below = window.innerHeight - rect.bottom - gap - edge;
    const above = rect.top - gap - edge;
    const up = below < Math.min(desired, 160) && above > below;
    const available = Math.max(120, Math.min(desired, up ? above : below));
    const left = Math.max(edge, Math.min(rect.left, window.innerWidth - width - edge));
    const top = up ? rect.top - gap - available : rect.bottom + gap;
    const zoom = el.closest(".app-shell") ? Number(getComputedStyle(document.documentElement).getPropertyValue("--page-zoom")) || 1 : 1;
    setPlace({ top, left, width, maxHeight: available, up, zoom });
  }, [options.length]);

  useLayoutEffect(() => {
    if (!open) { setPlace(null); return; }
    measure();
  }, [open, measure]);

  useEffect(() => {
    if (!open) return;
    const idx = Math.max(0, options.findIndex(item => item.value === value));
    setActiveIndex(idx);
    const onPointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (!root.current?.contains(target) && !list.current?.contains(target)) setOpen(false);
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
    const onViewportChange = () => measure();
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    window.addEventListener("resize", onViewportChange);
    window.addEventListener("scroll", onViewportChange, true);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("resize", onViewportChange);
      window.removeEventListener("scroll", onViewportChange, true);
    };
  }, [open, options, value, activeIndex, onChange, measure]);

  useEffect(() => {
    if (open) list.current?.children[activeIndex]?.scrollIntoView({ block: "nearest" });
  }, [open, activeIndex]);

  const commit = (next: string) => {
    onChange(next);
    setOpen(false);
    trigger.current?.focus();
  };

  return <div className={"dropdown " + (className || "")} style={style} ref={root}>
    <button ref={trigger} type="button" className="dropdown__trigger" disabled={disabled}
      aria-haspopup="listbox" aria-expanded={open} aria-controls={id} aria-label={ariaLabel}
      onClick={() => setOpen(v => !v)}
      onKeyDown={event => {
        if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          setOpen(true);
        }
      }}>
      <span className="dropdown__value">{selected?.label ?? options[0]?.label ?? "请选择"}</span>
      <ChevronDown size={16} className="dropdown__caret" aria-hidden="true" strokeWidth={1.75} />
    </button>
    {open && place && createPortal(
      <ul className={"dropdown__menu " + (place.up ? "dropdown__menu--up" : "dropdown__menu--down")}
        id={id} role="listbox" ref={list} aria-label={ariaLabel}
        style={{
          top: place.top, left: place.left, width: place.width, maxHeight: place.maxHeight,
          zoom: place.zoom,
        } as CSSProperties}>
        {options.map((item, index) => {
          const isSelected = item.value === value;
          return <li key={item.value} role="option" aria-selected={isSelected}
            className="dropdown__option" onMouseEnter={() => setActiveIndex(index)}
            onMouseDown={event => event.preventDefault()}
            onClick={() => commit(item.value)}>
            <span>{item.label}</span>
            {isSelected && <Check size={16} className="check" aria-hidden="true" strokeWidth={1.75} />}
          </li>;
        })}
      </ul>,
      document.body,
    )}
  </div>;
}
