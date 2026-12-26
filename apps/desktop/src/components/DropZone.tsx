import { FileUp, FolderPlus } from "lucide-react";

interface DropZoneProps {
  compact: boolean;
  dragging: boolean;
  disabled: boolean;
  onPickFiles: () => void;
}

export function DropZone({
  compact,
  dragging,
  disabled,
  onPickFiles,
}: DropZoneProps) {
  return (
    <section
      className={`flex flex-col items-center justify-center rounded-xl border-2 border-dashed text-center transition ${
        compact ? "px-4 py-4 sm:flex-row sm:justify-between sm:text-left" : "px-6 py-12"
      } ${
        dragging
          ? "border-indigo-500 bg-indigo-500/10 shadow-[0_0_0_4px_rgba(99,102,241,0.12)] dark:border-indigo-400"
          : "border-zinc-300 bg-white hover:border-zinc-400 dark:border-zinc-800 dark:bg-zinc-900/50 dark:hover:border-zinc-700"
      }`}
    >
      <div
        className={`flex items-center ${
          compact ? "flex-col gap-2 sm:flex-row sm:gap-3.5" : "flex-col gap-3"
        }`}
      >
        <div
          className={`flex items-center justify-center rounded-xl border transition ${
            compact ? "h-10 w-10" : "h-12 w-12"
          } ${
            dragging
              ? "border-indigo-400/60 bg-indigo-500/15 text-indigo-600 dark:text-indigo-300"
              : "border-zinc-200 bg-zinc-100 text-zinc-600 dark:border-zinc-700/80 dark:bg-zinc-800/70 dark:text-zinc-300"
          }`}
        >
          <FileUp className={compact ? "h-5 w-5" : "h-6 w-6"} />
        </div>

        <div>
          <p className="text-sm font-medium text-zinc-900 dark:text-zinc-100">
            {dragging
              ? "Dosyaları buraya bırak"
              : "Dosyaları buraya sürükle veya seç"}
          </p>
          <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
            Belgeler: DOCX · ODT · RTF · MD · HTML · TXT · PDF
            <span className="mx-1.5 text-zinc-300 dark:text-zinc-600">|</span>
            Görseller: PNG · JPG · WebP · BMP · TIFF · ICO
          </p>
        </div>
      </div>

      <button
        type="button"
        onClick={onPickFiles}
        disabled={disabled}
        className={`inline-flex items-center gap-2 rounded-lg border border-zinc-300 bg-zinc-100 px-3.5 py-2 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 disabled:cursor-not-allowed disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-100 dark:hover:bg-zinc-700 ${
          compact ? "mt-3 sm:mt-0" : "mt-5"
        }`}
      >
        <FolderPlus className="h-3.5 w-3.5" />
        <span>Dosya Seç</span>
      </button>
    </section>
  );
}
