import {
  AlertCircle,
  ArrowRight,
  Braces,
  Captions,
  CheckCircle2,
  FileArchive,
  FileCode,
  FileSpreadsheet,
  FileText,
  Film,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Music,
  Presentation,
  RotateCw,
  ShieldOff,
  Square,
  VolumeX,
  X,
} from "lucide-react";
import { useI18n, type TranslationKey } from "../i18n";
import {
  getFormatCategory,
  isEncodedVideoFormat,
  isLossyAudioFormat,
  type Format,
  type FormatCategory,
  type JobStatus,
  type TargetOption,
  type VideoQuality,
  type VideoResolution,
} from "../lib/tauri";
import { Select } from "./Select";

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

export interface QueueRow {
  id: string;
  path: string;
  fileName: string;
  relativeDir: string | null;
  sizeBytes: number;
  category: FormatCategory;
  sourceFormat: Format;
  sourceLabel: string;
  targets: TargetOption[];
  targetFormat: Format | null;
  jpegQualityOverride: number | null;
  dpiOverride: number | null;
  audioBitrateOverride: number | null;
  videoQualityOverride: VideoQuality | null;
  videoResolutionOverride: VideoResolution | null;
  muteAudioOverride: boolean | null;
  imageMaxWidthOverride: number | null | undefined;
  imageMaxHeightOverride: number | null | undefined;
  stripMetadataOverride: boolean | null;
  status: JobStatus | { state: "idle" };
}

