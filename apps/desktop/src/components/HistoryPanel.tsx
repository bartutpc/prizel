import {
  ArrowRight,
  Braces,
  Captions,
  CornerUpLeft,
  FileArchive,
  FileSpreadsheet,
  FileText,
  Film,
  FolderOpen,
  History,
  Image as ImageIcon,
  Music,
  Presentation,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useI18n, type TranslationKey } from "../i18n";
import type { Format, FormatCategory, HistoryEntry } from "../lib/tauri";

interface HistoryPanelProps {
  entries: HistoryEntry[];
  onReveal: (path: string) => void;
  onRequeue: (inputPath: string, targetFormat: Format) => void;
  onRemove: (id: string) => void;
  onClear: () => void;
}

const CATEGORY_LABEL_KEYS: Record<FormatCategory, TranslationKey> = {
  document: "category.document",
  spreadsheet: "category.spreadsheet",
  presentation: "category.presentation",
  image: "category.image",
  video: "category.video",
  audio: "category.audio",
  data: "category.data",
  subtitle: "category.subtitle",
  archive: "category.archive",
};

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function categoryBadge(category: FormatCategory): {
  bg: string;
  icon: typeof FileText;
} {
  switch (category) {
    case "spreadsheet":
      return {
        bg: "bg-emerald-500/10 text-emerald-600 dark:bg-emerald-500/15 dark:text-emerald-300",
        icon: FileSpreadsheet,
      };
    case "presentation":
      return {
        bg: "bg-orange-500/10 text-orange-600 dark:bg-orange-500/15 dark:text-orange-300",
        icon: Presentation,
      };
    case "subtitle":
      return {
        bg: "bg-violet-500/10 text-violet-600 dark:bg-violet-500/15 dark:text-violet-300",
        icon: Captions,
      };
    case "image":
      return {
        bg: "bg-sky-500/10 text-sky-600 dark:bg-sky-500/15 dark:text-sky-300",
        icon: ImageIcon,
      };
    case "video":
      return {
        bg: "bg-amber-500/10 text-amber-600 dark:bg-amber-500/15 dark:text-amber-300",
        icon: Film,
      };
    case "audio":
      return {
        bg: "bg-emerald-500/10 text-emerald-600 dark:bg-emerald-500/15 dark:text-emerald-300",
        icon: Music,
      };
    case "data":
      return {
        bg: "bg-cyan-500/10 text-cyan-600 dark:bg-cyan-500/15 dark:text-cyan-300",
        icon: Braces,
      };
    case "archive":
      return {
        bg: "bg-orange-500/10 text-orange-600 dark:bg-orange-500/15 dark:text-orange-300",
        icon: FileArchive,
      };
    case "document":
    default:
      return {
        bg: "bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300",
        icon: FileText,
      };
  }
}

