import {
  Braces,
  Captions,
  FileArchive,
  FileSpreadsheet,
  FileText,
  Film,
  Image as ImageIcon,
  Music,
  Presentation,
  Search,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useI18n, type TranslationKey } from "../i18n";
import {
  FORMAT_CATALOG,
  type EngineInfo,
  type FormatCategory,
} from "../lib/tauri";

interface FormatCatalogModalProps {
  open: boolean;
  initialCategory: FormatCategory | "all";
  engines: EngineInfo[];
  onClose: () => void;
}

const CATEGORY_ORDER: Array<{
  category: FormatCategory;
  labelKey: TranslationKey;
  icon: typeof FileText;
  iconClass: string;
}> = [
  { category: "document", labelKey: "category.document", icon: FileText, iconClass: "text-zinc-500 dark:text-zinc-400" },
  { category: "spreadsheet", labelKey: "category.spreadsheet", icon: FileSpreadsheet, iconClass: "text-emerald-600 dark:text-emerald-400" },
  { category: "presentation", labelKey: "category.presentation", icon: Presentation, iconClass: "text-orange-600 dark:text-orange-400" },
  { category: "image", labelKey: "category.image", icon: ImageIcon, iconClass: "text-sky-600 dark:text-sky-400" },
  { category: "video", labelKey: "category.video", icon: Film, iconClass: "text-amber-600 dark:text-amber-400" },
  { category: "audio", labelKey: "category.audio", icon: Music, iconClass: "text-emerald-600 dark:text-emerald-400" },
  { category: "data", labelKey: "category.data", icon: Braces, iconClass: "text-cyan-600 dark:text-cyan-400" },
  { category: "subtitle", labelKey: "category.subtitle", icon: Captions, iconClass: "text-violet-600 dark:text-violet-400" },
  { category: "archive", labelKey: "category.archive", icon: FileArchive, iconClass: "text-orange-600 dark:text-orange-400" },
];

