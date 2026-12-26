import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  FileCode,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  RotateCw,
  Square,
  X,
} from "lucide-react";
import type { Format, FormatCategory, JobStatus, TargetOption } from "../lib/tauri";
import { Select } from "./Select";

export interface QueueRow {
  id: string;
  path: string;
  fileName: string;
  sizeBytes: number;
  category: FormatCategory;
  sourceFormat: Format;
  sourceLabel: string;
  targets: TargetOption[];
  targetFormat: Format | null;
  jpegQualityOverride: number | null;
  dpiOverride: number | null;
  status: JobStatus | { state: "idle" };
}

interface FileListProps {
  rows: QueueRow[];
  thumbnails: Record<string, string>;
  queueRunning: boolean;
  defaultQuality: number;
  defaultDpi: number;
  onTargetChange: (id: string, format: Format) => void;
  onQualityChange: (id: string, quality: number) => void;
  onDpiChange: (id: string, dpi: number) => void;
  onRetryRow: (id: string) => void;
  onRemove: (id: string) => void;
  onCancelJob: (id: string) => void;
  onReveal: (path: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(1)} sn`;
}

function baseName(fullPath: string): string {
  const parts = fullPath.split(/[\\/]/);
  return parts[parts.length - 1] || fullPath;
}

function docIconStyle(format: Format): { bg: string; icon: typeof FileText } {
  switch (format) {
    case "pdf":
      return {
        bg: "bg-rose-500/10 text-rose-600 border-rose-500/20 dark:bg-rose-500/12 dark:text-rose-400",
        icon: FileText,
      };
    case "docx":
    case "odt":
    case "rtf":
      return {
        bg: "bg-blue-500/10 text-blue-600 border-blue-500/20 dark:bg-blue-500/12 dark:text-blue-400",
        icon: FileText,
      };
    case "markdown":
    case "html":
      return {
        bg: "bg-violet-500/10 text-violet-600 border-violet-500/20 dark:bg-violet-500/12 dark:text-violet-400",
        icon: FileCode,
      };
    default:
      return {
        bg: "bg-zinc-100 text-zinc-600 border-zinc-200 dark:bg-zinc-800/80 dark:text-zinc-300 dark:border-zinc-700/70",
        icon: FileText,
      };
  }
}

const QUALITY_PRESETS = [70, 85, 95];
const DPI_PRESETS = [100, 150, 200, 300];

export function FileList({
  rows,
  thumbnails,
  queueRunning,
  defaultQuality,
  defaultDpi,
  onTargetChange,
  onQualityChange,
  onDpiChange,
  onRetryRow,
  onRemove,
  onCancelJob,
  onReveal,
}: FileListProps) {
  if (rows.length === 0) return null;

  return (
    <ul className="mt-3 space-y-2.5">
      {rows.map((row) => {
        const isRunning = row.status.state === "running";
        const isQueued = row.status.state === "queued";
        const isFailed = row.status.state === "failed";
        const isCancelled = row.status.state === "cancelled";
        const isCompleted = row.status.state === "completed";
        const canEditTarget = !queueRunning && !isRunning;
        const selectedTarget = row.targets.find((t) => t.format === row.targetFormat);
        const showQuality =
          row.targetFormat === "jpg" ||
          (row.category === "image" && row.targetFormat === "pdf");
        const showDpi =
          row.sourceFormat === "pdf" &&
          (row.targetFormat === "png" || row.targetFormat === "jpg");

        const currentQuality = row.jpegQualityOverride ?? defaultQuality;
        const qualityOptions = QUALITY_PRESETS.includes(currentQuality)
          ? QUALITY_PRESETS
          : [...QUALITY_PRESETS, currentQuality].sort((a, b) => a - b);

        const currentDpi = row.dpiOverride ?? defaultDpi;
        const dpiOptions = DPI_PRESETS.includes(currentDpi)
          ? DPI_PRESETS
          : [...DPI_PRESETS, currentDpi].sort((a, b) => a - b);

        const docMeta = docIconStyle(row.sourceFormat);
        const DocIcon = docMeta.icon;
        const thumbUrl = row.category === "image" ? thumbnails[row.path] : undefined;

        return (
          <li
            key={row.id}
            className="rounded-xl border border-zinc-200/90 bg-white p-3.5 transition hover:border-zinc-300 dark:border-zinc-800/80 dark:bg-[#111114] dark:hover:border-zinc-700/90"
          >
            {/* Top layer: preview/icon + name/meta + status/actions */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                {row.category === "image" ? (
                  <div className="checkerboard flex h-11 w-11 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-zinc-200/90 dark:border-zinc-800">
                    {thumbUrl ? (
                      <img
                        src={thumbUrl}
                        alt={row.fileName}
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      <ImageIcon className="h-4 w-4 text-sky-500/70" />
                    )}
                  </div>
                ) : (
                  <div
                    className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border ${docMeta.bg}`}
                  >
                    <DocIcon className="h-4.5 w-4.5" />
                  </div>
                )}

                <div className="min-w-0 flex-1">
                  <p
                    title={row.path}
                    className="truncate text-[13px] font-semibold text-zinc-900 dark:text-zinc-100"
                  >
                    {row.fileName}
                  </p>
                  <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                    <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300">
                      {row.sourceLabel}
                    </span>
                    <span>{formatBytes(row.sizeBytes)}</span>
                    {selectedTarget?.available && (
                      <span className="text-zinc-400 dark:text-zinc-500">
                        · {selectedTarget.engine_name}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-1.5">
                {row.status.state === "idle" && (
                  <span className="rounded-full border border-zinc-200 bg-zinc-50 px-2.5 py-0.5 text-[11px] font-medium text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                    Hazır
                  </span>
                )}

                {isQueued && (
                  <span className="rounded-full border border-zinc-200 bg-zinc-50 px-2.5 py-0.5 text-[11px] font-medium text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                    Sırada
                  </span>
                )}

                {isRunning && row.status.state === "running" && (
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-indigo-500/25 bg-indigo-500/10 px-2.5 py-0.5 text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                    <Loader2 className="h-3 w-3 animate-spin" />
                    <span>{row.status.engine_name}…</span>
                  </span>
                )}

                {isCompleted && row.status.state === "completed" && (
                  <>
                    <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/25 bg-emerald-500/10 px-2.5 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" />
                      <span>
                        {row.status.output_count > 1
                          ? `${row.status.output_count} dosya · `
                          : ""}
                        {formatDuration(row.status.duration_ms)}
                      </span>
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        if (row.status.state === "completed") {
                          onReveal(row.status.output_files[0] ?? row.status.output_path);
                        }
                      }}
                      title={row.status.output_path}
                      className="inline-flex items-center gap-1 rounded-lg border border-zinc-200 bg-zinc-50 px-2 py-1 text-[11px] font-medium text-zinc-700 transition hover:border-zinc-300 hover:bg-zinc-100 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                    >
                      <FolderOpen className="h-3 w-3" />
                      <span className="hidden sm:inline">Klasörde Göster</span>
                    </button>
                  </>
                )}

                {isCancelled && (
                  <span className="rounded-full border border-amber-500/25 bg-amber-500/10 px-2.5 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                    İptal edildi
                  </span>
                )}

                {isFailed && (
                  <span className="inline-flex items-center gap-1 rounded-full border border-red-500/25 bg-red-500/10 px-2.5 py-0.5 text-[11px] font-medium text-red-700 dark:text-red-300">
                    <AlertCircle className="h-3 w-3" />
                    <span>Hata</span>
                  </span>
                )}

                {(isFailed || isCancelled) && !queueRunning && (
                  <button
                    type="button"
                    onClick={() => onRetryRow(row.id)}
                    title="Bu dosyayı tekrar dene"
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:text-zinc-900 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:border-zinc-700 dark:hover:text-zinc-100"
                  >
                    <RotateCw className="h-3.5 w-3.5" />
                  </button>
                )}

                {isRunning || isQueued ? (
                  <button
                    type="button"
                    onClick={() => onCancelJob(row.id)}
                    title={isRunning ? "Bu işi iptal et" : "Sıradaki işi iptal et"}
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-red-500/30 bg-red-500/10 text-red-600 transition hover:bg-red-500/20 dark:text-red-300"
                  >
                    <Square className="h-3 w-3 fill-current" />
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => onRemove(row.id)}
                    disabled={queueRunning}
                    title="Listeden kaldır"
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg text-zinc-400 transition hover:bg-zinc-100 hover:text-zinc-700 disabled:opacity-40 dark:text-zinc-500 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
            </div>

            {/* Bottom control layer */}
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 border-t border-zinc-100 pt-2.5 dark:border-zinc-800/70">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[11px] font-medium text-zinc-400 dark:text-zinc-500">
                  Hedef
                </span>
                <ArrowRight className="h-3 w-3 text-zinc-400 dark:text-zinc-500" />
                <Select<Format>
                  value={row.targetFormat}
                  disabled={!canEditTarget}
                  title="Hedef format"
                  onChange={(fmt) => onTargetChange(row.id, fmt)}
                  options={row.targets.map((opt) => ({
                    value: opt.format,
                    label: opt.label,
                    hint:
                      !opt.available && opt.unavailable_reason
                        ? opt.unavailable_reason
                        : undefined,
                    disabled: !opt.available,
                  }))}
                />

                {showDpi && (
                  <Select<number>
                    value={currentDpi}
                    disabled={!canEditTarget}
                    title="PDF çizim çözünürlüğü (DPI)"
                    onChange={(dpi) => onDpiChange(row.id, dpi)}
                    options={dpiOptions.map((d) => ({
                      value: d,
                      label: `${d} DPI`,
                    }))}
                  />
                )}

                {showQuality && (
                  <Select<number>
                    value={currentQuality}
                    disabled={!canEditTarget}
                    title="JPEG sıkıştırma kalitesi"
                    onChange={(q) => onQualityChange(row.id, q)}
                    options={qualityOptions.map((q) => ({
                      value: q,
                      label: `%${q}`,
                    }))}
                  />
                )}
              </div>

              {isCompleted && row.status.state === "completed" && (
                <p className="max-w-full truncate text-[11px] text-zinc-500 dark:text-zinc-400">
                  Çıktı:{" "}
                  <span className="font-medium text-zinc-700 dark:text-zinc-300">
                    {baseName(row.status.output_path)}
                  </span>{" "}
                  · {formatBytes(row.status.output_size_bytes)}
                </p>
              )}
            </div>

            {isFailed && row.status.state === "failed" && (
              <div className="mt-2.5 rounded-lg border border-red-500/20 bg-red-500/5 px-2.5 py-1.5 text-[11px] text-red-700 dark:text-red-300/95">
                {row.status.error}
              </div>
            )}
          </li>
        );
      })}
    </ul>
  );
}
