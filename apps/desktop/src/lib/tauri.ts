import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

export type FormatCategory =
  | "document"
  | "image"
  | "video"
  | "audio"
  | "data"
  | "archive";

export type Format =
  | "pdf"
  | "docx"
  | "odt"
  | "rtf"
  | "markdown"
  | "html"
  | "txt"
  | "png"
  | "jpg"
  | "webp"
  | "bmp"
  | "tiff"
  | "ico"
  | "mp4"
  | "mkv"
  | "webm"
  | "mov"
  | "avi"
  | "gif"
  | "mp3"
  | "wav"
  | "flac"
  | "ogg"
  | "m4a"
  | "opus"
  | "json"
  | "yaml"
  | "toml"
  | "csv"
  | "zip"
  | "targz";

export type EngineId =
  | "native_rust"
  | "libre_office"
  | "pandoc"
  | "pdf_to_text"
  | "pdf_to_ppm"
  | "ffmpeg"
  | "ffprobe";

export type ThemeMode = "system" | "dark" | "light";
export type ConflictPolicy = "rename" | "overwrite" | "skip";
export type MultiPagePdfMode = "subfolder" | "flat";
export type VideoQuality = "fast" | "balanced" | "high";

export interface AppConfig {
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
}

export interface ConversionOptions {
  jpeg_quality: number;
  pdf_render_dpi: number;
  conflict_policy: ConflictPolicy;
  multi_page_pdf_mode: MultiPagePdfMode;
  audio_bitrate_kbps: number;
  video_quality: VideoQuality;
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
}

export interface JobItemInput {
  id: string;
  input_path: string;
  target_format: Format;
  options?: ConversionOptions;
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
  | { state: "failed"; error: string }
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
    format === "opus"
  );
}

export function isEncodedVideoFormat(format: Format | null): boolean {
  return (
    format === "mp4" ||
    format === "mkv" ||
    format === "webm" ||
    format === "mov" ||
    format === "avi"
  );
}

export async function getEngines(): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("get_engines");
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

export async function pickFiles(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    title: "Dönüştürülecek dosyaları seç",
    filters: [
      {
        name: "Desteklenen Tüm Dosyalar",
        extensions: [
          "pdf", "docx", "odt", "rtf", "md", "markdown", "html", "htm", "txt",
          "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico",
          "mp4", "mkv", "webm", "mov", "avi", "gif",
          "mp3", "wav", "flac", "ogg", "m4a", "opus",
          "json", "yaml", "yml", "toml", "csv",
          "zip", "gz", "tgz",
        ],
      },
      { name: "Belgeler", extensions: ["pdf", "docx", "odt", "rtf", "md", "markdown", "html", "htm", "txt"] },
      { name: "Görseller", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico"] },
      { name: "Video", extensions: ["mp4", "mkv", "webm", "mov", "avi", "gif"] },
      { name: "Ses", extensions: ["mp3", "wav", "flac", "ogg", "m4a", "opus"] },
      { name: "Veri & Arşiv", extensions: ["json", "yaml", "yml", "toml", "csv", "zip", "gz", "tgz"] },
      { name: "Tüm Dosyalar", extensions: ["*"] },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickPdfFiles(multiple: boolean): Promise<string[]> {
  const selected = await open({
    multiple,
    directory: false,
    title: multiple ? "PDF dosyalarını seç" : "PDF dosyasını seç",
    filters: [{ name: "PDF Belgeleri", extensions: ["pdf"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickImageFiles(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
    title: "Görsel dosyalarını seç",
    filters: [
      {
        name: "Görseller",
        extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ico"],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickOutputDir(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: true,
    title: "Çıktı klasörünü seç",
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function onJobUpdated(
  handler: (update: JobUpdate) => void,
): Promise<UnlistenFn> {
  return listen<JobUpdate>("queue:job-updated", (event) => handler(event.payload));
}

export async function onQueueFinished(handler: () => void): Promise<UnlistenFn> {
  return listen("queue:finished", () => handler());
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