interface FileListProps {
  rows: QueueRow[];
  thumbnails: Record<string, string>;
  queueRunning: boolean;
  defaultQuality: number;
  defaultDpi: number;
  defaultAudioBitrate: number;
  defaultVideoQuality: VideoQuality;
  defaultVideoResolution: VideoResolution;
  defaultMuteAudio: boolean;
  defaultImageMaxWidth: number | null;
  defaultImageMaxHeight: number | null;
  defaultStripMetadata: boolean;
  onTargetChange: (id: string, format: Format) => void;
  onQualityChange: (id: string, quality: number) => void;
  onDpiChange: (id: string, dpi: number) => void;
  onAudioBitrateChange: (id: string, kbps: number) => void;
  onVideoQualityChange: (id: string, quality: VideoQuality) => void;
  onVideoResolutionChange: (id: string, resolution: VideoResolution) => void;
  onMuteAudioChange: (id: string, value: boolean) => void;
  onImageMaxDimChange: (
    id: string,
    maxWidth: number | null | undefined,
    maxHeight: number | null | undefined,
  ) => void;
  onStripMetadataChange: (id: string, value: boolean) => void;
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

function baseName(fullPath: string): string {
  const parts = fullPath.split(/[\\/]/);
  return parts[parts.length - 1] || fullPath;
}

function iconMetaFor(
  category: FormatCategory,
  format: Format,
): { bg: string; icon: typeof FileText } {
  switch (category) {
    case "spreadsheet":
      return {
        bg: "bg-emerald-500/10 text-emerald-600 border-emerald-500/20 dark:bg-emerald-500/12 dark:text-emerald-400",
        icon: FileSpreadsheet,
      };
    case "presentation":
      return {
        bg: "bg-orange-500/10 text-orange-600 border-orange-500/20 dark:bg-orange-500/12 dark:text-orange-400",
        icon: Presentation,
      };
    case "subtitle":
      return {
        bg: "bg-violet-500/10 text-violet-600 border-violet-500/20 dark:bg-violet-500/12 dark:text-violet-400",
        icon: Captions,
      };
    case "image":
      return {
        bg: "bg-sky-500/10 text-sky-600 border-sky-500/20 dark:bg-sky-500/12 dark:text-sky-400",
        icon: ImageIcon,
      };
    case "video":
      return {
        bg: "bg-amber-500/10 text-amber-600 border-amber-500/20 dark:bg-amber-500/12 dark:text-amber-400",
        icon: Film,
      };
    case "audio":
      return {
        bg: "bg-emerald-500/10 text-emerald-600 border-emerald-500/20 dark:bg-emerald-500/12 dark:text-emerald-400",
        icon: Music,
      };
    case "data":
      return {
        bg: "bg-cyan-500/10 text-cyan-600 border-cyan-500/20 dark:bg-cyan-500/12 dark:text-cyan-400",
        icon: Braces,
      };
    case "archive":
      return {
        bg: "bg-orange-500/10 text-orange-600 border-orange-500/20 dark:bg-orange-500/12 dark:text-orange-400",
        icon: FileArchive,
      };
    case "document":
    default:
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
}

const QUALITY_PRESETS = [70, 85, 95];
const DPI_PRESETS = [100, 150, 200, 300];
const BITRATE_PRESETS = [128, 192, 256, 320];
const IMAGE_RESIZE_PRESETS = [1920, 1280, 800];
const IMAGE_RESIZE_TARGETS = new Set<Format>([
  "png",
  "jpg",
  "webp",
  "bmp",
  "tiff",
  "ico",
  "avif",
  "pdf",
]);

function formatDimLimit(w: number | null, h: number | null): string {
  if (w !== null && h !== null) return `≤ ${w}×${h}`;
  if (w !== null) return `≤ ${w}px`;
  if (h !== null) return `≤ ${h}px`;
  return "";
}

export function FileList({
  rows,
  thumbnails,
  queueRunning,
  defaultQuality,
  defaultDpi,
  defaultAudioBitrate,
  defaultVideoQuality,
  defaultVideoResolution,
  defaultMuteAudio,
  defaultImageMaxWidth,
  defaultImageMaxHeight,
  defaultStripMetadata,
  onTargetChange,
  onQualityChange,
  onDpiChange,
  onAudioBitrateChange,
  onVideoQualityChange,
  onVideoResolutionChange,
  onMuteAudioChange,
  onImageMaxDimChange,
  onStripMetadataChange,
  onRetryRow,
  onRemove,
  onCancelJob,
  onReveal,
}: FileListProps) {
  const { t, getEngineName, formatError, formatDuration, formatPercent } =
    useI18n();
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
          row.targetFormat === "avif" ||
          (row.category === "image" && row.targetFormat === "pdf");
        const showDpi =
          (row.sourceFormat === "pdf" &&
            (row.targetFormat === "png" || row.targetFormat === "jpg")) ||
          (row.sourceFormat === "svg" &&
            (row.targetFormat === "png" ||
              row.targetFormat === "jpg" ||
              row.targetFormat === "webp"));
        const showBitrate = isLossyAudioFormat(row.targetFormat);
        const showVideoQuality = isEncodedVideoFormat(row.targetFormat);
        const showResize =
          row.category === "image" &&
          row.targetFormat !== null &&
          IMAGE_RESIZE_TARGETS.has(row.targetFormat) &&
          !(row.sourceFormat === "svg" && row.targetFormat === "pdf");
        const showStripMetadata =
          (row.category === "image" ||
            row.category === "video" ||
            row.category === "audio") &&
          row.targetFormat !== null &&
          row.targetFormat !== "srt" &&
          row.targetFormat !== "vtt" &&
          row.targetFormat !== "ass" &&
          !(row.sourceFormat === "svg" && row.targetFormat === "pdf");

        const effectiveMaxW =
          row.imageMaxWidthOverride !== undefined
            ? row.imageMaxWidthOverride
            : defaultImageMaxWidth;
        const effectiveMaxH =
          row.imageMaxHeightOverride !== undefined
            ? row.imageMaxHeightOverride
            : defaultImageMaxHeight;
        const defaultIsCustomPreset =
          (defaultImageMaxWidth !== null || defaultImageMaxHeight !== null) &&
          !(
            defaultImageMaxWidth === defaultImageMaxHeight &&
            defaultImageMaxWidth !== null &&
            IMAGE_RESIZE_PRESETS.includes(defaultImageMaxWidth)
          );
        const currentResizeKey =
          effectiveMaxW === null && effectiveMaxH === null
            ? "none"
            : effectiveMaxW !== null &&
                effectiveMaxW === effectiveMaxH &&
                IMAGE_RESIZE_PRESETS.includes(effectiveMaxW)
              ? String(effectiveMaxW)
              : "default";
        const effectiveStripMetadata =
          row.stripMetadataOverride !== null
            ? row.stripMetadataOverride
            : defaultStripMetadata;

        const currentQuality = row.jpegQualityOverride ?? defaultQuality;
        const qualityOptions = QUALITY_PRESETS.includes(currentQuality)
          ? QUALITY_PRESETS
          : [...QUALITY_PRESETS, currentQuality].sort((a, b) => a - b);

        const currentDpi = row.dpiOverride ?? defaultDpi;
        const dpiOptions = DPI_PRESETS.includes(currentDpi)
          ? DPI_PRESETS
          : [...DPI_PRESETS, currentDpi].sort((a, b) => a - b);

        const currentBitrate = row.audioBitrateOverride ?? defaultAudioBitrate;
        const bitrateOptions = BITRATE_PRESETS.includes(currentBitrate)
          ? BITRATE_PRESETS
          : [...BITRATE_PRESETS, currentBitrate].sort((a, b) => a - b);

        const currentVideoQuality = row.videoQualityOverride ?? defaultVideoQuality;
        const currentVideoResolution =
          row.videoResolutionOverride ?? defaultVideoResolution;
        const currentMuteAudio =
          row.muteAudioOverride !== null ? row.muteAudioOverride : defaultMuteAudio;
        const runProgress =
          row.status.state === "running" ? row.status.progress : null;

        const iconMeta = iconMetaFor(row.category, row.sourceFormat);
        const RowIcon = iconMeta.icon;
        const hasNativePreview =
          row.category === "image" &&
          row.sourceFormat !== "svg" &&
          row.sourceFormat !== "heic" &&
          row.sourceFormat !== "avif";
        const thumbUrl = hasNativePreview ? thumbnails[row.path] : undefined;

        const targetCatSet = new Set(row.targets.map((opt) => getFormatCategory(opt.format)));
        const useGroups = targetCatSet.size >= 2;
        const groupedTargets = useGroups
          ? [...row.targets].sort((a, b) => {
              const ca = getFormatCategory(a.format);
              const cb = getFormatCategory(b.format);
              if (ca === cb) return 0;
              return ca === row.category ? -1 : cb === row.category ? 1 : ca.localeCompare(cb);
            })
          : row.targets;

        const sizeDeltaPct =
          isCompleted &&
          row.status.state === "completed" &&
          row.sizeBytes > 0 &&
          row.status.output_size_bytes > 0
            ? Math.round(
                ((row.status.output_size_bytes - row.sizeBytes) / row.sizeBytes) * 100,
              )
            : null;

        return (
          <li
            key={row.id}
            className="animate-prizel-fade-up rounded-xl border border-zinc-200/90 bg-white p-3.5 transition hover:border-zinc-300 dark:border-zinc-800/80 dark:bg-[#111114] dark:hover:border-zinc-700/90"
          >
            {/* Top layer: preview/icon + name/meta + status/actions */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                {hasNativePreview ? (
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
                    className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border ${iconMeta.bg}`}
                  >
                    <RowIcon className="h-4.5 w-4.5" />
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
                    {row.relativeDir && (
                      <span
                        title={row.relativeDir}
                        className="inline-flex max-w-[180px] items-center gap-1 rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] text-zinc-600 dark:bg-zinc-800/90 dark:text-zinc-300"
                      >
                        <Folder className="h-2.5 w-2.5 shrink-0 opacity-75" />
                        <span className="truncate">{row.relativeDir}</span>
                      </span>
                    )}
                    {selectedTarget?.available && (
                      <span className="text-zinc-400 dark:text-zinc-500">
                        · {getEngineName(selectedTarget.engine, selectedTarget.engine_name)}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-1.5">
                {row.status.state === "idle" && (
                  <span className="rounded-full border border-zinc-200 bg-zinc-50 px-2.5 py-0.5 text-[11px] font-medium text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                    {t("fileList.statusIdle")}
                  </span>
                )}

                {isQueued && (
                  <span className="rounded-full border border-zinc-200 bg-zinc-50 px-2.5 py-0.5 text-[11px] font-medium text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                    {t("fileList.statusQueued")}
                  </span>
                )}

                {isRunning && row.status.state === "running" && (
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-indigo-500/25 bg-indigo-500/10 px-2.5 py-0.5 font-mono text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                    <Loader2 className="h-3 w-3 animate-spin" />
                    <span>
                      {runProgress !== null
                        ? `${getEngineName(row.status.engine, row.status.engine_name)} ${formatPercent(runProgress)}`
                        : `${getEngineName(row.status.engine, row.status.engine_name)}…`}
                    </span>
                  </span>
                )}

                {isCompleted && row.status.state === "completed" && (
                  <>
                    <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/25 bg-emerald-500/10 px-2.5 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                      <CheckCircle2 className="h-3 w-3" />
                      <span>
                        {row.status.output_count > 1
                          ? `${t("common.fileCount", { count: row.status.output_count })} · `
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
                      <span className="hidden sm:inline">{t("common.showInFolder")}</span>
                    </button>
                  </>
                )}

                {isCancelled && (
                  <span className="rounded-full border border-amber-500/25 bg-amber-500/10 px-2.5 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                    {t("fileList.statusCancelled")}
                  </span>
                )}

                {isFailed && (
                  <span className="inline-flex items-center gap-1 rounded-full border border-red-500/25 bg-red-500/10 px-2.5 py-0.5 text-[11px] font-medium text-red-700 dark:text-red-300">
                    <AlertCircle className="h-3 w-3" />
                    <span>{t("fileList.statusFailed")}</span>
                  </span>
                )}

                {(isFailed || isCancelled) && !queueRunning && (
                  <button
                    type="button"
                    onClick={() => onRetryRow(row.id)}
                    title={t("fileList.retryTitle")}
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:text-zinc-900 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:border-zinc-700 dark:hover:text-zinc-100"
                  >
                    <RotateCw className="h-3.5 w-3.5" />
                  </button>
                )}

                {isRunning || isQueued ? (
                  <button
                    type="button"
                    onClick={() => onCancelJob(row.id)}
                    title={isRunning ? t("fileList.cancelRunningTitle") : t("fileList.cancelQueuedTitle")}
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-red-500/30 bg-red-500/10 text-red-600 transition hover:bg-red-500/20 dark:text-red-300"
                  >
                    <Square className="h-3 w-3 fill-current" />
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => onRemove(row.id)}
                    disabled={queueRunning}
                    title={t("fileList.removeTitle")}
                    className="inline-flex h-7 w-7 items-center justify-center rounded-lg text-zinc-400 transition hover:bg-zinc-100 hover:text-zinc-700 disabled:opacity-40 dark:text-zinc-500 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
            </div>

            {/* Per-job progress bar: real % for FFmpeg, subtle indeterminate bar otherwise */}
            {isRunning && (
              <div className="mt-2.5 h-1 w-full overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800/90">
                {runProgress !== null ? (
                  <div
                    style={{ width: `${Math.max(2, runProgress)}%` }}
                    className="h-full rounded-full bg-indigo-500 transition-all duration-150"
                  />
                ) : (
                  <div className="animate-prizel-indeterminate h-full w-2/5 rounded-full bg-indigo-500/80" />
                )}
              </div>
            )}

            {/* Bottom control layer */}
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 border-t border-zinc-100 pt-2.5 dark:border-zinc-800/70">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[11px] font-medium text-zinc-400 dark:text-zinc-500">
                  {t("fileList.targetLabel")}
                </span>
                <ArrowRight className="h-3 w-3 text-zinc-400 dark:text-zinc-500" />
                <Select<Format>
                  value={row.targetFormat}
                  disabled={!canEditTarget}
                  title={t("fileList.targetFormatTitle")}
                  onChange={(fmt) => onTargetChange(row.id, fmt)}
                  options={groupedTargets.map((opt) => ({
                    value: opt.format,
                    label: opt.label,
                    group: useGroups
                      ? t(CATEGORY_LABEL_KEYS[getFormatCategory(opt.format)])
                      : undefined,
                    hint: !opt.available
                      ? t("fileList.engineRequired", {
                          engine: getEngineName(opt.engine, opt.engine_name),
                        })
                      : opt.format === row.sourceFormat
                        ? t("fileList.sameFormatHint")
                        : undefined,
                    disabled: !opt.available,
                  }))}
                />

                {showDpi && (
                  <Select<number>
                    value={currentDpi}
                    disabled={!canEditTarget}
                    title={t("fileList.dpiTitle")}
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
                    title={t("fileList.jpegQualityTitle")}
                    onChange={(q) => onQualityChange(row.id, q)}
                    options={qualityOptions.map((q) => ({
                      value: q,
                      label: formatPercent(q),
                    }))}
                  />
                )}

                {showBitrate && (
                  <Select<number>
                    value={currentBitrate}
                    disabled={!canEditTarget}
                    title={t("fileList.audioBitrateTitle")}
                    onChange={(kbps) => onAudioBitrateChange(row.id, kbps)}
                    options={bitrateOptions.map((b) => ({
                      value: b,
                      label: `${b} kbps`,
                    }))}
                  />
                )}

                {showVideoQuality && (
                  <>
                    <Select<VideoQuality>
                      value={currentVideoQuality}
                      disabled={!canEditTarget}
                      title={t("fileList.videoQualityTitle")}
                      onChange={(q) => onVideoQualityChange(row.id, q)}
                      options={[
                        { value: "fast", label: t("fileList.videoQualityFast") },
                        { value: "balanced", label: t("fileList.videoQualityBalanced") },
                        { value: "high", label: t("fileList.videoQualityHigh") },
                      ]}
                    />
                    <Select<VideoResolution>
                      value={currentVideoResolution}
                      disabled={!canEditTarget}
                      title={t("fileList.videoResolutionTitle")}
                      onChange={(res) => onVideoResolutionChange(row.id, res)}
                      options={[
                        { value: "original", label: t("fileList.videoResOriginal") },
                        { value: "1080p", label: "1080p" },
                        { value: "720p", label: "720p" },
                        { value: "480p", label: "480p" },
                      ]}
                    />
                    <button
                      type="button"
                      disabled={!canEditTarget}
                      aria-pressed={currentMuteAudio}
                      title={t("fileList.muteAudioTitle")}
                      onClick={() => onMuteAudioChange(row.id, !currentMuteAudio)}
                      className={`inline-flex items-center gap-1 rounded-lg border px-2 py-1.5 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50 ${
                        currentMuteAudio
                          ? "border-indigo-500/60 bg-indigo-500/12 text-indigo-700 dark:border-indigo-400/60 dark:text-indigo-200"
                          : "border-zinc-300 bg-zinc-50 text-zinc-600 hover:border-zinc-400 hover:text-zinc-900 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 dark:hover:border-zinc-600 dark:hover:text-zinc-200"
                      }`}
                    >
                      <VolumeX className="h-3 w-3 shrink-0" />
                      <span>{t("fileList.muteAudio")}</span>
                    </button>
                  </>
                )}

                {showResize && (
                  <Select<string>
                    value={currentResizeKey}
                    disabled={!canEditTarget}
                    title={t("fileList.resizeTitle")}
                    onChange={(val) => {
                      if (val === "none") {
                        onImageMaxDimChange(row.id, null, null);
                      } else if (val === "default") {
                        onImageMaxDimChange(row.id, undefined, undefined);
                      } else {
                        const px = Number(val);
                        onImageMaxDimChange(row.id, px, px);
                      }
                    }}
                    options={[
                      { value: "none", label: t("fileList.resizeOriginal") },
                      ...(defaultIsCustomPreset
                        ? [
                            {
                              value: "default",
                              label: formatDimLimit(
                                defaultImageMaxWidth,
                                defaultImageMaxHeight,
                              ),
                            },
                          ]
                        : []),
                      ...IMAGE_RESIZE_PRESETS.map((px) => ({
                        value: String(px),
                        label: `≤ ${px}px`,
                      })),
                    ]}
                  />
                )}

                {showStripMetadata && (
                  <button
                    type="button"
                    disabled={!canEditTarget}
                    aria-pressed={effectiveStripMetadata}
                    title={t("fileList.stripMetadataTitle")}
                    onClick={() =>
                      onStripMetadataChange(row.id, !effectiveStripMetadata)
                    }
                    className={`inline-flex items-center gap-1 rounded-lg border px-2 py-1.5 text-[11px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50 ${
                      effectiveStripMetadata
                        ? "border-indigo-500/60 bg-indigo-500/12 text-indigo-700 dark:border-indigo-400/60 dark:text-indigo-200"
                        : "border-zinc-300 bg-zinc-50 text-zinc-600 hover:border-zinc-400 hover:text-zinc-900 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 dark:hover:border-zinc-600 dark:hover:text-zinc-200"
                    }`}
                  >
                    <ShieldOff className="h-3 w-3 shrink-0" />
                    <span>{t("fileList.stripMetadata")}</span>
                  </button>
                )}
              </div>

              {isCompleted && row.status.state === "completed" && (
                <div className="flex max-w-full items-center gap-1.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                  <p className="truncate">
                    {t("fileList.outputLabel")}{" "}
                    <span className="font-medium text-zinc-700 dark:text-zinc-300">
                      {baseName(row.status.output_path)}
                    </span>{" "}
                    · {formatBytes(row.status.output_size_bytes)}
                  </p>
                  {sizeDeltaPct !== null && Math.abs(sizeDeltaPct) >= 1 && (
                    <span
                      className={`shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold leading-none ${
                        sizeDeltaPct < 0
                          ? "bg-emerald-500/12 text-emerald-700 dark:text-emerald-300"
                          : "bg-amber-500/12 text-amber-700 dark:text-amber-300"
                      }`}
                    >
                      {sizeDeltaPct < 0 ? `${sizeDeltaPct}%` : `+${sizeDeltaPct}%`}
                    </span>
                  )}
                </div>
              )}
            </div>

            {isFailed && row.status.state === "failed" && (
              <div className="mt-2.5 rounded-lg border border-red-500/20 bg-red-500/5 px-2.5 py-1.5 text-[11px] text-red-700 dark:text-red-300/95">
                {row.status.error_payload
                  ? formatError(row.status.error_payload)
                  : row.status.error}
              </div>
            )}
          </li>
        );
      })}
    </ul>
  );
}