export function HistoryPanel({
  entries,
  onReveal,
  onRequeue,
  onRemove,
  onClear,
}: HistoryPanelProps) {
  const { t, getEngineName, formatDuration, formatTimestamp } = useI18n();
  const [query, setQuery] = useState("");
  const [categoryFilter, setCategoryFilter] = useState<FormatCategory | "all">("all");
  const [confirmClear, setConfirmClear] = useState(false);

  useEffect(() => {
    if (!confirmClear) return;
    if (entries.length === 0) {
      setConfirmClear(false);
      return;
    }
    const timer = window.setTimeout(() => setConfirmClear(false), 4000);
    return () => window.clearTimeout(timer);
  }, [confirmClear, entries.length]);

  const stats = useMemo(() => {
    const totalBytes = entries.reduce((acc, e) => acc + e.output_size_bytes, 0);
    const totalDuration = entries.reduce((acc, e) => acc + e.duration_ms, 0);
    const avgDuration = entries.length > 0 ? Math.round(totalDuration / entries.length) : 0;
    return { totalBytes, avgDuration };
  }, [entries]);

  const presentCategories = useMemo(() => {
    const counts = new Map<FormatCategory, number>();
    for (const entry of entries) {
      counts.set(entry.category, (counts.get(entry.category) ?? 0) + 1);
    }
    return Array.from(counts.entries());
  }, [entries]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return entries.filter((entry) => {
      if (categoryFilter !== "all" && entry.category !== categoryFilter) {
        return false;
      }
      if (!q) return true;
      const engineLabel = getEngineName(entry.engine, entry.engine_name);
      return (
        entry.input_name.toLowerCase().includes(q) ||
        entry.source_label.toLowerCase().includes(q) ||
        entry.target_label.toLowerCase().includes(q) ||
        entry.engine_name.toLowerCase().includes(q) ||
        engineLabel.toLowerCase().includes(q)
      );
    });
  }, [categoryFilter, entries, getEngineName, query]);

  return (
    <div className="space-y-4 pb-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
            {t("history.title")}
          </h2>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            {t("history.subtitle")}
          </p>
        </div>

        {entries.length > 0 && (
          confirmClear ? (
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => {
                  setConfirmClear(false);
                  onClear();
                }}
                className="inline-flex items-center gap-1.5 rounded-lg bg-red-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-red-500"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>{t("history.clearConfirm")}</span>
              </button>
              <button
                type="button"
                onClick={() => setConfirmClear(false)}
                className="rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
              >
                {t("common.cancel")}
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setConfirmClear(true)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>{t("history.clear")}</span>
            </button>
          )
        )}
      </div>

      {entries.length > 0 && (
        <div className="grid grid-cols-3 gap-2">
          <div className="rounded-xl border border-zinc-200/90 bg-white px-3.5 py-2.5 dark:border-zinc-800/80 dark:bg-[#111114]">
            <p className="text-[10px] font-medium uppercase tracking-wider text-zinc-400 dark:text-zinc-500">
              {t("history.statTotal")}
            </p>
            <p className="mt-0.5 font-mono text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              {entries.length}
            </p>
          </div>
          <div className="rounded-xl border border-zinc-200/90 bg-white px-3.5 py-2.5 dark:border-zinc-800/80 dark:bg-[#111114]">
            <p className="text-[10px] font-medium uppercase tracking-wider text-zinc-400 dark:text-zinc-500">
              {t("history.statOutputSize")}
            </p>
            <p className="mt-0.5 font-mono text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              {formatBytes(stats.totalBytes)}
            </p>
          </div>
          <div className="rounded-xl border border-zinc-200/90 bg-white px-3.5 py-2.5 dark:border-zinc-800/80 dark:bg-[#111114]">
            <p className="text-[10px] font-medium uppercase tracking-wider text-zinc-400 dark:text-zinc-500">
              {t("history.statAvgDuration")}
            </p>
            <p className="mt-0.5 font-mono text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              {formatDuration(stats.avgDuration)}
            </p>
          </div>
        </div>
      )}

      {entries.length > 0 && (
        <div className="space-y-2.5">
          <div className="relative">
            <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-400 dark:text-zinc-500" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("history.searchPlaceholder")}
              className="w-full rounded-lg border border-zinc-300 bg-white py-2 pl-9 pr-8 text-xs text-zinc-900 outline-none placeholder:text-zinc-400 focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:placeholder:text-zinc-500"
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

          {presentCategories.length >= 2 && (
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                onClick={() => setCategoryFilter("all")}
                className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                  categoryFilter === "all"
                    ? "border-indigo-500 bg-indigo-500/15 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                    : "border-zinc-200 bg-white text-zinc-600 hover:border-zinc-300 dark:border-zinc-800 dark:bg-[#111114] dark:text-zinc-400 dark:hover:border-zinc-700"
                }`}
              >
                {t("common.all")} ({entries.length})
              </button>
              {presentCategories.map(([cat, count]) => (
                <button
                  key={cat}
                  type="button"
                  onClick={() => setCategoryFilter(cat)}
                  className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                    categoryFilter === cat
                      ? "border-indigo-500 bg-indigo-500/15 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                      : "border-zinc-200 bg-white text-zinc-600 hover:border-zinc-300 dark:border-zinc-800 dark:bg-[#111114] dark:text-zinc-400 dark:hover:border-zinc-700"
                  }`}
                >
                  {t(CATEGORY_LABEL_KEYS[cat])} ({count})
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {entries.length === 0 ? (
        <div className="animate-prizel-fade-up flex flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-white px-6 py-14 text-center dark:border-zinc-800 dark:bg-zinc-900/40">
          <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-zinc-100 text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400">
            <History className="h-5 w-5" />
          </div>
          <p className="mt-3 text-sm font-medium text-zinc-800 dark:text-zinc-200">
            {t("history.emptyTitle")}
          </p>
          <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
            {t("history.emptyDesc")}
          </p>
        </div>
      ) : filtered.length === 0 ? (
        <div className="rounded-xl border border-zinc-200 bg-white px-4 py-8 text-center text-xs text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900/40 dark:text-zinc-400">
          {query ? t("history.noMatch", { query }) : t("common.noResults")}
        </div>
      ) : (
        <ul className="space-y-2">
          {filtered.map((entry) => {
            const badge = categoryBadge(entry.category);
            const Icon = badge.icon;
            const engineLabel = getEngineName(entry.engine, entry.engine_name);
            return (
              <li
                key={entry.id}
                className="animate-prizel-fade-up rounded-xl border border-zinc-200/90 bg-white px-3.5 py-3 transition hover:border-zinc-300 dark:border-zinc-800/80 dark:bg-[#111114] dark:hover:border-zinc-700/90"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex min-w-0 flex-1 items-center gap-3">
                    <div
                      className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-lg ${badge.bg}`}
                    >
                      <Icon className="h-4 w-4" />
                    </div>

                    <div className="min-w-0 flex-1">
                      <p
                        title={entry.input_path}
                        className="truncate text-sm font-medium text-zinc-900 dark:text-zinc-100"
                      >
                        {entry.input_name}
                      </p>
                      <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs text-zinc-500 dark:text-zinc-400">
                        <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300">
                          {entry.source_label}
                        </span>
                        <ArrowRight className="h-3 w-3 text-zinc-400" />
                        <span className="rounded bg-indigo-500/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-indigo-700 dark:text-indigo-300">
                          {entry.target_label}
                        </span>
                        <span>· {engineLabel}</span>
                        <span>· {formatDuration(entry.duration_ms)}</span>
                        <span>
                          ·{" "}
                          {entry.output_count > 1
                            ? `${t("common.pageCount", { count: entry.output_count })} · `
                            : ""}
                          {formatBytes(entry.output_size_bytes)}
                        </span>
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <span className="mr-0.5 text-[11px] text-zinc-400 dark:text-zinc-500">
                      {formatTimestamp(entry.timestamp_ms)}
                    </span>

                    <button
                      type="button"
                      onClick={() => onRequeue(entry.input_path, entry.target_format)}
                      title={t("history.requeueTitle")}
                      className="inline-flex items-center gap-1 rounded-lg border border-zinc-200 bg-zinc-50 px-2 py-1 text-[11px] font-medium text-zinc-700 transition hover:border-indigo-400/60 hover:bg-indigo-50/60 hover:text-indigo-700 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:border-indigo-500/50 dark:hover:bg-indigo-500/10 dark:hover:text-indigo-300"
                    >
                      <CornerUpLeft className="h-3 w-3" />
                      <span className="hidden sm:inline">{t("history.requeue")}</span>
                    </button>

                    <button
                      type="button"
                      onClick={() =>
                        onReveal(entry.output_files[0] ?? entry.output_path)
                      }
                      title={entry.output_path}
                      className="inline-flex items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1 text-[11px] font-medium text-zinc-800 transition hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
                    >
                      <FolderOpen className="h-3 w-3" />
                      <span>{t("common.showInFolder")}</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => onRemove(entry.id)}
                      title={t("history.removeTitle")}
                      className="inline-flex h-7 w-7 items-center justify-center rounded-lg text-zinc-400 transition hover:bg-zinc-100 hover:text-zinc-700 dark:text-zinc-500 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
