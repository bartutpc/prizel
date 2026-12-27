import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { AppLanguage } from "../i18n/types";

export type { AppLanguage };

export type ErrorPayload =
  | { code: "unsupported_format"; path: string }
  | { code: "engine_unavailable"; engine: string }
  | { code: "conversion_failed"; engine: string; detail: string }
  | { code: "empty_output"; engine: string }
  | { code: "timed_out"; engine: string; seconds: number }
  | { code: "file_already_exists"; path: string }
  | { code: "cancelled" }
  | { code: "io"; path: string; detail: string }
  | { code: "invalid_input"; detail: string }
  | { code: "path_not_a_file"; path: string }
  | { code: "same_source_and_target"; format: string }
  | { code: "unsupported_conversion"; source: string; target: string }
  | { code: "no_media_stream" }
  | { code: "pdf_no_pages" }
  | { code: "pdf_empty_file"; path: string }
  | { code: "pdf_invalid_page_number"; value: string }
  | { code: "pdf_invalid_page_range"; value: string; total: number }
  | { code: "pdf_page_out_of_range"; page: number; total: number }
  | { code: "pdf_range_empty" }
  | { code: "pdf_merge_needs_two" }
  | { code: "pdf_extract_empty" }
  | { code: "pdf_invalid_rotation"; degrees: number }
  | { code: "queue_empty" }
  | { code: "queue_already_running" }
  | { code: "reveal_failed"; detail: string };

export type FormatCategory =
  | "document"
  | "spreadsheet"
  | "presentation"
  | "image"
  | "video"
  | "audio"
  | "data"
  | "subtitle"
  | "archive";

export type Format =
  | "pdf"
  | "docx"
  | "doc"
  | "odt"
  | "rtf"
  | "markdown"
  | "html"
  | "txt"
  | "epub"
  | "xlsx"
  | "ods"
  | "xls"
  | "pptx"
  | "odp"
  | "ppt"
  | "png"
  | "jpg"
  | "webp"
  | "bmp"
  | "tiff"
  | "ico"
  | "svg"
  | "heic"
  | "avif"
  | "mp4"
  | "mkv"
  | "webm"
  | "mov"
  | "avi"
  | "flv"
  | "wmv"
  | "ts"
  | "gif"
  | "mp3"
  | "wav"
  | "flac"
  | "ogg"
  | "m4a"
  | "opus"
  | "aac"
  | "aiff"
  | "wma"
  | "json"
  | "yaml"
  | "toml"
  | "csv"
  | "tsv"
  | "xml"
  | "srt"
  | "vtt"
  | "ass"
  | "zip"
  | "targz"
  | "tar"
  | "7z"
  | "rar";

export type EngineId =
  | "native_rust"
  | "libre_office"
  | "pandoc"
  | "pdf_to_text"
  | "pdf_to_ppm"
  | "ffmpeg"
  | "ffprobe"
  | "rsvg_convert"
  | "heif_convert"
  | "avif_dec"
  | "avif_enc"
  | "unrar";

export type ThemeMode = "system" | "dark" | "light";
export type ConflictPolicy = "rename" | "overwrite" | "skip";
export type MultiPagePdfMode = "subfolder" | "flat";
export type VideoQuality = "fast" | "balanced" | "high";
export type VideoResolution = "original" | "1080p" | "720p" | "480p";
export type PdfRotationDegrees = 90 | 180 | 270;
export type HostPlatform =
  | "windows"
  | "macos"
  | "linux_arch"
  | "linux_debian"
  | "linux_fedora"
  | "linux_suse"
  | "linux_other";

export interface AppConfig {
  language: AppLanguage;
  theme: ThemeMode;
  default_output_dir: string | null;
  conflict_policy: ConflictPolicy;
  jpeg_quality: number;
  pdf_render_dpi: number;
  multi_page_pdf_mode: MultiPagePdfMode;
  timeout_secs: number;
  max_concurrency: number;
  audio_bitrate_kbps: number;
  video_quality: VideoQuality;
  video_resolution: VideoResolution;
  mute_audio: boolean;
  preserve_folder_structure: boolean;
  image_max_width: number | null;
  image_max_height: number | null;
  strip_metadata: boolean;
}

