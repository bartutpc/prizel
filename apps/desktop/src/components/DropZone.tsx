import { FileUp, FolderPlus } from "lucide-react";
import { useI18n } from "../i18n";

interface DropZoneProps {
  compact: boolean;
  disabled: boolean;
  onPickFiles: () => void;
}

const GROUPS = [
  {
    key: "document",
    style: "border-zinc-200/80 bg-zinc-50 text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900/70 dark:text-zinc-400",
    items: ["PDF", "DOCX", "DOC", "ODT", "RTF", "EPUB", "MD", "HTML", "TXT", "XLSX", "ODS", "XLS", "PPTX", "ODP", "PPT"],
  },
  {
    key: "image",
    style: "border-sky-500/20 bg-sky-500/5 text-sky-700 dark:bg-sky-500/10 dark:text-sky-300",
    items: ["PNG", "JPG", "WebP", "AVIF", "HEIC", "SVG", "BMP", "TIFF", "ICO"],
  },
  {
    key: "media",
    style: "border-amber-500/20 bg-amber-500/5 text-amber-700 dark:bg-amber-500/10 dark:text-amber-300",
    items: ["MP4", "MKV", "WebM", "MOV", "AVI", "FLV", "WMV", "TS", "GIF", "MP3", "WAV", "FLAC", "OGG", "M4A", "OPUS", "AAC", "AIFF", "WMA"],
  },
  {
    key: "dataAndArchive",
    style: "border-cyan-500/20 bg-cyan-500/5 text-cyan-700 dark:bg-cyan-500/10 dark:text-cyan-300",
    items: ["JSON", "YAML", "TOML", "CSV", "TSV", "XML", "SRT", "VTT", "ASS", "ZIP", "TAR.GZ", "TAR", "7Z", "RAR"],
  },
];

export function DropZone({ compact, disabled, onPickFiles }: DropZoneProps) {
  const { t } = useI18n();

  if (compact) {
    return (
      <section className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-zinc-300 bg-white px-4 py-3 transition hover:border-zinc-400 dark:border-zinc-800 dark:bg-[#111114] dark:hover:border-zinc-700">
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
            <FileUp className="h-4 w-4" />
          </div>
          <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            {t("convert.dropCompact")}
          </p>
        </div>

        <button
          type="button"
          onClick={onPickFiles}
          disabled={disabled}
          className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:border-zinc-300 hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
        >
          <FolderPlus className="h-3.5 w-3.5" />
          <span>{t("convert.pickFiles")}</span>
          <kbd className="ml-1 hidden rounded border border-zinc-200 bg-white px-1 py-0.5 font-mono text-[9px] text-zinc-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 sm:inline">
            Ctrl+O
          </kbd>
        </button>
      </section>
    );
  }

  return (
    <section className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-zinc-300 bg-white px-6 py-14 text-center transition hover:border-zinc-400 dark:border-zinc-800 dark:bg-[#111114] dark:hover:border-zinc-700">
      <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-200 bg-zinc-50 text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
        <FileUp className="h-6 w-6" />
      </div>

      <h2 className="mt-4 text-sm font-semibold text-zinc-900 dark:text-zinc-100">
        {t("convert.dropTitle")}
      </h2>
      <p className="mt-1 max-w-sm text-xs text-zinc-500 dark:text-zinc-400">
        {t("convert.dropSubtitle")}
      </p>

      <button
        type="button"
        onClick={onPickFiles}
        disabled={disabled}
        className="mt-5 inline-flex items-center gap-2 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-sm shadow-indigo-600/20 transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:opacity-50"
      >
        <FolderPlus className="h-3.5 w-3.5" />
        <span>{t("convert.pickFiles")}</span>
        <kbd className="ml-0.5 rounded bg-indigo-500/50 px-1.5 py-0.5 font-mono text-[10px] font-medium text-indigo-100">
          Ctrl+O
        </kbd>
      </button>

      <div className="mt-7 flex max-w-xl flex-col items-center gap-2">
        {GROUPS.map((group) => (
          <div
            key={group.key}
            className="flex flex-wrap items-center justify-center gap-1"
          >
            {group.items.map((fmt) => (
              <span
                key={fmt}
                className={`rounded-md border px-1.5 py-0.5 font-mono text-[10px] font-medium ${group.style}`}
              >
                {fmt}
              </span>
            ))}
          </div>
        ))}
      </div>
    </section>
  );
}
