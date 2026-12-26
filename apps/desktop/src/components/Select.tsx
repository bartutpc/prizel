import { Check, ChevronDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useI18n } from "../i18n";

export interface SelectOption<T extends string | number> {
  value: T;
  label: string;
  hint?: string;
  disabled?: boolean;
}

interface SelectProps<T extends string | number> {
  value: T | null;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  placeholder?: string;
  title?: string;
  disabled?: boolean;
  fullWidth?: boolean;
}

export function Select<T extends string | number>({
  value,
  options,
  onChange,
  placeholder,
  title,
  disabled = false,
  fullWidth = false,
}: SelectProps<T>) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const [openUp, setOpenUp] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  const resolvedPlaceholder = placeholder ?? t("common.selectPlaceholder");
  const selected = options.find((opt) => opt.value === value) ?? null;

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (event: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    };

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const toggleOpen = () => {
    if (disabled) return;
    if (!open && containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      setOpenUp(window.innerHeight - rect.bottom < 220);
    }
    setOpen((prev) => !prev);
  };

  return (
    <div
      ref={containerRef}
      className={`relative ${fullWidth ? "w-full" : "inline-block"}`}
    >
      <button
        type="button"
        title={title}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={toggleOpen}
        className={`flex items-center justify-between gap-2 rounded-lg border border-zinc-300 bg-zinc-50 px-2.5 py-1.5 text-left text-xs font-medium text-zinc-900 outline-none transition hover:border-zinc-400 focus:border-indigo-500 disabled:cursor-not-allowed disabled:opacity-60 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100 dark:hover:border-zinc-600 ${
          fullWidth ? "w-full py-2" : "min-w-[82px]"
        }`}
      >
        <span className="truncate">{selected ? selected.label : resolvedPlaceholder}</span>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-zinc-500 transition dark:text-zinc-400 ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open && (
        <ul
          role="listbox"
          className={`absolute z-50 max-h-60 min-w-full overflow-auto rounded-lg border border-zinc-200 bg-white p-1 text-xs shadow-lg dark:border-zinc-700 dark:bg-zinc-900 ${
            openUp ? "bottom-full mb-1" : "top-full mt-1"
          } ${fullWidth ? "left-0 right-0" : "right-0 w-max min-w-[140px]"}`}
        >
          {options.map((opt) => {
            const isSelected = opt.value === value;
            return (
              <li key={String(opt.value)} role="option" aria-selected={isSelected}>
                <button
                  type="button"
                  disabled={opt.disabled}
                  onClick={() => {
                    if (opt.disabled) return;
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className={`flex w-full items-center justify-between gap-3 rounded-md px-2.5 py-1.5 text-left transition ${
                    opt.disabled
                      ? "cursor-not-allowed text-zinc-400 dark:text-zinc-500"
                      : isSelected
                        ? "bg-indigo-500/15 font-medium text-indigo-700 dark:text-indigo-200"
                        : "text-zinc-800 hover:bg-zinc-100 dark:text-zinc-100 dark:hover:bg-zinc-800"
                  }`}
                >
                  <span className="flex flex-col">
                    <span>{opt.label}</span>
                    {opt.hint && (
                      <span className="text-[10px] font-normal text-zinc-400 dark:text-zinc-500">
                        {opt.hint}
                      </span>
                    )}
                  </span>
                  {isSelected && !opt.disabled && (
                    <Check className="h-3.5 w-3.5 shrink-0 text-indigo-600 dark:text-indigo-300" />
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