export interface ConversionOptions {
  jpeg_quality: number;
  pdf_render_dpi: number;
  conflict_policy: ConflictPolicy;
  multi_page_pdf_mode: MultiPagePdfMode;
  audio_bitrate_kbps: number;
  video_quality: VideoQuality;
  video_resolution: VideoResolution;
  mute_audio: boolean;
  preserve_folder_structure: boolean;
  image_max_width: number | null;
  image_max_height: number | null;
  strip_metadata: boolean;
}

export interface HistoryEntry {
  id: string;
  timestamp_ms: number;
  input_path: string;
  input_name: string;
  category: FormatCategory;
  source_format: Format;
  source_label: string;
  target_format: Format;
  target_label: string;
  output_path: string;
  output_files: string[];
  output_count: number;
  engine?: EngineId | null;
  engine_name: string;
  duration_ms: number;
  output_size_bytes: number;
}

export interface PdfToolResult {
  output_path: string;
  output_files: string[];
  output_count: number;
  page_count: number;
  duration_ms: number;
  output_size_bytes: number;
}

export interface EngineInfo {
  id: EngineId;
  name: string;
  available: boolean;
  version: string | null;
  path: string | null;
  managed?: boolean;
}

export type EngineInstallMethod =
  | "portable_zip"
  | "winget"
  | "linux_pkexec"
  | "manual_only";

export interface EngineInstallPlanItem {
  pack_id: string;
  engine_ids: EngineId[];
  method: EngineInstallMethod;
  recommended: boolean;
  estimated_bytes: number | null;
  can_auto_install: boolean;
  available: boolean;
  managed: boolean;
  download_url: string | null;
}

export type EngineInstallStage =
  | "starting"
  | "downloading"
  | "verifying"
  | "extracting"
  | "installing"
  | "completed"
  | "failed"
  | "cancelled";

export interface EngineInstallProgress {
  pack_id: string;
  engine_ids: EngineId[];
  stage: EngineInstallStage;
  progress: number | null;
  downloaded_bytes: number;
  total_bytes: number | null;
  current_index: number;
  total_packs: number;
  detail: string | null;
}

export interface TargetOption {
  format: Format;
  label: string;
  engine: EngineId;
  engine_name: string;
  available: boolean;
  unavailable_reason: string | null;
}

export interface InspectedFile {
  path: string;
  file_name: string;
  size_bytes: number;
  category: FormatCategory | null;
  format: Format | null;
  format_label: string | null;
  targets: TargetOption[];
  error: string | null;
  error_payload?: ErrorPayload | null;
}

export interface ExpandedInputFile {
  path: string;
  relative_dir?: string | null;
}

export interface ExpandPathsResult {
  files: ExpandedInputFile[];
  truncated: boolean;
  depth_limited: boolean;
  skipped_symlinks: number;
  skipped_hidden: number;
}

export interface InspectedPathEntry extends InspectedFile {
  relative_dir?: string | null;
}

export interface ExpandedInspectResult {
  entries: InspectedPathEntry[];
  truncated: boolean;
  depth_limited: boolean;
  skipped_symlinks: number;
  skipped_hidden: number;
}

export interface JobItemInput {
  id: string;
  input_path: string;
  target_format: Format;
  options?: ConversionOptions;
  relative_dir?: string | null;
}

export type JobStatus =
  | { state: "queued" }
  | { state: "running"; engine: EngineId; engine_name: string; progress: number | null }
  | {
      state: "completed";
      output_path: string;
      output_files: string[];
      output_count: number;
      engine: EngineId;
      engine_name: string;
      duration_ms: number;
      output_size_bytes: number;
    }
  | { state: "failed"; error: string; error_payload?: ErrorPayload | null }
  | { state: "cancelled" };