export function FormatCatalogModal({
  open,
  initialCategory,
  engines,
  onClose,
}: FormatCatalogModalProps) {
  const { t, getEngineName } = useI18n();
  const [selectedCategory, setSelectedCategory] = useState<FormatCategory | "all">(
    initialCategory,
  );
  const [query, setQuery] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setSelectedCategory(initialCategory);
    setQuery("");
    window.requestAnimationFrame(() => searchRef.current?.focus());
  }, [initialCategory, open]);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [onClose, open]);

  const engineMap = useMemo(() => {
    const map = new Map<string, EngineInfo>();
    for (const eng of engines) {
      map.set(eng.id, eng);
    }
    return map;
  }, [engines]);

  const categoryCounts = useMemo(() => {
    const counts = new Map<FormatCategory, number>();
    for (const item of FORMAT_CATALOG) {
      counts.set(item.category, (counts.get(item.category) ?? 0) + 1);
    }
    return counts;
  }, []);

  const filteredGroups = useMemo(() => {
    const q = query.trim().toLowerCase();
    return CATEGORY_ORDER.filter(
      (meta) => selectedCategory === "all" || meta.category === selectedCategory,
    )
      .map((meta) => {
        const items = FORMAT_CATALOG.filter((entry) => {
          if (entry.category !== meta.category) return false;
          if (!q) return true;
          return (
            entry.label.toLowerCase().includes(q) ||
            entry.format.toLowerCase().includes(q) ||
            entry.extensions.some((ext) => ext.toLowerCase().includes(q)) ||
            t(meta.labelKey).toLowerCase().includes(q)
          );
        });
        return { ...meta, items };
      })
      .filter((group) => group.items.length > 0);
  }, [query, selectedCategory, t]);

  if (!open) return null;

  return createPortal(
    <div className="pointer-events-auto fixed inset-0 z-50 flex items-center justify-center p-4">
      <div
        aria-hidden="true"
        onClick={(e) => {
          e.preventDefault();
          e.stopPropagation();
          onClose();
        }}
        className="fixed inset-0 z-0 bg-zinc-950/60 backdrop-blur-sm"
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("catalog.title")}
        onClick={(e) => e.stopPropagation()}
        className="animate-prizel-fade-up pointer-events-auto relative z-10 flex max-h-[82vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-zinc-200 bg-white shadow-2xl dark:border-zinc-800 dark:bg-[#111114]"
      >
        <div className="flex items-start justify-between gap-3 border-b border-zinc-200/80 px-5 py-4 dark:border-zinc-800/80">
          <div>
            <h2 className="text-base font-semibold text-zinc-900 dark:text-zinc-100">
              {t("catalog.title")}
            </h2>
            <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
              {t("catalog.subtitle", { count: FORMAT_CATALOG.length })}
            </p>
          </div>
          <button
            type="button"
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              onClose();
            }}
            title={t("common.close")}
            aria-label={t("common.close")}
            className="inline-flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-zinc-400 transition hover:bg-zinc-100 hover:text-zinc-700 dark:text-zinc-500 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <X className="pointer-events-none h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 border-b border-zinc-200/80 px-5 py-3 dark:border-zinc-800/80">
          <div className="relative">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-400 dark:text-zinc-500" />
            <input
              ref={searchRef}
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("catalog.searchPlaceholder")}
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 py-2 pl-9 pr-8 text-xs text-zinc-900 outline-none placeholder:text-zinc-400 focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder:text-zinc-500"
            />
            {query && (
              <button
                type="button"
                onClick={() => setQuery("")}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <div className="flex flex-wrap gap-1.5">
            <button
              type="button"
              onClick={() => setSelectedCategory("all")}
              className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                selectedCategory === "all"
                  ? "border-indigo-500 bg-indigo-500/15 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                  : "border-zinc-200 bg-zinc-50 text-zinc-600 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400 dark:hover:border-zinc-700"
              }`}
            >
              {t("common.all")} ({FORMAT_CATALOG.length})
            </button>
            {CATEGORY_ORDER.map(({ category, labelKey }) => {
              const active = selectedCategory === category;
              const count = categoryCounts.get(category) ?? 0;
              return (
                <button
                  key={category}
                  type="button"
                  onClick={() => setSelectedCategory(category)}
                  className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                    active
                      ? "border-indigo-500 bg-indigo-500/15 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                      : "border-zinc-200 bg-zinc-50 text-zinc-600 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400 dark:hover:border-zinc-700"
                  }`}
                >
                  {t(labelKey)} ({count})
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-4">
          {filteredGroups.length === 0 ? (
            <p className="py-10 text-center text-xs text-zinc-500 dark:text-zinc-400">
              {t("common.noResults")}
            </p>
          ) : (
            <div className="space-y-5">
              {filteredGroups.map(({ category, labelKey, icon: Icon, iconClass, items }) => (
                <section key={category}>
                  <div className="mb-2 flex items-center gap-2">
                    <Icon className={`h-3.5 w-3.5 ${iconClass}`} />
                    <h3 className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                      {t(labelKey)}
                    </h3>
                    <span className="font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
                      {t("catalog.formatsCount", { count: items.length })}
                    </span>
                  </div>
                  <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                    {items.map((entry) => {
                      const engineInfo = engineMap.get(entry.engine);
                      const available =
                        entry.engine === "native_rust" || Boolean(engineInfo?.available);
                      const engineName = getEngineName(entry.engine, engineInfo?.name);
                      return (
                        <div
                          key={entry.format}
                          className="flex items-center justify-between gap-2 rounded-lg border border-zinc-200/80 bg-zinc-50/70 px-3 py-2 dark:border-zinc-800 dark:bg-zinc-950/60"
                        >
                          <div className="min-w-0">
                            <p className="font-mono text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                              {entry.label}
                            </p>
                            <p className="truncate font-mono text-[10px] text-zinc-500 dark:text-zinc-400">
                              {entry.extensions.join(", ")}
                            </p>
                          </div>
                          <span
                            title={
                              available
                                ? engineName
                                : t("fileList.engineRequired", { engine: engineName })
                            }
                            className="flex shrink-0 items-center gap-1.5 text-[10px] text-zinc-500 dark:text-zinc-400"
                          >
                            <span
                              className={`h-2 w-2 rounded-full ${
                                available
                                  ? "bg-emerald-500"
                                  : "bg-zinc-400 dark:bg-zinc-600"
                              }`}
                            />
                            {!available && (
                              <span className="max-w-[78px] truncate">{engineName}</span>
                            )}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </section>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}
