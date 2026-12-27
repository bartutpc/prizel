import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  CheckCircle2,
  FilePlus2,
  FileStack,
  FileText,
  FileUp,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Play,
  RotateCcw,
  RotateCw,
  Scissors,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useI18n } from "../i18n";
import {
  getImageThumbnail,
  imagesToSinglePdf,
  inspectPdf,
  pdfMerge,
  pdfRotate,
  pdfSplitAll,
  pdfSplitRange,
  pickImageFiles,
  pickOutputDir,
  pickPdfFiles,
  type PdfRotationDegrees,
  type PdfToolResult,
} from "../lib/tauri";

type PdfMode = "merge" | "split" | "rotate" | "images";
type SplitMode = "range" | "all";
type RotateScope = "all" | "range";

const SUPPORTED_IMAGE_EXTS = new Set([
  "png",
  "jpg",
  "jpeg",
  "webp",
  "bmp",
  "tif",
  "tiff",
  "ico",
]);

function hasExtension(path: string, allowed: Set<string>): boolean {
  const dot = path.lastIndexOf(".");
  if (dot < 0) return false;
  return allowed.has(path.slice(dot + 1).toLowerCase());
}

interface PdfToolsPanelProps {
  defaultOutputDir: string | null;
  defaultJpegQuality: number;
  onReveal: (path: string) => void;
  onNotify: (
    kind: "success" | "error" | "warning" | "info",
    title: string,
    detail?: string,
  ) => void;
  onRegisterDropHandler?: (handler: ((paths: string[]) => void) | null) => void;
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
  onRegisterDropHandler,
}: PdfToolsPanelProps) {
  const { t, formatError, formatDuration, formatPercent } = useI18n();
  const defaultMergeName = t("pdfTools.defaultMergeName");
  const defaultImagesName = t("pdfTools.defaultImagesName");
  const [mode, setMode] = useState<PdfMode>("merge");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<PdfToolResult | null>(null);

  // Merge state
  const [mergeFiles, setMergeFiles] = useState<string[]>([]);
  const [mergeName, setMergeName] = useState(defaultMergeName);
  const [mergeOutDir, setMergeOutDir] = useState<string | null>(defaultOutputDir);

  // Split state
  const [splitFile, setSplitFile] = useState<string | null>(null);
  const [splitPageCount, setSplitPageCount] = useState<number | null>(null);
  const [splitMode, setSplitMode] = useState<SplitMode>("range");
  const [splitRanges, setSplitRanges] = useState("1-2");
  const [splitOutDir, setSplitOutDir] = useState<string | null>(defaultOutputDir);

  // Rotate state
  const [rotateFile, setRotateFile] = useState<string | null>(null);
  const [rotatePageCount, setRotatePageCount] = useState<number | null>(null);
  const [rotateDegrees, setRotateDegrees] = useState<PdfRotationDegrees>(90);
  const [rotateScope, setRotateScope] = useState<RotateScope>("all");
  const [rotateRanges, setRotateRanges] = useState("1");
  const [rotateOutDir, setRotateOutDir] = useState<string | null>(defaultOutputDir);

  // Images -> single PDF state
  const [imageFiles, setImageFiles] = useState<string[]>([]);
  const [imageThumbs, setImageThumbs] = useState<Record<string, string>>({});
  const [imagesName, setImagesName] = useState(defaultImagesName);
  const [imagesOutDir, setImagesOutDir] = useState<string | null>(defaultOutputDir);
  const [imagesQuality, setImagesQuality] = useState(defaultJpegQuality);

  const prevDefaultMergeRef = useRef(defaultMergeName);
  const prevDefaultImagesRef = useRef(defaultImagesName);
  const thumbRequestedRef = useRef<Set<string>>(new Set());
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (prevDefaultMergeRef.current !== defaultMergeName) {
      const previous = prevDefaultMergeRef.current;
      prevDefaultMergeRef.current = defaultMergeName;
      setMergeName((curr) => (curr === previous ? defaultMergeName : curr));
    }
  }, [defaultMergeName]);

  useEffect(() => {
    if (prevDefaultImagesRef.current !== defaultImagesName) {
      const previous = prevDefaultImagesRef.current;
      prevDefaultImagesRef.current = defaultImagesName;
      setImagesName((curr) => (curr === previous ? defaultImagesName : curr));
    }
  }, [defaultImagesName]);

  const loadThumb = useCallback((path: string) => {
    if (thumbRequestedRef.current.has(path)) return;
    thumbRequestedRef.current.add(path);
    void getImageThumbnail(path)
      .then((dataUrl) => {
        if (mountedRef.current) {
          setImageThumbs((prev) => ({ ...prev, [path]: dataUrl }));
        }
      })
      .catch(() => {
        // Fallback icon stays visible
      });
  }, []);

  const loadSplitPdf = useCallback(
    async (path: string) => {
      setSplitFile(path);
      setSplitPageCount(null);
      setResult(null);
      try {
        const pages = await inspectPdf(path);
        if (!mountedRef.current) return;
        setSplitPageCount(pages);
        setSplitRanges(pages > 1 ? `1-${Math.min(2, pages)}` : "1");
      } catch (err) {
        onNotify("error", t("pdfTools.toastReadError"), formatError(err));
      }
    },
    [formatError, onNotify, t],
  );

  const loadRotatePdf = useCallback(
    async (path: string) => {
      setRotateFile(path);
      setRotatePageCount(null);
      setResult(null);
      try {
        const pages = await inspectPdf(path);
        if (!mountedRef.current) return;
        setRotatePageCount(pages);
        setRotateRanges(pages > 1 ? `1-${Math.min(2, pages)}` : "1");
      } catch (err) {
        onNotify("error", t("pdfTools.toastReadError"), formatError(err));
      }
    },
    [formatError, onNotify, t],
  );

  const handleDropPaths = useCallback(
    (paths: string[]) => {
      if (paths.length === 0) return;
      if (mode === "merge") {
        const pdfs = paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
        const skipped = paths.length - pdfs.length;
        if (pdfs.length > 0) {
          setResult(null);
          setMergeFiles((prev) => {
            const seen = new Set(prev);
            return [...prev, ...pdfs.filter((p) => !seen.has(p))];
          });
          onNotify("info", t("pdfTools.dropPdfAdded", { count: pdfs.length }));
        }
        if (skipped > 0) {
          onNotify("warning", t("pdfTools.dropNonPdfWarning"));
        }
      } else if (mode === "split") {
        const pdf = paths.find((p) => p.toLowerCase().endsWith(".pdf"));
        if (pdf) {
          void loadSplitPdf(pdf);
        } else {
          onNotify("warning", t("pdfTools.dropNonPdfWarning"));
        }
      } else if (mode === "rotate") {
        const pdf = paths.find((p) => p.toLowerCase().endsWith(".pdf"));
        if (pdf) {
          void loadRotatePdf(pdf);
        } else {
          onNotify("warning", t("pdfTools.dropNonPdfWarning"));
        }
      } else {
        const imgs = paths.filter((p) => hasExtension(p, SUPPORTED_IMAGE_EXTS));
        const skipped = paths.length - imgs.length;
        if (imgs.length > 0) {
          setResult(null);
          setImageFiles((prev) => {
            const seen = new Set(prev);
            return [...prev, ...imgs.filter((p) => !seen.has(p))];
          });
          for (const p of imgs) {
            loadThumb(p);
          }
          onNotify("info", t("pdfTools.dropImagesAdded", { count: imgs.length }));
        }
        if (skipped > 0) {
          onNotify("warning", t("pdfTools.dropNonImageWarning"));
        }
      }
    },
    [loadRotatePdf, loadSplitPdf, loadThumb, mode, onNotify, t],
  );

  useEffect(() => {
    if (!onRegisterDropHandler) return;
    onRegisterDropHandler(handleDropPaths);
    return () => onRegisterDropHandler(null);
  }, [handleDropPaths, onRegisterDropHandler]);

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
    const picked = await pickPdfFiles(true, {
      title: t("dialogs.pickPdfMultiTitle"),
      filterName: t("dialogs.filterPdf"),
    });
    if (picked.length === 0) return;
    setResult(null);
    setMergeFiles((prev) => {
      const seen = new Set(prev);
      return [...prev, ...picked.filter((p) => !seen.has(p))];
    });
  };

  const handlePickSplitPdf = async () => {
    const picked = await pickPdfFiles(false, {
      title: t("dialogs.pickPdfSingleTitle"),
      filterName: t("dialogs.filterPdf"),
    });
    if (picked.length === 0) return;
    await loadSplitPdf(picked[0]);
  };

  const handlePickRotatePdf = async () => {
    const picked = await pickPdfFiles(false, {
      title: t("dialogs.pickPdfSingleTitle"),
      filterName: t("dialogs.filterPdf"),
    });
    if (picked.length === 0) return;
    await loadRotatePdf(picked[0]);
  };

  const handleAddImages = async () => {
    const picked = await pickImageFiles({
      title: t("dialogs.pickImagesTitle"),
      filterName: t("dialogs.filterImages"),
    });
    if (picked.length === 0) return;
    setResult(null);
    setImageFiles((prev) => {
      const seen = new Set(prev);
      return [...prev, ...picked.filter((p) => !seen.has(p))];
    });
    for (const p of picked) {
      loadThumb(p);
    }
  };

  const runMerge = async () => {
    if (mergeFiles.length < 2) return;
    const outDir = mergeOutDir ?? dirName(mergeFiles[0]);
    setBusy(true);
    setResult(null);
    try {
      const res = await pdfMerge(
        mergeFiles,
        outDir,
        mergeName.trim() || defaultMergeName,
      );
      setResult(res);
      onNotify("success", t("pdfTools.toastMerged", { count: res.page_count }));
    } catch (err) {
      onNotify("error", t("pdfTools.toastMergeError"), formatError(err));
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
          ? t("pdfTools.toastExtracted", { count: res.page_count })
          : t("pdfTools.toastSplitAll", { count: res.output_count }),
      );
    } catch (err) {
      onNotify("error", t("pdfTools.toastSplitError"), formatError(err));
    } finally {
      setBusy(false);
    }
  };

  const runRotate = async () => {
    if (!rotateFile) return;
    setBusy(true);
    setResult(null);
    try {
      const res = await pdfRotate(
        rotateFile,
        rotateDegrees,
        rotateScope === "range" ? rotateRanges : null,
        rotateOutDir,
      );
      setResult(res);
      onNotify(
        "success",
        t("pdfTools.toastRotated", {
          count: res.page_count,
          degrees: rotateDegrees,
        }),
      );
    } catch (err) {
      onNotify("error", t("pdfTools.toastRotateError"), formatError(err));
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
        imagesName.trim() || defaultImagesName,
        imagesQuality,
      );
      setResult(res);
      onNotify(
        "success",
        t("pdfTools.toastImagesCreated", { count: res.page_count }),
      );
    } catch (err) {
      onNotify("error", t("pdfTools.toastImagesError"), formatError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDropzoneKeyDown = (
    event: KeyboardEvent<HTMLDivElement>,
    action: () => void,
  ) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      action();
    }
  };

  return (
    <div className="flex flex-1 flex-col gap-4 pb-6">
      <div>
        <h2 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
          {t("pdfTools.title")}
        </h2>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">
          {t("pdfTools.subtitle")}
        </p>
      </div>

      {/* Mode Switcher */}
      <div className="grid grid-cols-2 gap-2 rounded-xl border border-zinc-200/90 bg-white p-1.5 dark:border-zinc-800/80 dark:bg-[#111114] sm:grid-cols-4">
        {[
          { id: "merge" as PdfMode, label: t("pdfTools.modeMerge"), icon: FileStack },
          { id: "split" as PdfMode, label: t("pdfTools.modeSplit"), icon: Scissors },
          { id: "rotate" as PdfMode, label: t("pdfTools.modeRotate"), icon: RotateCw },
          { id: "images" as PdfMode, label: t("pdfTools.modeImages"), icon: ImageIcon },
        ].map(({ id, label, icon: Icon }) => {
          const active = mode === id;
          const arrowParts = label.includes("→")
            ? label.split("→").map((part) => part.trim())
            : null;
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
              {arrowParts && arrowParts.length === 2 ? (
                <span className="inline-flex items-center gap-1 truncate">
                  <span>{arrowParts[0]}</span>
                  <ArrowRight className="h-3 w-3 shrink-0 opacity-80" />
                  <span>{arrowParts[1]}</span>
                </span>
              ) : (
                <span className="truncate">{label}</span>
              )}
            </button>
          );
        })}
      </div>

      {/* MERGE PANEL */}
      {mode === "merge" && (
        <section
          className={`flex flex-col gap-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114] ${
            mergeFiles.length === 0 ? "flex-1" : ""
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                {t("pdfTools.mergeTitle")}
              </h3>
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.mergeDesc")}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleAddMerge()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
            >
              <FilePlus2 className="h-3.5 w-3.5" />
              <span>{t("pdfTools.addPdf")}</span>
            </button>
          </div>

          {mergeFiles.length === 0 ? (
            <div
              role="button"
              tabIndex={0}
              onClick={() => void handleAddMerge()}
              onKeyDown={(e) => handleDropzoneKeyDown(e, () => void handleAddMerge())}
              className="flex min-h-[200px] flex-1 cursor-pointer flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-zinc-50/50 px-4 py-8 text-center transition hover:border-indigo-400/70 hover:bg-indigo-50/20 dark:border-zinc-800 dark:bg-zinc-950/40 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/[0.04]"
            >
              <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-zinc-200 bg-white text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                <FileUp className="h-5 w-5" />
              </div>
              <p className="mt-3 text-xs font-semibold text-zinc-800 dark:text-zinc-200">
                {t("pdfTools.mergeEmptyTitle")}
              </p>
              <p className="mt-1 max-w-sm text-[11px] text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.mergeEmptyHint")}
              </p>
            </div>
          ) : (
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
                      title={t("pdfTools.moveUp")}
                      aria-label={t("pdfTools.moveUp")}
                      onClick={() => moveItem(mergeFiles, setMergeFiles, idx, -1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={idx === mergeFiles.length - 1}
                      title={t("pdfTools.moveDown")}
                      aria-label={t("pdfTools.moveDown")}
                      onClick={() => moveItem(mergeFiles, setMergeFiles, idx, 1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title={t("fileList.removeTitle")}
                      aria-label={t("fileList.removeTitle")}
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
                {t("pdfTools.outputFileName")}
              </label>
              <input
                type="text"
                value={mergeName}
                onChange={(e) => setMergeName(e.target.value)}
                placeholder={defaultMergeName}
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                {t("pdfTools.outputDir")}
              </label>
              <div className="flex items-center gap-2">
                <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                  {mergeOutDir ?? t("pdfTools.mergeSameDir")}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    void pickOutputDir(t("dialogs.pickOutputDirTitle")).then((d) => {
                      if (d) setMergeOutDir(d);
                    });
                  }}
                  className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                >
                  <Folder className="h-3.5 w-3.5" />
                  <span>{t("common.choose")}</span>
                </button>
                {mergeOutDir && (
                  <button
                    type="button"
                    onClick={() => setMergeOutDir(null)}
                    title={t("common.returnToSourceDir")}
                    aria-label={t("common.returnToSourceDir")}
                    className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                  </button>
                )}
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
              <span>{t("pdfTools.mergeAction", { count: mergeFiles.length })}</span>
            </button>
          </div>
        </section>
      )}

      {/* SPLIT PANEL */}
      {mode === "split" && (
        <section
          className={`flex flex-col gap-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114] ${
            !splitFile ? "flex-1" : ""
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="min-w-0 flex-1">
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                {t("pdfTools.splitSourceTitle")}
              </h3>
              <p className="truncate text-xs text-zinc-500 dark:text-zinc-400">
                {splitFile ? baseName(splitFile) : t("pdfTools.splitSourceEmpty")}
              </p>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handlePickSplitPdf()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
              >
                <FileText className="h-3.5 w-3.5" />
                <span>{t("pdfTools.pickPdf")}</span>
              </button>
            </div>
          </div>

          {!splitFile ? (
            <div
              role="button"
              tabIndex={0}
              onClick={() => void handlePickSplitPdf()}
              onKeyDown={(e) => handleDropzoneKeyDown(e, () => void handlePickSplitPdf())}
              className="flex min-h-[200px] flex-1 cursor-pointer flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-zinc-50/50 px-4 py-8 text-center transition hover:border-indigo-400/70 hover:bg-indigo-50/20 dark:border-zinc-800 dark:bg-zinc-950/40 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/[0.04]"
            >
              <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-zinc-200 bg-white text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                <FileUp className="h-5 w-5" />
              </div>
              <p className="mt-3 text-xs font-semibold text-zinc-800 dark:text-zinc-200">
                {t("pdfTools.splitEmptyTitle")}
              </p>
              <p className="mt-1 max-w-sm text-[11px] text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.splitEmptyHint")}
              </p>
            </div>
          ) : (
            <div className="flex items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50/70 px-3 py-2 text-xs dark:border-zinc-800 dark:bg-zinc-950/60">
              <div className="flex min-w-0 flex-1 items-center gap-2">
                <FileText className="h-3.5 w-3.5 shrink-0 text-rose-500" />
                <span
                  title={splitFile}
                  className="truncate font-medium text-zinc-800 dark:text-zinc-200"
                >
                  {baseName(splitFile)}
                </span>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                {splitPageCount !== null && (
                  <span className="rounded-full border border-indigo-500/25 bg-indigo-500/10 px-2.5 py-0.5 font-mono text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                    {t("common.pageCount", { count: splitPageCount })}
                  </span>
                )}
                <button
                  type="button"
                  title={t("fileList.removeTitle")}
                  aria-label={t("fileList.removeTitle")}
                  onClick={() => {
                    setSplitFile(null);
                    setSplitPageCount(null);
                    setResult(null);
                  }}
                  className="rounded p-1 text-zinc-400 hover:bg-zinc-200/70 hover:text-zinc-700 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}

          <div className="grid gap-2 sm:grid-cols-2">
            {[
              { id: "range" as SplitMode, label: t("pdfTools.splitRangeTitle"), desc: t("pdfTools.splitRangeDesc") },
              { id: "all" as SplitMode, label: t("pdfTools.splitAllTitle"), desc: t("pdfTools.splitAllDesc") },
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
                {t("pdfTools.splitRangeLabel")}
              </label>
              <input
                type="text"
                value={splitRanges}
                onChange={(e) => setSplitRanges(e.target.value)}
                placeholder={t("pdfTools.splitRangePlaceholder")}
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 font-mono text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("pdfTools.outputDir")}
            </label>
            <div className="flex items-center gap-2">
              <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                {splitOutDir ?? t("pdfTools.splitSameDir")}
              </span>
              <button
                type="button"
                onClick={() => {
                  void pickOutputDir(t("dialogs.pickOutputDirTitle")).then((d) => {
                    if (d) setSplitOutDir(d);
                  });
                }}
                className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
              >
                <Folder className="h-3.5 w-3.5" />
                <span>{t("common.choose")}</span>
              </button>
              {splitOutDir && (
                <button
                  type="button"
                  onClick={() => setSplitOutDir(null)}
                  title={t("common.returnToSourceDir")}
                  aria-label={t("common.returnToSourceDir")}
                  className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                </button>
              )}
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
              <span>
                {splitMode === "range"
                  ? t("pdfTools.splitActionRange")
                  : t("pdfTools.splitActionAll")}
              </span>
            </button>
          </div>
        </section>
      )}

      {/* ROTATE PANEL */}
      {mode === "rotate" && (
        <section
          className={`flex flex-col gap-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114] ${
            !rotateFile ? "flex-1" : ""
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="min-w-0 flex-1">
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                {t("pdfTools.rotateSourceTitle")}
              </h3>
              <p className="truncate text-xs text-zinc-500 dark:text-zinc-400">
                {rotateFile ? baseName(rotateFile) : t("pdfTools.rotateSourceEmpty")}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handlePickRotatePdf()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
            >
              <FileText className="h-3.5 w-3.5" />
              <span>{t("pdfTools.pickPdf")}</span>
            </button>
          </div>

          {!rotateFile ? (
            <div
              role="button"
              tabIndex={0}
              onClick={() => void handlePickRotatePdf()}
              onKeyDown={(e) => handleDropzoneKeyDown(e, () => void handlePickRotatePdf())}
              className="flex min-h-[200px] flex-1 cursor-pointer flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-zinc-50/50 px-4 py-8 text-center transition hover:border-indigo-400/70 hover:bg-indigo-50/20 dark:border-zinc-800 dark:bg-zinc-950/40 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/[0.04]"
            >
              <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-zinc-200 bg-white text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                <RotateCw className="h-5 w-5" />
              </div>
              <p className="mt-3 text-xs font-semibold text-zinc-800 dark:text-zinc-200">
                {t("pdfTools.rotateEmptyTitle")}
              </p>
              <p className="mt-1 max-w-sm text-[11px] text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.rotateEmptyHint")}
              </p>
            </div>
          ) : (
            <div className="flex items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50/70 px-3 py-2 text-xs dark:border-zinc-800 dark:bg-zinc-950/60">
              <div className="flex min-w-0 flex-1 items-center gap-2">
                <FileText className="h-3.5 w-3.5 shrink-0 text-rose-500" />
                <span
                  title={rotateFile}
                  className="truncate font-medium text-zinc-800 dark:text-zinc-200"
                >
                  {baseName(rotateFile)}
                </span>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                {rotatePageCount !== null && (
                  <span className="rounded-full border border-indigo-500/25 bg-indigo-500/10 px-2.5 py-0.5 font-mono text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
                    {t("common.pageCount", { count: rotatePageCount })}
                  </span>
                )}
                <button
                  type="button"
                  title={t("fileList.removeTitle")}
                  aria-label={t("fileList.removeTitle")}
                  onClick={() => {
                    setRotateFile(null);
                    setRotatePageCount(null);
                    setResult(null);
                  }}
                  className="rounded p-1 text-zinc-400 hover:bg-zinc-200/70 hover:text-zinc-700 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("pdfTools.rotateAngleLabel")}
            </label>
            <div className="grid grid-cols-3 gap-2">
              {(
                [
                  { deg: 90 as PdfRotationDegrees, label: t("pdfTools.rotate90") },
                  { deg: 180 as PdfRotationDegrees, label: t("pdfTools.rotate180") },
                  { deg: 270 as PdfRotationDegrees, label: t("pdfTools.rotate270") },
                ] as const
              ).map(({ deg, label }) => {
                const active = rotateDegrees === deg;
                return (
                  <button
                    key={deg}
                    type="button"
                    onClick={() => setRotateDegrees(deg)}
                    className={`rounded-lg border p-2.5 text-center text-xs font-medium transition ${
                      active
                        ? "border-indigo-500 bg-indigo-500/10 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                        : "border-zinc-200 bg-zinc-50 text-zinc-700 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:text-zinc-300 dark:hover:border-zinc-700"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="grid gap-2 sm:grid-cols-2">
            {[
              {
                id: "all" as RotateScope,
                label: t("pdfTools.rotateScopeAllTitle"),
                desc: t("pdfTools.rotateScopeAllDesc"),
              },
              {
                id: "range" as RotateScope,
                label: t("pdfTools.rotateScopeRangeTitle"),
                desc: t("pdfTools.rotateScopeRangeDesc"),
              },
            ].map((opt) => {
              const active = rotateScope === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setRotateScope(opt.id)}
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

          {rotateScope === "range" && (
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                {t("pdfTools.splitRangeLabel")}
              </label>
              <input
                type="text"
                value={rotateRanges}
                onChange={(e) => setRotateRanges(e.target.value)}
                placeholder={t("pdfTools.splitRangePlaceholder")}
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 font-mono text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
          )}

          <div>
            <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("pdfTools.outputDir")}
            </label>
            <div className="flex items-center gap-2">
              <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                {rotateOutDir ?? t("pdfTools.splitSameDir")}
              </span>
              <button
                type="button"
                onClick={() => {
                  void pickOutputDir(t("dialogs.pickOutputDirTitle")).then((d) => {
                    if (d) setRotateOutDir(d);
                  });
                }}
                className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
              >
                <Folder className="h-3.5 w-3.5" />
                <span>{t("common.choose")}</span>
              </button>
              {rotateOutDir && (
                <button
                  type="button"
                  onClick={() => setRotateOutDir(null)}
                  title={t("common.returnToSourceDir")}
                  aria-label={t("common.returnToSourceDir")}
                  className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={busy || !rotateFile || (rotateScope === "range" && !rotateRanges.trim())}
              onClick={() => void runRotate()}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <RotateCw className="h-3.5 w-3.5" />
              )}
              <span>{t("pdfTools.rotateAction", { degrees: rotateDegrees })}</span>
            </button>
          </div>
        </section>
      )}

      {/* IMAGES -> SINGLE PDF PANEL */}
      {mode === "images" && (
        <section
          className={`flex flex-col gap-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114] ${
            imageFiles.length === 0 ? "flex-1" : ""
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
                {t("pdfTools.imagesTitle")}
              </h3>
              <p className="text-xs text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.imagesDesc")}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleAddImages()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:hover:bg-zinc-800"
            >
              <ImageIcon className="h-3.5 w-3.5" />
              <span>{t("pdfTools.addImages")}</span>
            </button>
          </div>

          {imageFiles.length === 0 ? (
            <div
              role="button"
              tabIndex={0}
              onClick={() => void handleAddImages()}
              onKeyDown={(e) => handleDropzoneKeyDown(e, () => void handleAddImages())}
              className="flex min-h-[200px] flex-1 cursor-pointer flex-col items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-zinc-50/50 px-4 py-8 text-center transition hover:border-indigo-400/70 hover:bg-indigo-50/20 dark:border-zinc-800 dark:bg-zinc-950/40 dark:hover:border-indigo-500/40 dark:hover:bg-indigo-500/[0.04]"
            >
              <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-zinc-200 bg-white text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                <ImageIcon className="h-5 w-5" />
              </div>
              <p className="mt-3 text-xs font-semibold text-zinc-800 dark:text-zinc-200">
                {t("pdfTools.imagesEmptyTitle")}
              </p>
              <p className="mt-1 max-w-sm text-[11px] text-zinc-500 dark:text-zinc-400">
                {t("pdfTools.imagesEmptyHint")}
              </p>
            </div>
          ) : (
            <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
              {imageFiles.map((path, idx) => (
                <li
                  key={path}
                  className="flex items-center justify-between gap-2 px-3 py-2 text-xs"
                >
                  <div className="flex min-w-0 flex-1 items-center gap-2.5">
                    <span className="w-4 shrink-0 font-mono text-[10px] font-semibold text-zinc-400">
                      {idx + 1}.
                    </span>
                    <div className="checkerboard flex h-8 w-8 shrink-0 items-center justify-center overflow-hidden rounded border border-zinc-200/90 dark:border-zinc-800">
                      {imageThumbs[path] ? (
                        <img
                          src={imageThumbs[path]}
                          alt={baseName(path)}
                          className="h-full w-full object-cover"
                        />
                      ) : (
                        <ImageIcon className="h-3.5 w-3.5 text-sky-500/80" />
                      )}
                    </div>
                    <span title={path} className="truncate font-medium text-zinc-800 dark:text-zinc-200">
                      {baseName(path)}
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={idx === 0}
                      title={t("pdfTools.moveUp")}
                      aria-label={t("pdfTools.moveUp")}
                      onClick={() => moveItem(imageFiles, setImageFiles, idx, -1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={idx === imageFiles.length - 1}
                      title={t("pdfTools.moveDown")}
                      aria-label={t("pdfTools.moveDown")}
                      onClick={() => moveItem(imageFiles, setImageFiles, idx, 1)}
                      className="rounded p-1 text-zinc-500 hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title={t("fileList.removeTitle")}
                      aria-label={t("fileList.removeTitle")}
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
                {t("pdfTools.outputFileName")}
              </label>
              <input
                type="text"
                value={imagesName}
                onChange={(e) => setImagesName(e.target.value)}
                placeholder={defaultImagesName}
                className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 text-xs text-zinc-900 outline-none focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
                {t("pdfTools.outputDir")}
              </label>
              <div className="flex items-center gap-2">
                <span className="flex-1 truncate rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                  {imagesOutDir ?? t("pdfTools.imagesSameDir")}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    void pickOutputDir(t("dialogs.pickOutputDirTitle")).then((d) => {
                      if (d) setImagesOutDir(d);
                    });
                  }}
                  className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                >
                  <Folder className="h-3.5 w-3.5" />
                  <span>{t("common.choose")}</span>
                </button>
                {imagesOutDir && (
                  <button
                    type="button"
                    onClick={() => setImagesOutDir(null)}
                    title={t("common.returnToSourceDir")}
                    aria-label={t("common.returnToSourceDir")}
                    className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
            </div>
          </div>

          <div className="space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-zinc-700 dark:text-zinc-300">
                {t("pdfTools.embeddedQuality")}
              </span>
              <span className="font-mono font-semibold text-indigo-600 dark:text-indigo-300">
                {formatPercent(imagesQuality)}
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
              <span>{t("pdfTools.createPdfAction", { count: imageFiles.length })}</span>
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
                  ? t("pdfTools.resultFilesCreated", { count: result.output_count })
                  : t("pdfTools.resultPagesReady", { count: result.page_count })}
              </p>
              <p className="truncate text-[11px] opacity-85">
                {result.output_path} · {formatBytes(result.output_size_bytes)} ·{" "}
                {formatDuration(result.duration_ms)}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => onReveal(result.output_files[0] ?? result.output_path)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-white/80 px-3 py-1.5 font-medium text-emerald-800 transition hover:bg-white dark:bg-zinc-900 dark:text-emerald-300 dark:hover:bg-zinc-800"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            <span>{t("common.showInFolder")}</span>
          </button>
        </div>
      )}
    </div>
  );
}
