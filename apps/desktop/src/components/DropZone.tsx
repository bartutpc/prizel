import { FileUp, FolderPlus } from "lucide-react";

interface DropZoneProps {
  compact: boolean;
  disabled: boolean;
  onPickFiles: () => void;
}

const DOC_BADGES = ["PDF", "DOCX", "ODT", "RTF", "MD", "HTML", "TXT"];
const IMG_BADGES = ["PNG", "JPG", "WebP", "BMP", "TIFF", "ICO"];

export function DropZone({ compact, disabled, onPickFiles }: DropZoneProps) {
  if (compact) {
    return (
      <section className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-zinc-300 bg-white px-4 py-3 transition hover:border-zinc-400 dark:border-zinc-800 dark:bg-[#111114] dark:hover:border-zinc-700">
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
            <FileUp className="h-4 w-4" />
          </div>
          <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            Daha fazla dosya sürükle veya ekle
          </p>
        </div>

        <button
          type="button"
          onClick={onPickFiles}
          disabled={disabled}
          className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:border-zinc-300 hover:bg-zinc-100 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
        >
          <FolderPlus className="h-3.5 w-3.5" />
          <span>Dosya Seç</span>
          <kbd className="ml-1 hidden rounded border border-zinc-200 bg-white px-1 py-0.5 font-mono text-[9px] text-zinc-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 sm:inline">
            Ctrl+O
          </kbd>
        </button>
      </section>
    );
  }

  return (
    <section className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-zinc-300 bg-white px-6 py-16 text-center transition hover:border-zinc-400 dark:border-zinc-800 dark:bg-[#111114] dark:hover:border-zinc-700">
      <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-200 bg-zinc-50 text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
        <FileUp className="h-6 w-6" />
      </div>

      <h2 className="mt-4 text-sm font-semibold text-zinc-900 dark:text-zinc-100">
        Dönüştürmek için dosyaları buraya bırak
      </h2>
      <p className="mt-1 max-w-sm text-xs text-zinc-500 dark:text-zinc-400">
        Tüm işlemler %100 cihazında, çevrimdışı ve gizlilikle gerçekleştirilir.
      </p>

      <button
        type="button"
        onClick={onPickFiles}
        disabled={disabled}
        className="mt-6 inline-flex items-center gap-2 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-sm shadow-indigo-600/20 transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:opacity-50"
      >
        <FolderPlus className="h-3.5 w-3.5" />
        <span>Dosya Seç</span>
        <kbd className="ml-0.5 rounded bg-indigo-500/50 px-1.5 py-0.5 font-mono text-[10px] font-medium text-indigo-100">
          Ctrl+O
        </kbd>
      </button>

      <div className="mt-8 flex max-w-md flex-col items-center gap-2">
        <div className="flex flex-wrap items-center justify-center gap-1.5">
          {DOC_BADGES.map((fmt) => (
            <span
              key={fmt}
              className="rounded-md border border-zinc-200/80 bg-zinc-50 px-2 py-0.5 font-mono text-[10px] font-medium text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900/70 dark:text-zinc-400"
            >
              {fmt}
            </span>
          ))}
        </div>
        <div className="flex flex-wrap items-center justify-center gap-1.5">
          {IMG_BADGES.map((fmt) => (
            <span
              key={fmt}
              className="rounded-md border border-sky-500/20 bg-sky-500/5 px-2 py-0.5 font-mono text-[10px] font-medium text-sky-700 dark:border-sky-500/20 dark:bg-sky-500/10 dark:text-sky-300"
            >
              {fmt}
            </span>
          ))}
        </div>
      </div>
    </section>
  );
}
