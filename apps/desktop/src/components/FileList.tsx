import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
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
  queueRunning: boolean;
  defaultQuality: number;
  defaultDpi: number;
  onTargetChange: (id: string, format: Format) => void;
  onQualityChange: (id: string, quality: number) => void;
  onDpiChange: (id: string, dpi: number) => void;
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

const QUALITY_PRESETS = [70, 85, 95];
const DPI_PRESETS = [100, 150, 200, 300];

export function FileList({
  rows,
  queueRunning,
  defaultQuality,
  defaultDpi,
  onTargetChange,
  onQualityChange,
  onDpiChange,
  onRemove,
  onCancelJob,
  onReveal,
}: FileListProps) {
  if (rows.length === 0) return null;

  return (
    <ul className="mt-4 space-y-2">
      {rows.map((row) => {
        const isRunning = row.status.state === "running";
        const isQueued = row.status.state === "queued";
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

        return (
          <li
            key={row.id}
            className="rounded-xl border border-zinc-200 bg-white px-3.5 py-3 shadow-xs transition hover:border-zinc-300 dark:border-zinc-800/90 dark:bg-zinc-900/70 dark:shadow-none dark:hover:border-zinc-700/90"
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <div
                  className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-lg ${
                    row.category === "image"
                      ? "bg-sky-500/10 text-sky-600 dark:bg-sky-500/15 dark:text-sky-300"
                      : "bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300"
                  }`}
                >
                  {row.category === "image" ? (
                    <ImageIcon className="h-4 w-4" />
                  ) : (
                    <FileText className="h-4 w-4" />
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <p
                    title={row.path}
                    className="truncate text-sm font-medium text-zinc-900 dark:text-zinc-100"
                  >
                    {row.fileName}
                  </p>
                  <div className="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-zinc-500 dark:text-zinc-400">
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

              <div className="flex flex-wrap items-center gap-2">
                <div className="flex items-center gap-1.5">
                  <ArrowRight className="h-3.5 w-3.5 text-zinc-400 dark:text-zinc-500" />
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
                </div>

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

                {row.status.state === "idle" && (
                  <span className="rounded-full bg-zinc-100 px-2.5 py-1 text-[11px] font-medium text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300">
                    Hazır
                  </span>
                )}

                {isQueued && (
                  <span className="rounded-full bg-zinc-100 px-2.5 py-1 text-[11px] font-medium text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400">
                    Sırada
                  </span>
                )}

                {isRunning && row.status.state === "running" && (
                  <span className="inline-flex items-center gap-1.5 rounded-full bg-indigo-500/15 px-2.5 py-1 text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                    <Loader2 className="h-3 w-3 animate-spin" />
                    <span>{row.status.engine_name}…</span>
                  </span>
                )}

                {row.status.state === "completed" && (
                  <div className="flex items-center gap-2">
                    <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-1 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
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
                          const target =
                            row.status.output_files[0] ?? row.status.output_path;
                          onReveal(target);
                        }
                      }}
                      title={row.status.output_path}
                      className="inline-flex items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1 text-[11px] font-medium text-zinc-800 transition hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
                    >
                      <FolderOpen className="h-3 w-3" />
                      <span>Klasörde Göster</span>
                    </button>
                  </div>
                )}

                {row.status.state === "cancelled" && (
                  <span className="rounded-full bg-amber-500/15 px-2.5 py-1 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                    İptal edildi
                  </span>
                )}

                {row.status.state === "failed" && (
                  <span className="inline-flex items-center gap-1 rounded-full bg-red-500/15 px-2.5 py-1 text-[11px] font-medium text-red-700 dark:text-red-300">
                    <AlertCircle className="h-3 w-3" />
                    <span>Hata</span>
                  </span>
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

            {row.status.state === "completed" && (
              <p className="mt-2 truncate pl-12 text-xs text-zinc-500 dark:text-zinc-400">
                Çıktı:{" "}
                <span className="text-zinc-700 dark:text-zinc-300">
                  {baseName(row.status.output_path)}
                  {row.status.output_count > 1
                    ? ` (${row.status.output_count} sayfa)`
                    : ""}
                </span>{" "}
                ({formatBytes(row.status.output_size_bytes)})
              </p>
            )}

            {row.status.state === "failed" && (
              <p className="mt-2 pl-12 text-xs text-red-600 dark:text-red-300/90">
                {row.status.error}
              </p>
            )}
          </li>
        );
      })}
    </ul>
  );
}
