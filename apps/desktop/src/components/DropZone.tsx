import {
  ArrowRight,
  Braces,
  Captions,
  FileArchive,
  FileSpreadsheet,
  FileText,
  FileUp,
  Film,
  FolderInput,
  FolderPlus,
  Image as ImageIcon,
  Music,
  Presentation,
} from "lucide-react";
import { useMemo, type KeyboardEvent, type MouseEvent } from "react";
import { useI18n, type TranslationKey } from "../i18n";
import { FORMAT_CATALOG, type FormatCategory } from "../lib/tauri";

interface DropZoneProps {
  compact: boolean;
  disabled: boolean;
  onPickFiles: () => void;
  onPickFolders: () => void;
  onOpenCatalog: (category?: FormatCategory | "all") => void;
}

const SUMMARY_CATEGORIES: Array<{
  category: FormatCategory;
  labelKey: TranslationKey;
  icon: typeof FileText;
  accent: string;
}> = [
  { category: "document", labelKey: "category.document", icon: FileText, accent: "text-zinc-500 dark:text-zinc-400" },
  { category: "spreadsheet", labelKey: "category.spreadsheet", icon: FileSpreadsheet, accent: "text-emerald-600 dark:text-emerald-400" },
  { category: "presentation", labelKey: "category.presentation", icon: Presentation, accent: "text-orange-600 dark:text-orange-400" },
  { category: "image", labelKey: "category.image", icon: ImageIcon, accent: "text-sky-600 dark:text-sky-400" },
  { category: "video", labelKey: "category.video", icon: Film, accent: "text-amber-600 dark:text-amber-400" },
  { category: "audio", labelKey: "category.audio", icon: Music, accent: "text-emerald-600 dark:text-emerald-400" },
  { category: "data", labelKey: "category.data", icon: Braces, accent: "text-cyan-600 dark:text-cyan-400" },
  { category: "subtitle", labelKey: "category.subtitle", icon: Captions, accent: "text-violet-600 dark:text-violet-400" },
  { category: "archive", labelKey: "category.archive", icon: FileArchive, accent: "text-orange-600 dark:text-orange-400" },
];

export function DropZone({
  compact,
  disabled,
  onPickFiles,
  onPickFolders,
  onOpenCatalog,
}: DropZoneProps) {
  const { t } = useI18n();

  const counts = useMemo(() => {
    const map = new Map<FormatCategory, number>();
    for (const entry of FORMAT_CATALOG) {
      map.set(entry.category, (map.get(entry.category) ?? 0) + 1);
    }
    return map;
  }, []);

  const handleContainerClick = (event: MouseEvent<HTMLElement>) => {
    if (disabled) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest("button, a, input, select, textarea, [role='dialog']")) {
      return;
    }
    onPickFiles();
  };

  const handleContainerKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (disabled || event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onPickFiles();
    }
  };

  if (compact) {
    return (
      <section
        role="button"
        tabIndex={disabled ? -1 : 0}
        aria-disabled={disabled}
        onClick={handleContainerClick}
        onKeyDown={handleContainerKeyDown}
        className={`flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-zinc-300 bg-white px-4 py-3 transition dark:border-zinc-800 dark:bg-[#111114] ${
          disabled
            ? "cursor-not-allowed opacity-70"
            : "cursor-pointer hover:border-indigo-400/70 hover:bg-indigo-50/20 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/5"
        }`}
      >
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
            <FileUp className="h-4 w-4" />
          </div>
          <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            {t("convert.dropCompact")}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              if (!disabled) onPickFiles();
            }}
            disabled={disabled}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:border-zinc-300 hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            <span>{t("convert.pickFiles")}</span>
            <kbd className="ml-1 hidden rounded border border-zinc-200 bg-white px-1 py-0.5 font-mono text-[9px] text-zinc-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 sm:inline">
              Ctrl+O
            </kbd>
          </button>

          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              if (!disabled) onPickFolders();
            }}
            disabled={disabled}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:border-zinc-300 hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
          >
            <FolderInput className="h-3.5 w-3.5" />
            <span>{t("convert.pickFolders")}</span>
          </button>
        </div>
      </section>
    );
  }

  return (
    <section
      role="button"
      tabIndex={disabled ? -1 : 0}
      aria-disabled={disabled}
      onClick={handleContainerClick}
      onKeyDown={handleContainerKeyDown}
      className={`animate-prizel-fade-up flex min-h-[360px] flex-1 flex-col items-center justify-center rounded-2xl border border-dashed border-zinc-300 bg-white px-6 py-12 text-center transition dark:border-zinc-800 dark:bg-[#111114] ${
        disabled
          ? "cursor-not-allowed opacity-70"
          : "cursor-pointer hover:border-indigo-400/70 hover:bg-indigo-50/15 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/[0.03]"
      }`}
    >
      <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-200 bg-zinc-50 text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
        <FileUp className="h-6 w-6" />
      </div>

      <h2 className="mt-4 text-sm font-semibold text-zinc-900 dark:text-zinc-100">
        {t("convert.dropTitle")}
      </h2>
      <p className="mt-1 max-w-md text-xs text-zinc-500 dark:text-zinc-400">
        {t("convert.dropSubtitle")}
      </p>

      <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            if (!disabled) onPickFiles();
          }}
          disabled={disabled}
          className="inline-flex items-center gap-2 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-sm shadow-indigo-600/20 transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:opacity-50"
        >
          <FolderPlus className="h-3.5 w-3.5" />
          <span>{t("convert.pickFiles")}</span>
        </button>

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            if (!disabled) onPickFolders();
          }}
          disabled={disabled}
          className="inline-flex items-center gap-2 rounded-lg border border-zinc-300 bg-zinc-50 px-4 py-2 text-xs font-semibold text-zinc-800 transition hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
        >
          <FolderInput className="h-3.5 w-3.5" />
          <span>{t("convert.pickFolders")}</span>
        </button>
      </div>

      <div className="mt-7 flex max-w-xl flex-wrap items-center justify-center gap-1.5">
        {SUMMARY_CATEGORIES.map(({ category, labelKey, icon: Icon, accent }) => (
          <button
            key={category}
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onOpenCatalog(category);
            }}
            className="inline-flex items-center gap-1.5 rounded-full border border-zinc-200/90 bg-zinc-50 px-2.5 py-1 text-[11px] font-medium text-zinc-700 transition hover:border-indigo-400/60 hover:bg-indigo-50/60 hover:text-zinc-900 dark:border-zinc-800 dark:bg-zinc-900/70 dark:text-zinc-300 dark:hover:border-indigo-500/50 dark:hover:bg-indigo-500/10 dark:hover:text-zinc-100"
          >
            <Icon className={`h-3 w-3 ${accent}`} />
            <span>{t(labelKey)}</span>
            <span className="font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
              {counts.get(category) ?? 0}
            </span>
          </button>
        ))}
      </div>

      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          onOpenCatalog("all");
        }}
        className="mt-3.5 inline-flex items-center gap-1 text-[11px] font-medium text-indigo-600 transition hover:text-indigo-500 dark:text-indigo-400 dark:hover:text-indigo-300"
      >
        <span>{t("convert.exploreFormats", { count: FORMAT_CATALOG.length })}</span>
        <ArrowRight className="h-3 w-3" />
      </button>
    </section>
  );
}