export interface JobUpdate {
  job_id: string;
  status: JobStatus;
}

export function isLossyAudioFormat(format: Format | null): boolean {
  return (
    format === "mp3" ||
    format === "m4a" ||
    format === "ogg" ||
    format === "opus" ||
    format === "aac" ||
    format === "wma"
  );
}

export function isEncodedVideoFormat(format: Format | null): boolean {
  return (
    format === "mp4" ||
    format === "mkv" ||
    format === "webm" ||
    format === "mov" ||
    format === "avi" ||
    format === "flv" ||
    format === "wmv" ||
    format === "ts"
  );
}

export interface FormatCatalogEntry {
  format: Format;
  label: string;
  category: FormatCategory;
  extensions: string[];
  engine: EngineId;
}

export const FORMAT_CATALOG: FormatCatalogEntry[] = [
  // Documents & E-Books (9)
  { format: "pdf", label: "PDF", category: "document", extensions: [".pdf"], engine: "native_rust" },
  { format: "docx", label: "DOCX", category: "document", extensions: [".docx"], engine: "libre_office" },
  { format: "doc", label: "DOC", category: "document", extensions: [".doc"], engine: "libre_office" },
  { format: "odt", label: "ODT", category: "document", extensions: [".odt"], engine: "libre_office" },
  { format: "rtf", label: "RTF", category: "document", extensions: [".rtf"], engine: "libre_office" },
  { format: "markdown", label: "MD", category: "document", extensions: [".md", ".markdown"], engine: "native_rust" },
  { format: "html", label: "HTML", category: "document", extensions: [".html", ".htm"], engine: "native_rust" },
  { format: "txt", label: "TXT", category: "document", extensions: [".txt"], engine: "native_rust" },
  { format: "epub", label: "EPUB", category: "document", extensions: [".epub"], engine: "pandoc" },
  // Spreadsheets (3)
  { format: "xlsx", label: "XLSX", category: "spreadsheet", extensions: [".xlsx"], engine: "libre_office" },
  { format: "ods", label: "ODS", category: "spreadsheet", extensions: [".ods"], engine: "libre_office" },
  { format: "xls", label: "XLS", category: "spreadsheet", extensions: [".xls"], engine: "libre_office" },
  // Presentations (3)
  { format: "pptx", label: "PPTX", category: "presentation", extensions: [".pptx"], engine: "libre_office" },
  { format: "odp", label: "ODP", category: "presentation", extensions: [".odp"], engine: "libre_office" },
  { format: "ppt", label: "PPT", category: "presentation", extensions: [".ppt"], engine: "libre_office" },
  // Images & Vector (9)
  { format: "png", label: "PNG", category: "image", extensions: [".png"], engine: "native_rust" },
  { format: "jpg", label: "JPG", category: "image", extensions: [".jpg", ".jpeg"], engine: "native_rust" },
  { format: "webp", label: "WebP", category: "image", extensions: [".webp"], engine: "native_rust" },
  { format: "bmp", label: "BMP", category: "image", extensions: [".bmp"], engine: "native_rust" },
  { format: "tiff", label: "TIFF", category: "image", extensions: [".tif", ".tiff"], engine: "native_rust" },
  { format: "ico", label: "ICO", category: "image", extensions: [".ico"], engine: "native_rust" },
  { format: "svg", label: "SVG", category: "image", extensions: [".svg"], engine: "native_rust" },
  { format: "heic", label: "HEIC", category: "image", extensions: [".heic", ".heif"], engine: "heif_convert" },
  { format: "avif", label: "AVIF", category: "image", extensions: [".avif"], engine: "avif_dec" },
  // Video (9)
  { format: "mp4", label: "MP4", category: "video", extensions: [".mp4"], engine: "ffmpeg" },
  { format: "mkv", label: "MKV", category: "video", extensions: [".mkv"], engine: "ffmpeg" },
  { format: "webm", label: "WebM", category: "video", extensions: [".webm"], engine: "ffmpeg" },
  { format: "mov", label: "MOV", category: "video", extensions: [".mov"], engine: "ffmpeg" },
  { format: "avi", label: "AVI", category: "video", extensions: [".avi"], engine: "ffmpeg" },
  { format: "flv", label: "FLV", category: "video", extensions: [".flv"], engine: "ffmpeg" },
  { format: "wmv", label: "WMV", category: "video", extensions: [".wmv"], engine: "ffmpeg" },
  { format: "ts", label: "TS", category: "video", extensions: [".ts"], engine: "ffmpeg" },
  { format: "gif", label: "GIF", category: "video", extensions: [".gif"], engine: "ffmpeg" },
  // Audio (9)
  { format: "mp3", label: "MP3", category: "audio", extensions: [".mp3"], engine: "ffmpeg" },
  { format: "wav", label: "WAV", category: "audio", extensions: [".wav"], engine: "ffmpeg" },
  { format: "flac", label: "FLAC", category: "audio", extensions: [".flac"], engine: "ffmpeg" },
  { format: "ogg", label: "OGG", category: "audio", extensions: [".ogg"], engine: "ffmpeg" },
  { format: "m4a", label: "M4A", category: "audio", extensions: [".m4a"], engine: "ffmpeg" },
  { format: "opus", label: "OPUS", category: "audio", extensions: [".opus"], engine: "ffmpeg" },
  { format: "aac", label: "AAC", category: "audio", extensions: [".aac"], engine: "ffmpeg" },
  { format: "aiff", label: "AIFF", category: "audio", extensions: [".aiff", ".aif"], engine: "ffmpeg" },
  { format: "wma", label: "WMA", category: "audio", extensions: [".wma"], engine: "ffmpeg" },
  // Data (6)
  { format: "json", label: "JSON", category: "data", extensions: [".json"], engine: "native_rust" },
  { format: "yaml", label: "YAML", category: "data", extensions: [".yaml", ".yml"], engine: "native_rust" },
  { format: "toml", label: "TOML", category: "data", extensions: [".toml"], engine: "native_rust" },
  { format: "csv", label: "CSV", category: "data", extensions: [".csv"], engine: "native_rust" },
  { format: "tsv", label: "TSV", category: "data", extensions: [".tsv"], engine: "native_rust" },
  { format: "xml", label: "XML", category: "data", extensions: [".xml"], engine: "native_rust" },
  // Subtitles (3)
  { format: "srt", label: "SRT", category: "subtitle", extensions: [".srt"], engine: "native_rust" },
  { format: "vtt", label: "VTT", category: "subtitle", extensions: [".vtt"], engine: "native_rust" },
  { format: "ass", label: "ASS", category: "subtitle", extensions: [".ass", ".ssa"], engine: "ffmpeg" },
  // Archives (5)
  { format: "zip", label: "ZIP", category: "archive", extensions: [".zip"], engine: "native_rust" },
  { format: "targz", label: "TAR.GZ", category: "archive", extensions: [".tar.gz", ".tgz"], engine: "native_rust" },
  { format: "tar", label: "TAR", category: "archive", extensions: [".tar"], engine: "native_rust" },
  { format: "7z", label: "7Z", category: "archive", extensions: [".7z"], engine: "native_rust" },
  { format: "rar", label: "RAR", category: "archive", extensions: [".rar"], engine: "unrar" },
];

