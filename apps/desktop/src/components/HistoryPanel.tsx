import {
  ArrowRight,
  Braces,
  Captions,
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
import { useMemo, useState } from "react";
import { useI18n } from "../i18n";
import type { FormatCategory, HistoryEntry } from "../lib/tauri";

interface HistoryPanelProps {
  entries: HistoryEntry[];
  onReveal: (path: string) => void;
  onRemove: (id: string) => void;
  onClear: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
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
  onRemove,
  onClear,
}: HistoryPanelProps) {
  const { t, getEngineName, formatDuration, formatTimestamp } = useI18n();
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter((entry) => {
      const engineLabel = getEngineName(entry.engine, entry.engine_name);
      return (
        entry.input_name.toLowerCase().includes(q) ||
        entry.source_label.toLowerCase().includes(q) ||
        entry.target_label.toLowerCase().includes(q) ||
        entry.engine_name.toLowerCase().includes(q) ||
        engineLabel.toLowerCase().includes(q)
      );
    });
  }, [entries, getEngineName, query]);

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
          <button
            type="button"
            onClick={onClear}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
          >
            <Trash2 className="h-3.5 w-3.5" />
            <span>{t("history.clear")}</span>
          </button>
        )}
      </div>

      {entries.length > 0 && (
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
      )}

      {entries.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-white px-6 py-14 text-center dark:border-zinc-800 dark:bg-zinc-900/40">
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
          {t("history.noMatch", { query })}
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
                className="rounded-xl border border-zinc-200/90 bg-white px-3.5 py-3 transition hover:border-zinc-300 dark:border-zinc-800/80 dark:bg-[#111114] dark:hover:border-zinc-700/90"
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

                  <div className="flex items-center gap-2">
                    <span className="text-[11px] text-zinc-400 dark:text-zinc-500">
                      {formatTimestamp(entry.timestamp_ms)}
                    </span>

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
