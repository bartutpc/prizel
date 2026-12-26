import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  FilePlus2,
  FileStack,
  FileText,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Play,
  Scissors,
  X,
} from "lucide-react";
import { useState } from "react";
import {
  imagesToSinglePdf,
  inspectPdf,
  pdfMerge,
  pdfSplitAll,
  pdfSplitRange,
  pickImageFiles,
  pickOutputDir,
  pickPdfFiles,
  type PdfToolResult,
} from "../lib/tauri";

type PdfMode = "merge" | "split" | "images";
type SplitMode = "range" | "all";

interface PdfToolsPanelProps {
  defaultOutputDir: string | null;
  defaultJpegQuality: number;
  onReveal: (path: string) => void;
  onNotify: (kind: "success" | "error" | "info", title: string, detail?: string) => void;
}

function baseName(fullPath: string): string {
  const parts = fullPath.split(/[\\/]/);
  return parts[parts.length - 1] || fullPath;
}

function dirName(fullPath: string): string {
  const idx = Math.max(fullPath.lastIndexOf("/"), fullPath.lastIndexOf("\\"));
  return idx > 0 ? fullPath.slice(0, idx) : ".";
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function PdfToolsPanel({
  defaultOutputDir,
  defaultJpegQuality,
  onReveal,
  onNotify,
}: PdfToolsPanelProps) {
  const [mode, setMode] = useState<PdfMode>("merge");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<PdfToolResult | null>(null);

  // Merge state
  const [mergeFiles, setMergeFiles] = useState<string[]>([]);
  const [mergeName, setMergeName] = useState("birlesik");
  const [mergeOutDir, setMergeOutDir] = useState<string | null>(defaultOutputDir);

  // Split state
  const [splitFile, setSplitFile] = useState<string | null>(null);
  const [splitPageCount, setSplitPageCount] = useState<number | null>(null);
  const [splitMode, setSplitMode] = useState<SplitMode>("range");
  const [splitRanges, setSplitRanges] = useState("1-2");
  const [splitOutDir, setSplitOutDir] = useState<string | null>(defaultOutputDir);

  // Images -> single PDF state
  const [imageFiles, setImageFiles] = useState<string[]>([]);
  const [imagesName, setImagesName] = useState("galeri");
  const [imagesOutDir, setImagesOutDir] = useState<string | null>(defaultOutputDir);
  const [imagesQuality, setImagesQuality] = useState(defaultJpegQuality);

  const moveItem = (
    list: string[],
    setter: (next: string[]) => void,
    idx: number,
    delta: -1 | 1,
  ) => {
    const target = idx + delta;
    if (target < 0 || target >= list.length) return;
    const copy = [...list];
    const [item] = copy.splice(idx, 1);
    copy.splice(target, 0, item);
    setter(copy);
  };

  const handleAddMerge = async () => {
    const picked = await pickPdfFiles(true);
    if (picked.length === 0) return;
    setResult(null);
    setMergeFiles((prev) => {
      const seen = new Set(prev);
      return [...prev, ...picked.filter((p) => !seen.has(p))];
    });
  };

  const handlePickSplitPdf = async () => {
    const picked = await pickPdfFiles(false);
    if (picked.length === 0) return;
    const path = picked[0];
    setSplitFile(path);
    setSplitPageCount(null);
    setResult(null);
    try {
      const pages = await inspectPdf(path);
      setSplitPageCount(pages);
      setSplitRanges(pages > 1 ? `1-${Math.min(2, pages)}` : "1");
    } catch (err) {
      onNotify("error", "PDF okunamadı", String(err));
    }
  };

  const handleAddImages = async () => {
    const picked = await pickImageFiles();
    if (picked.length === 0) return;
    setResult(null);
    setImageFiles((prev) => {
      const seen = new Set(prev);
      return [...prev, ...picked.filter((p) => !seen.has(p))];
    });
  };

  const runMerge = async () => {
    if (mergeFiles.length < 2) return;
    const outDir = mergeOutDir ?? dirName(mergeFiles[0]);
    setBusy(true);
    setResult(null);
    try {
      const res = await pdfMerge(mergeFiles, outDir, mergeName);
      setResult(res);
      onNotify("success", `PDF birleştirildi (${res.page_count} sayfa)`);
    } catch (err) {
      onNotify("error", "Birleştirme başarısız", String(err));
    } finally {
      setBusy(false);
    }
  };

  const runSplit = async () => {
    if (!splitFile) return;
    setBusy(true);
    setResult(null);
    try {
      const res =
        splitMode === "range"
          ? await pdfSplitRange(splitFile, splitRanges, splitOutDir)
          : await pdfSplitAll(splitFile, splitOutDir);
      setResult(res);
      onNotify(
        "success",
        splitMode === "range"
          ? `${res.page_count} sayfa çıkarıldı`
          : `${res.output_count} ayrı PDF oluşturuldu`,
      );
    } catch (err) {
      onNotify("error", "Bölme başarısız", String(err));
    } finally {
      setBusy(false);
    }
  };

  const runImagesPdf = async () => {
    if (imageFiles.length === 0) return;
    const outDir = imagesOutDir ?? dirName(imageFiles[0]);
    setBusy(true);
    setResult(null);
    try {
      const res = await imagesToSinglePdf(
        imageFiles,
        outDir,
        imagesName,
        imagesQuality,
      );
      setResult(res);
      onNotify("success", `${res.page_count} sayfalık PDF oluşturuldu`);
    } catch (err) {
      onNotify("error", "PDF oluşturulamadı", String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4 pb-6">
      <div>
        <h2 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
          PDF Araçları
        </h2>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">
          %100 saf Rust ile harici araç gerektirmeden birleştir, böl veya görselleri tek PDF yap.
        </p>
      </div>

      {/* Mode Switcher */}
      <div className="grid grid-cols-3 gap-2 rounded-xl border border-zinc-200/90 bg-white p-1.5 dark:border-zinc-800/80 dark:bg-[#111114]">
        {[
          { id: "merge" as PdfMode, label: "PDF Birleştir", icon: FileStack },
          { id: "split" as PdfMode, label: "PDF Böl / Ayır", icon: Scissors },
          { id: "images" as PdfMode, label: "Görseller → PDF", icon: ImageIcon },
        ].map(({ id, label, icon: Icon }) => {
          const active = mode === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => {
                setMode(id);
                setResult(null);
              }}
              className={`flex items-center justify-center gap-2 rounded-lg px-2 py-2 text-xs font-medium transition ${
                active
                  ? "bg-indigo-600 text-white shadow-xs"
                  : "text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800/60 dark:hover:text-zinc-100"
              }`}
            >
              <Icon className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">{label}</span>
            </button>
          );
        })}
      </div>

      {/* MERGE PANEL */}
      {mode === "merge" && (
        <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                Birleştirilecek PDF Sırası
              </h3>
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                En az 2 PDF ekle; yukarı/aşağı oklarla sıralamayı değiştir.
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleAddMerge()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
            >
              <FilePlus2 className="h-3.5 w-3.5" />
              <span>PDF Ekle</span>
            </button>
          </div>

          {mergeFiles.length > 0 && (
            <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
              {mergeFiles.map((path, idx) => (
                <li
                  key={path}
                  className="flex items-center justify-between gap-2 px-3 py-2 text-xs"
                >
                  <div className="flex min-w-0 flex-1 items-center gap-2">
                    <span className="font-mono text-[10px] font-semibold text-zinc-400">
                      {idx + 1}.
                    </span>
                    <FileText className="h-3.5 w-3.5 shrink-0 text-rose-500" />
                    <span title={path} className="truncate font-medium text-zinc-800 dark:text-zinc-200">
                      {baseName(path)}
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={idx === 0}
                      onClick={() => moveItem(mergeFiles, setMergeFiles, idx, -1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={idx === mergeFiles.length - 1}
                      onClick={() => moveItem(mergeFiles, setMergeFiles, idx, 1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        setMergeFiles((prev) => prev.filter((_, i) => i !== idx))
                      }
                      className="rounded p-1 text-zinc-400 hover:bg-zinc-100 hover:text-zinc-700 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          )}

          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Çıktı dosya adı
              </label>
              <input
                type="text"
                value={mergeName}
                onChange={(e) => setMergeName(e.target.value)}
                placeholder="birlesik"
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Çıktı klasörü
              </label>
              <div className="flex items-center gap-2">
                <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                  {mergeOutDir ?? "İlk PDF ile aynı klasör"}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    void pickOutputDir().then((d) => {
                      if (d) setMergeOutDir(d);
                    });
                  }}
                  className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                >
                  <Folder className="h-3.5 w-3.5" />
                  <span>Seç</span>
                </button>
              </div>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={busy || mergeFiles.length < 2}
              onClick={() => void runMerge()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Play className="h-3.5 w-3.5 fill-current" />
              )}
              <span>Birleştir ({mergeFiles.length})</span>
            </button>
          </div>
        </section>
      )}

      {/* SPLIT PANEL */}
      {mode === "split" && (
        <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="min-w-0 flex-1">
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                Kaynak PDF
              </h3>
              <p className="truncate text-xs text-zinc-500 dark:text-zinc-400">
                {splitFile ? baseName(splitFile) : "Bölünecek PDF dosyasını seç."}
              </p>
            </div>
            <div className="flex items-center gap-2">
              {splitPageCount !== null && (
                <span className="rounded-full border border-indigo-500/25 bg-indigo-500/10 px-2.5 py-0.5 font-mono text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                  {splitPageCount} sayfa
                </span>
              )}
              <button
                type="button"
                onClick={() => void handlePickSplitPdf()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
              >
                <FileText className="h-3.5 w-3.5" />
                <span>PDF Seç</span>
              </button>
            </div>
          </div>

          <div className="grid gap-2 sm:grid-cols-2">
            {[
              { id: "range" as SplitMode, label: "Sayfa aralığı çıkar", desc: "Ör. 1-3, 5 → tek PDF" },
              { id: "all" as SplitMode, label: "Her sayfayı ayrı PDF yap", desc: "sayfa_01.pdf, sayfa_02.pdf..." },
            ].map((opt) => {
              const active = splitMode === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setSplitMode(opt.id)}
                  className={`rounded-lg border p-2.5 text-left transition ${
                    active
                      ? "border-indigo-500 bg-indigo-500/10 dark:border-indigo-400"
                      : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
                  }`}
                >
                  <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
                    {opt.label}
                  </p>
                  <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                    {opt.desc}
                  </p>
                </button>
              );
            })}
          </div>

          {splitMode === "range" && (
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Sayfa aralığı
              </label>
              <input
                type="text"
                value={splitRanges}
                onChange={(e) => setSplitRanges(e.target.value)}
                placeholder="Ör. 1-3, 5"
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 font-mono text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              Çıktı klasörü
            </label>
            <div className="flex items-center gap-2">
              <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                {splitOutDir ?? "Kaynak PDF ile aynı klasör"}
              </span>
              <button
                type="button"
                onClick={() => {
                  void pickOutputDir().then((d) => {
                    if (d) setSplitOutDir(d);
                  });
                }}
                className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
              >
                <Folder className="h-3.5 w-3.5" />
                <span>Seç</span>
              </button>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={busy || !splitFile || (splitMode === "range" && !splitRanges.trim())}
              onClick={() => void runSplit()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Scissors className="h-3.5 w-3.5" />
              )}
              <span>{splitMode === "range" ? "Sayfaları Çıkar" : "Tüm Sayfaları Böl"}</span>
            </button>
          </div>
        </section>
      )}

      {/* IMAGES -> SINGLE PDF PANEL */}
      {mode === "images" && (
        <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                Görsellerden Tek PDF Oluştur
              </h3>
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                Her görsel bir sayfa olur; şeffaf alanlar beyaz arka planla birleştirilir.
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleAddImages()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
            >
              <ImageIcon className="h-3.5 w-3.5" />
              <span>Görsel Ekle</span>
            </button>
          </div>

          {imageFiles.length > 0 && (
            <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
              {imageFiles.map((path, idx) => (
                <li
                  key={path}
                  className="flex items-center justify-between gap-2 px-3 py-2 text-xs"
                >
                  <div className="flex min-w-0 flex-1 items-center gap-2">
                    <span className="font-mono text-[10px] font-semibold text-zinc-400">
                      {idx + 1}.
                    </span>
                    <ImageIcon className="h-3.5 w-3.5 shrink-0 text-sky-500" />
                    <span title={path} className="truncate font-medium text-zinc-800 dark:text-zinc-200">
                      {baseName(path)}
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={idx === 0}
                      onClick={() => moveItem(imageFiles, setImageFiles, idx, -1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={idx === imageFiles.length - 1}
                      onClick={() => moveItem(imageFiles, setImageFiles, idx, 1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        setImageFiles((prev) => prev.filter((_, i) => i !== idx))
                      }
                      className="rounded p-1 text-zinc-400 hover:bg-zinc-100 hover:text-zinc-700 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          )}

          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Çıktı dosya adı
              </label>
              <input
                type="text"
                value={imagesName}
                onChange={(e) => setImagesName(e.target.value)}
                placeholder="galeri"
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Çıktı klasörü
              </label>
              <div className="flex items-center gap-2">
                <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                  {imagesOutDir ?? "İlk görselle aynı klasör"}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    void pickOutputDir().then((d) => {
                      if (d) setImagesOutDir(d);
                    });
                  }}
                  className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                >
                  <Folder className="h-3.5 w-3.5" />
                  <span>Seç</span>
                </button>
              </div>
            </div>
          </div>

          <div className="space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-zinc-700 dark:text-zinc-300">
                Gömülü görsel kalitesi
              </span>
              <span className="font-mono font-semibold text-indigo-600 dark:text-indigo-300">
                %{imagesQuality}
              </span>
            </div>
            <input
              type="range"
              min={60}
              max={100}
              step={5}
              value={imagesQuality}
              onChange={(e) => setImagesQuality(Number(e.target.value))}
              className="h-2 w-full cursor-pointer appearance-none rounded-lg bg-zinc-200 accent-indigo-600 dark:bg-zinc-800"
            />
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={busy || imageFiles.length === 0}
              onClick={() => void runImagesPdf()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Play className="h-3.5 w-3.5 fill-current" />
              )}
              <span>PDF Oluştur ({imageFiles.length})</span>
            </button>
          </div>
        </section>
      )}

      {/* Result Banner */}
      {result && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-800 dark:text-emerald-200">
          <div className="flex min-w-0 items-center gap-2.5">
            <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
            <div className="min-w-0">
              <p className="font-semibold">
                {result.output_count > 1
                  ? `${result.output_count} PDF dosyası oluşturuldu`
                  : `${result.page_count} sayfalık PDF hazır`}
              </p>
              <p className="truncate text-[11px] opacity-85">
                {result.output_path} · {formatBytes(result.output_size_bytes)} ·{" "}
                {result.duration_ms} ms
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => onReveal(result.output_files[0] ?? result.output_path)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-white/80 px-3 py-1.5 font-medium text-emerald-800 transition hover:bg-white dark:bg-zinc-900 dark:text-emerald-300 dark:hover:bg-zinc-800"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            <span>Klasörde Göster</span>
          </button>
        </div>
      )}
    </div>
  );
}