const FORMAT_CATEGORY_MAP = new Map<Format, FormatCategory>(
  FORMAT_CATALOG.map((entry) => [entry.format, entry.category]),
);

export function getFormatCategory(format: Format): FormatCategory {
  return FORMAT_CATEGORY_MAP.get(format) ?? "document";
}

export async function getEngines(): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("get_engines");
}

export async function getHostPlatform(): Promise<HostPlatform> {
  return invoke<HostPlatform>("get_host_platform");
}

export async function refreshEngines(): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("refresh_engines");
}

export async function getConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("get_config");
}

export async function saveConfig(config: AppConfig): Promise<AppConfig> {
  return invoke<AppConfig>("save_config", { config });
}

export async function resetConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("reset_config");
}

export async function getConfigPath(): Promise<string> {
  return invoke<string>("get_config_path");
}

export async function getHistory(): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("get_history");
}

export async function removeHistoryItem(id: string): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("remove_history_item", { id });
}

export async function clearHistory(): Promise<void> {
  return invoke<void>("clear_history");
}

export async function onHistoryUpdated(
  handler: (entries: HistoryEntry[]) => void,
): Promise<UnlistenFn> {
  return listen<HistoryEntry[]>("history:updated", (event) => handler(event.payload));
}

export async function cleanupTemp(): Promise<number> {
  return invoke<number>("cleanup_temp");
}

