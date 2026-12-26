import { Check, ChevronDown, Search, X } from "lucide-react";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react";
import { useI18n } from "../i18n";

export interface SelectOption<T extends string | number> {
  value: T;
  label: string;
  group?: string;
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
  searchable?: boolean;
  searchPlaceholder?: string;
}

function findNextEnabled<T extends string | number>(
  list: SelectOption<T>[],
  from: number,
  step: 1 | -1,
): number {
  if (list.length === 0) return -1;
  let idx = from;
  for (let i = 0; i < list.length; i += 1) {
    idx = (idx + step + list.length) % list.length;
    if (!list[idx].disabled) return idx;
  }
  return -1;
}

export function Select<T extends string | number>({
  value,
  options,
  onChange,
  placeholder,
  title,
  disabled = false,
  fullWidth = false,
  searchable,
  searchPlaceholder,
}: SelectProps<T>) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const [openUp, setOpenUp] = useState(false);
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(-1);

  const containerRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const optionRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const resolvedPlaceholder = placeholder ?? t("common.selectPlaceholder");
  const resolvedSearchPlaceholder = searchPlaceholder ?? t("common.searchFormat");
  const isSearchable = searchable ?? options.length >= 10;
  const hasGroups = useMemo(() => options.some((opt) => Boolean(opt.group)), [options]);
  const selected = options.find((opt) => opt.value === value) ?? null;

  const filteredOptions = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!isSearchable || !q) return options;
    return options.filter(
      (opt) =>
        opt.label.toLowerCase().includes(q) ||
        String(opt.value).toLowerCase().includes(q) ||
        (opt.group ? opt.group.toLowerCase().includes(q) : false),
    );
  }, [isSearchable, options, query]);

  const closeMenu = useCallback((returnFocus = false) => {
    setOpen(false);
    setQuery("");
    setActiveIndex(-1);
    if (returnFocus) {
      window.requestAnimationFrame(() => triggerRef.current?.focus());
    }
  }, []);

  const openMenu = useCallback(() => {
    if (disabled) return;
    if (containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      setOpenUp(window.innerHeight - rect.bottom < (isSearchable ? 300 : 230));
    }
    setQuery("");
    const selectedIdx = options.findIndex((o) => o.value === value && !o.disabled);
    const initialIdx =
      selectedIdx >= 0 ? selectedIdx : options.findIndex((o) => !o.disabled);
    setActiveIndex(initialIdx);
    setOpen(true);
  }, [disabled, isSearchable, options, value]);

  useEffect(() => {
    if (!open) return;
    if (isSearchable) {
      window.requestAnimationFrame(() => searchInputRef.current?.focus());
    }
  }, [isSearchable, open]);

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (event: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        closeMenu(false);
      }
    };

    const handleGlobalKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        closeMenu(true);
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleGlobalKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleGlobalKeyDown);
    };
  }, [closeMenu, open]);

  useEffect(() => {
    if (!open || activeIndex < 0) return;
    const node = optionRefs.current[activeIndex];
    node?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, open]);

  const selectOption = (opt: SelectOption<T>) => {
    if (opt.disabled) return;
    onChange(opt.value);
    closeMenu(true);
  };

  const handleNavKey = (
    event: ReactKeyboardEvent<HTMLElement>,
    fromSearchInput: boolean,
  ) => {
    if (!open) {
      if (
        event.key === "ArrowDown" ||
        event.key === "ArrowUp" ||
        event.key === "Enter" ||
        event.key === " "
      ) {
        event.preventDefault();
        openMenu();
      }
      return;
    }

    switch (event.key) {
      case "ArrowDown": {
        event.preventDefault();
        setActiveIndex((prev) =>
          findNextEnabled(filteredOptions, prev < 0 ? -1 : prev, 1),
        );
        break;
      }
      case "ArrowUp": {
        event.preventDefault();
        setActiveIndex((prev) =>
          findNextEnabled(
            filteredOptions,
            prev < 0 ? filteredOptions.length : prev,
            -1,
          ),
        );
        break;
      }
      case "Home": {
        if (!fromSearchInput) {
          event.preventDefault();
          const first = filteredOptions.findIndex((o) => !o.disabled);
          if (first >= 0) setActiveIndex(first);
        }
        break;
      }
      case "End": {
        if (!fromSearchInput) {
          event.preventDefault();
          const last = findNextEnabled(filteredOptions, 0, -1);
          if (last >= 0) setActiveIndex(last);
        }
        break;
      }
      case "Enter": {
        event.preventDefault();
        const opt = filteredOptions[activeIndex];
        if (opt && !opt.disabled) {
          selectOption(opt);
        } else {
          const first = filteredOptions.find((o) => !o.disabled);
          if (first) selectOption(first);
        }
        break;
      }
      case " ": {
        if (!fromSearchInput) {
          event.preventDefault();
          const opt = filteredOptions[activeIndex];
          if (opt && !opt.disabled) {
            selectOption(opt);
          }
        }
        break;
      }
      case "Escape": {
        event.preventDefault();
        event.stopPropagation();
        closeMenu(true);
        break;
      }
    }
  };

  optionRefs.current = [];

  return (
    <div
      ref={containerRef}
      className={`relative ${fullWidth ? "w-full" : "inline-block"}`}
    >
      <button
        ref={triggerRef}
        type="button"
        title={title}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => (open ? closeMenu(false) : openMenu())}
        onKeyDown={(e) => handleNavKey(e, false)}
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
        <div
          className={`animate-prizel-pop absolute z-50 overflow-hidden rounded-lg border border-zinc-200 bg-white text-xs shadow-lg dark:border-zinc-700 dark:bg-zinc-900 ${
            openUp ? "bottom-full mb-1" : "top-full mt-1"
          } ${
            fullWidth
              ? "left-0 right-0"
              : isSearchable || hasGroups
                ? "right-0 w-max min-w-[184px] max-w-[260px]"
                : "right-0 w-max min-w-[144px]"
          }`}
        >
          {isSearchable && (
            <div className="relative border-b border-zinc-200/80 p-1.5 dark:border-zinc-800">
              <Search className="pointer-events-none absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-zinc-400 dark:text-zinc-500" />
              <input
                ref={searchInputRef}
                type="text"
                value={query}
                onChange={(e) => {
                  const nextQ = e.target.value;
                  setQuery(nextQ);
                  const lower = nextQ.trim().toLowerCase();
                  const nextList = lower
                    ? options.filter(
                        (opt) =>
                          opt.label.toLowerCase().includes(lower) ||
                          String(opt.value).toLowerCase().includes(lower) ||
                          (opt.group ? opt.group.toLowerCase().includes(lower) : false),
                      )
                    : options;
                  const first = nextList.findIndex((o) => !o.disabled);
                  setActiveIndex(first);
                }}
                onKeyDown={(e) => handleNavKey(e, true)}
                placeholder={resolvedSearchPlaceholder}
                className="w-full rounded-md border border-zinc-200 bg-zinc-50 py-1 pl-7 pr-6 text-[11px] text-zinc-900 outline-none placeholder:text-zinc-400 focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder:text-zinc-500"
              />
              {query && (
                <button
                  type="button"
                  onClick={() => {
                    setQuery("");
                    setActiveIndex(options.findIndex((o) => !o.disabled));
                    searchInputRef.current?.focus();
                  }}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
          )}

          <ul role="listbox" className="max-h-60 overflow-auto p-1">
            {filteredOptions.length === 0 ? (
              <li className="px-2.5 py-3 text-center text-[11px] text-zinc-400 dark:text-zinc-500">
                {t("common.noResults")}
              </li>
            ) : (
              filteredOptions.map((opt, idx) => {
                const isSelected = opt.value === value;
                const isActive = idx === activeIndex;
                const prevGroup = idx > 0 ? filteredOptions[idx - 1].group : undefined;
                const showGroupHeader = Boolean(opt.group && opt.group !== prevGroup);

                return (
                  <li key={String(opt.value)} role="none">
                    {showGroupHeader && (
                      <div
                        className={`px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-wider text-zinc-400 dark:text-zinc-500 ${
                          idx > 0
                            ? "mt-1 border-t border-zinc-100 pt-2 dark:border-zinc-800/80"
                            : "pt-1"
                        }`}
                      >
                        {opt.group}
                      </div>
                    )}
                    <button
                      ref={(el) => {
                        optionRefs.current[idx] = el;
                      }}
                      type="button"
                      role="option"
                      aria-selected={isSelected}
                      disabled={opt.disabled}
                      onMouseEnter={() => {
                        if (!opt.disabled) setActiveIndex(idx);
                      }}
                      onClick={() => selectOption(opt)}
                      className={`flex w-full items-center justify-between gap-3 rounded-md px-2.5 py-1.5 text-left transition ${
                        opt.disabled
                          ? "cursor-not-allowed text-zinc-400 dark:text-zinc-500"
                          : isSelected
                            ? "bg-indigo-500/15 font-medium text-indigo-700 dark:text-indigo-200"
                            : isActive
                              ? "bg-zinc-100 text-zinc-900 dark:bg-zinc-800 dark:text-zinc-50"
                              : "text-zinc-800 hover:bg-zinc-100 dark:text-zinc-100 dark:hover:bg-zinc-800"
                      }`}
                    >
                      <span className="flex min-w-0 flex-col">
                        <span className="truncate">{opt.label}</span>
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
              })
            )}
          </ul>
        </div>
      )}
    </div>
  );
}