export async function getImageThumbnail(path: string): Promise<string> {
  return invoke<string>("get_image_thumbnail", { path });
}

export async function inspectPdf(path: string): Promise<number> {
  return invoke<number>("inspect_pdf", { path });
}

export async function pdfMerge(
  inputs: string[],
  outputDir: string,
  outputName: string,
): Promise<PdfToolResult> {
  return invoke<PdfToolResult>("pdf_merge", { inputs, outputDir, outputName });
}

export async function pdfSplitRange(
  input: string,
  ranges: string,
  outputDir: string | null,
): Promise<PdfToolResult> {
  return invoke<PdfToolResult>("pdf_split_range", { input, ranges, outputDir });
}

export async function pdfSplitAll(
  input: string,
  outputDir: string | null,
): Promise<PdfToolResult> {
  return invoke<PdfToolResult>("pdf_split_all", { input, outputDir });
}

export async function pdfRotate(
  input: string,
  degrees: PdfRotationDegrees,
  ranges: string | null,
  outputDir: string | null,
): Promise<PdfToolResult> {
  return invoke<PdfToolResult>("pdf_rotate", {
    input,
    degrees,
    ranges,
    outputDir,
  });
}

export async function imagesToSinglePdf(
  inputs: string[],
  outputDir: string,
  outputName: string,
  jpegQuality: number,
): Promise<PdfToolResult> {
  return invoke<PdfToolResult>("images_to_single_pdf", {
    inputs,
    outputDir,
    outputName,
    jpegQuality,
  });
}

export async function inspectFiles(paths: string[]): Promise<InspectedFile[]> {
  return invoke<InspectedFile[]>("inspect_files", { paths });
}

export async function expandPaths(paths: string[]): Promise<ExpandPathsResult> {
  return invoke<ExpandPathsResult>("expand_paths", { paths });
}

export async function inspectPaths(paths: string[]): Promise<ExpandedInspectResult> {
  return invoke<ExpandedInspectResult>("inspect_paths", { paths });
}

export async function startQueue(
  items: JobItemInput[],
  outputDir: string | null,
): Promise<void> {
  return invoke<void>("start_queue", { items, outputDir });
}

export async function cancelJob(jobId: string): Promise<void> {
  return invoke<void>("cancel_job", { jobId });
}

export async function cancelAll(): Promise<void> {
  return invoke<void>("cancel_all");
}

export async function revealFile(path: string): Promise<void> {
  return invoke<void>("reveal_file", { path });
}

export interface PickFilesDialogLabels {
  title: string;
  allSupported: string;
  documents: string;
  office: string;
  images: string;
  video: string;
  audio: string;
  dataArchive: string;
  subtitles: string;
  allFiles: string;
}

export async function pickFiles(labels: PickFilesDialogLabels): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    title: labels.title,
    filters: [
      {
        name: labels.allSupported,
        extensions: [
          "pdf", "docx", "doc", "odt", "rtf", "md", "markdown", "html", "htm", "txt", "epub",
          "xlsx", "ods", "xls", "pptx", "odp", "ppt",
          "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico", "svg", "heic", "heif", "avif",
          "mp4", "mkv", "webm", "mov", "avi", "flv", "wmv", "ts", "gif",
          "mp3", "wav", "flac", "ogg", "m4a", "opus", "aac", "aiff", "aif", "wma",
          "json", "yaml", "yml", "toml", "csv", "tsv", "xml",
          "srt", "vtt", "ass", "ssa",
          "zip", "gz", "tgz", "tar", "7z", "rar",
        ],
      },
      { name: labels.documents, extensions: ["pdf", "docx", "doc", "odt", "rtf", "md", "markdown", "html", "htm", "txt", "epub"] },
      { name: labels.office, extensions: ["xlsx", "ods", "xls", "pptx", "odp", "ppt"] },
      { name: labels.images, extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico", "svg", "heic", "heif", "avif"] },
      { name: labels.video, extensions: ["mp4", "mkv", "webm", "mov", "avi", "flv", "wmv", "ts", "gif"] },
      { name: labels.audio, extensions: ["mp3", "wav", "flac", "ogg", "m4a", "opus", "aac", "aiff", "aif", "wma"] },
      { name: labels.subtitles, extensions: ["srt", "vtt", "ass", "ssa"] },
      { name: labels.dataArchive, extensions: ["json", "yaml", "yml", "toml", "csv", "tsv", "xml", "zip", "gz", "tgz", "tar", "7z", "rar"] },
      { name: labels.allFiles, extensions: ["*"] },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickPdfFiles(
  multiple: boolean,
  labels: { title: string; filterName: string },
): Promise<string[]> {
  const selected = await open({
    multiple,
    directory: false,
    title: labels.title,
    filters: [{ name: labels.filterName, extensions: ["pdf"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickImageFiles(labels: {
  title: string;
  filterName: string;
}): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    title: labels.title,
    filters: [
      {
        name: labels.filterName,
        extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico"],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickOutputDir(title: string): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: true,
    title,
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickInputFolders(title: string): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: true,
    title,
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function onJobUpdated(
  handler: (update: JobUpdate) => void,
): Promise<UnlistenFn> {
  return listen<JobUpdate>("queue:job-updated", (event) => handler(event.payload));
}

export async function onQueueFinished(handler: () => void): Promise<UnlistenFn> {
  return listen("queue:finished", () => handler());
}

export async function getEngineInstallPlan(): Promise<EngineInstallPlanItem[]> {
  return invoke<EngineInstallPlanItem[]>("get_engine_install_plan");
}

export async function installEngines(engineIds: EngineId[]): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("install_engines", { engineIds });
}

export async function cancelEngineInstall(): Promise<void> {
  return invoke("cancel_engine_install");
}

export async function uninstallManagedEngine(
  engineId: EngineId,
): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("uninstall_managed_engine", { engineId });
}

export async function openExternalUrl(url: string): Promise<void> {
  return openUrl(url);
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  published_at: string | null;
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>("check_for_updates");
}

export async function onEngineInstallProgress(
  handler: (progress: EngineInstallProgress) => void,
): Promise<UnlistenFn> {
  return listen<EngineInstallProgress>("engine:install-progress", (event) =>
    handler(event.payload),
  );
}

export async function onEnginesUpdated(
  handler: (engines: EngineInfo[]) => void,
): Promise<UnlistenFn> {
  return listen<EngineInfo[]>("engines:updated", (event) =>
    handler(event.payload),
  );
}

export async function takeInitialFiles(): Promise<string[]> {
  return invoke<string[]>("take_initial_files");
}

export async function onExternalFilesOpened(
  handler: (paths: string[]) => void,
): Promise<UnlistenFn> {
  return listen<string[]>("app:open-files", (event) => handler(event.payload));
}

export async function onNativeFileDrop(handlers: {
  onDragChange: (dragging: boolean) => void;
  onDrop: (paths: string[]) => void;
}): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === "enter" || payload.type === "over") {
      handlers.onDragChange(true);
    } else if (payload.type === "drop") {
      handlers.onDragChange(false);
      if (payload.paths.length > 0) {
        handlers.onDrop(payload.paths);
      }
    } else {
      handlers.onDragChange(false);
    }
  });
}
