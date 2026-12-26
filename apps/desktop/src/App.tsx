import {
  AlertTriangle,
  Folder,
  Play,
  RotateCcw,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { BulkTargetBar } from "./components/BulkTargetBar";
import { DropZone } from "./components/DropZone";
import { EngineBar, type AppTab } from "./components/EngineBar";
import { FileList, type QueueRow } from "./components/FileList";
import { HistoryPanel } from "./components/HistoryPanel";
import { SettingsPanel } from "./components/SettingsPanel";
import {
  cancelAll,
  cancelJob,
  cleanupTemp,
  clearHistory,
  getConfig,
  getConfigPath,
  getEngines,
  getHistory,
  inspectFiles,
  onHistoryUpdated,
  onJobUpdated,
  onNativeFileDrop,
  onQueueFinished,
  pickFiles,
  pickOutputDir,
  refreshEngines,
  removeHistoryItem,
  resetConfig,
  revealFile,
  saveConfig,
  startQueue,
  type AppConfig,
  type EngineInfo,
  type Format,
  type FormatCategory,
  type HistoryEntry,
  type JobItemInput,
  type ThemeMode,
} from "./lib/tauri";

const DEFAULT_CONFIG: AppConfig = {
  theme: "dark",
  default_output_dir: null,
  conflict_policy: "rename",
  jpeg_quality: 85,
  pdf_render_dpi: 150,
  multi_page_pdf_mode: "subfolder",
  timeout_secs: 120,
  max_concurrency: 4,
};

function applyThemeClass(theme: ThemeMode) {
  const root = document.documentElement;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const useDark = theme === "dark" || (theme === "system" && prefersDark);
  root.classList.toggle("dark", useDark);
}

function pickDefaultTarget(targets: QueueRow["targets"]): Format | null {
  const firstAvailable = targets.find((t) => t.available);
  return firstAvailable ? firstAvailable.format : null;
}

export default function App() {
  const [activeTab, setActiveTab] = useState<AppTab>("convert");
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [configPath, setConfigPath] = useState("");
  const [savedNotice, setSavedNotice] = useState(false);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [engines, setEngines] = useState<EngineInfo[]>([]);
  const [refreshingEngines, setRefreshingEngines] = useState(false);
  const [rows, setRows] = useState<QueueRow[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  const [outputDir, setOutputDir] = useState<string | null>(null);
  const [queueRunning, setQueueRunning] = useState(false);
  const rowCounter = useRef(0);
  const savedTimer = useRef<number | null>(null);

  const flashSaved = useCallback(() => {
    setSavedNotice(true);
    if (savedTimer.current !== null) {
      window.clearTimeout(savedTimer.current);
    }
    savedTimer.current = window.setTimeout(() => setSavedNotice(false), 1800);
  }, []);

  const addPaths = useCallback(async (paths: string[]) => {
    if (paths.length === 0) return;
    const inspected = await inspectFiles(paths);
    const nextWarnings: string[] = [];
    const nextRows: QueueRow[] = [];

    for (const file of inspected) {
      if (file.error || !file.format || !file.format_label || !file.category) {
        nextWarnings.push(
          `${file.file_name}: ${file.error ?? "Desteklenmeyen dosya"}`,
        );
        continue;
      }

      rowCounter.current += 1;
      nextRows.push({
        id: `job-${rowCounter.current}-${Date.now()}`,
        path: file.path,
        fileName: file.file_name,
        sizeBytes: file.size_bytes,
        category: file.category,
        sourceFormat: file.format,
        sourceLabel: file.format_label,
        targets: file.targets,
        targetFormat: pickDefaultTarget(file.targets),
        jpegQualityOverride: null,
        dpiOverride: null,
        status: { state: "idle" },
      });
    }

    if (nextWarnings.length > 0) {
      setWarnings(nextWarnings);
    }
    if (nextRows.length > 0) {
      setActiveTab("convert");
      setRows((prev) => {
        const existing = new Set(prev.map((r) => r.path));
        const unique = nextRows.filter((r) => !existing.has(r.path));
        return [...prev, ...unique];
      });
    }
  }, []);

  useEffect(() => {
    applyThemeClass(config.theme);
    if (config.theme !== "system") return;

    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => applyThemeClass("system");
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, [config.theme]);

  useEffect(() => {
    let active = true;
    const cleanups: Array<() => void> = [];

    void getEngines().then((list) => {
      if (active) setEngines(list);
    });

    void getConfig().then((loaded) => {
      if (!active) return;
      setConfig(loaded);
      setOutputDir(loaded.default_output_dir);
    });

    void getConfigPath().then((path) => {
      if (active) setConfigPath(path);
    });

    void getHistory().then((entries) => {
      if (active) setHistory(entries);
    });

    void onNativeFileDrop({
      onDragChange: (isOver) => {
        if (active) setDragging(isOver);
      },
      onDrop: (paths) => {
        if (active) void addPaths(paths);
      },
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void onJobUpdated((update) => {
      if (!active) return;
      setRows((prev) =>
        prev.map((row) =>
          row.id === update.job_id ? { ...row, status: update.status } : row,
        ),
      );
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void onHistoryUpdated((entries) => {
      if (active) setHistory(entries);
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void onQueueFinished(() => {
      if (active) setQueueRunning(false);
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    return () => {
      active = false;
      if (savedTimer.current !== null) {
        window.clearTimeout(savedTimer.current);
      }
      for (const cleanup of cleanups) cleanup();
    };
  }, [addPaths]);

  const handleUpdateConfig = async (patch: Partial<AppConfig>) => {
    const next = { ...config, ...patch };
    setConfig(next);
    if ("default_output_dir" in patch) {
      setOutputDir(patch.default_output_dir ?? null);
    }
    try {
      const saved = await saveConfig(next);
      setConfig(saved);
      flashSaved();
    } catch (err) {
      setWarnings([`Ayarlar kaydedilemedi: ${String(err)}`]);
    }
  };

  const handleResetDefaults = async () => {
    try {
      const saved = await resetConfig();
      setConfig(saved);
      setOutputDir(saved.default_output_dir);
      flashSaved();
    } catch (err) {
      setWarnings([`Ayarlar sıfırlanamadı: ${String(err)}`]);
    }
  };

  const handleRefreshEngines = async () => {
    setRefreshingEngines(true);
    try {
      const fresh = await refreshEngines();
      setEngines(fresh);
      if (rows.length > 0 && !queueRunning) {
        const inspected = await inspectFiles(rows.map((r) => r.path));
        setRows((prev) =>
          prev.map((row) => {
            const match = inspected.find((f) => f.path === row.path);
            if (!match || !match.format) return row;
            const stillValid = match.targets.some(
              (t) => t.format === row.targetFormat && t.available,
            );
            return {
              ...row,
              targets: match.targets,
              targetFormat: stillValid
                ? row.targetFormat
                : pickDefaultTarget(match.targets),
            };
          }),
        );
      }
    } finally {
      setRefreshingEngines(false);
    }
  };

  const handleApplyCategoryTarget = (category: FormatCategory, target: Format) => {
    setRows((prev) =>
      prev.map((row) => {
        if (row.category !== category || row.sourceFormat === target) {
          return row;
        }
        const supported = row.targets.some(
          (t) => t.format === target && t.available,
        );
        if (!supported) return row;
        return {
          ...row,
          targetFormat: target,
          status: { state: "idle" },
        };
      }),
    );
  };

  const handleRemoveHistory = async (id: string) => {
    try {
      const updated = await removeHistoryItem(id);
      setHistory(updated);
    } catch (err) {
      setWarnings([`Geçmiş kaydı silinemedi: ${String(err)}`]);
    }
  };

  const handleClearHistory = async () => {
    try {
      await clearHistory();
      setHistory([]);
    } catch (err) {
      setWarnings([`Geçmiş temizlenemedi: ${String(err)}`]);
    }
  };

  const handlePickFiles = async () => {
    const selected = await pickFiles();
    await addPaths(selected);
  };

  const handlePickOutputDir = async () => {
    const dir = await pickOutputDir();
    if (dir) setOutputDir(dir);
  };

  const handlePickDefaultOutputDir = async () => {
    const dir = await pickOutputDir();
    if (dir) await handleUpdateConfig({ default_output_dir: dir });
  };

  const handleStart = async () => {
    const runnable = rows.filter(
      (r) =>
        r.targetFormat !== null &&
        r.targets.some((t) => t.format === r.targetFormat && t.available) &&
        (r.status.state === "idle" ||
          r.status.state === "failed" ||
          r.status.state === "cancelled"),
    );

    if (runnable.length === 0) return;

    const runnableIds = new Set(runnable.map((r) => r.id));
    setRows((prev) =>
      prev.map((row) =>
        runnableIds.has(row.id) ? { ...row, status: { state: "queued" } } : row,
      ),
    );
    setQueueRunning(true);
    setWarnings([]);

    const items: JobItemInput[] = runnable.map((r) => ({
      id: r.id,
      input_path: r.path,
      target_format: r.targetFormat!,
      options:
        r.jpegQualityOverride !== null || r.dpiOverride !== null
          ? {
              jpeg_quality: r.jpegQualityOverride ?? config.jpeg_quality,
              pdf_render_dpi: r.dpiOverride ?? config.pdf_render_dpi,
              conflict_policy: config.conflict_policy,
              multi_page_pdf_mode: config.multi_page_pdf_mode,
            }
          : undefined,
    }));

    try {
      await startQueue(items, outputDir);
    } catch (err) {
      setQueueRunning(false);
      setWarnings([String(err)]);
    }
  };

  const runnableCount = rows.filter(
    (r) =>
      r.targetFormat !== null &&
      r.targets.some((t) => t.format === r.targetFormat && t.available) &&
      (r.status.state === "idle" ||
        r.status.state === "failed" ||
        r.status.state === "cancelled"),
  ).length;

  return (
    <div className="flex min-h-screen flex-col bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
      <EngineBar
        activeTab={activeTab}
        historyCount={history.length}
        onTabChange={setActiveTab}
      />

      <main className="mx-auto flex w-full max-w-4xl flex-1 flex-col px-4 py-5 sm:px-6">
        {warnings.length > 0 && (
          <div className="mb-4 flex items-start justify-between gap-3 rounded-xl border border-amber-500/40 bg-amber-500/10 px-3.5 py-2.5 text-xs text-amber-800 dark:border-amber-500/30 dark:text-amber-200">
            <div className="flex items-start gap-2">
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-500 dark:text-amber-400" />
              <ul className="space-y-0.5">
                {warnings.map((w, i) => (
                  <li key={i}>{w}</li>
                ))}
              </ul>
            </div>
            <button
              type="button"
              onClick={() => setWarnings([])}
              className="rounded p-0.5 text-amber-700/80 hover:text-amber-900 dark:text-amber-300/80 dark:hover:text-amber-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {activeTab === "convert" && (
          <>
            <DropZone
              compact={rows.length > 0}
              dragging={dragging}
              disabled={queueRunning}
              onPickFiles={() => void handlePickFiles()}
            />

            <BulkTargetBar
              rows={rows}
              queueRunning={queueRunning}
              onApplyCategory={handleApplyCategoryTarget}
            />

            <FileList
              rows={rows}
              queueRunning={queueRunning}
              defaultQuality={config.jpeg_quality}
              defaultDpi={config.pdf_render_dpi}
              onTargetChange={(id, format) =>
                setRows((prev) =>
                  prev.map((row) =>
                    row.id === id
                      ? { ...row, targetFormat: format, status: { state: "idle" } }
                      : row,
                  ),
                )
              }
              onQualityChange={(id, quality) =>
                setRows((prev) =>
                  prev.map((row) =>
                    row.id === id
                      ? {
                          ...row,
                          jpegQualityOverride: quality,
                          status: { state: "idle" },
                        }
                      : row,
                  ),
                )
              }
              onDpiChange={(id, dpi) =>
                setRows((prev) =>
                  prev.map((row) =>
                    row.id === id
                      ? { ...row, dpiOverride: dpi, status: { state: "idle" } }
                      : row,
                  ),
                )
              }
              onRemove={(id) =>
                setRows((prev) => prev.filter((row) => row.id !== id))
              }
              onCancelJob={(id) => void cancelJob(id)}
              onReveal={(path) => {
                void revealFile(path).catch((err) => setWarnings([String(err)]));
              }}
            />
          </>
        )}

        {activeTab === "history" && (
          <HistoryPanel
            entries={history}
            onReveal={(path) => {
              void revealFile(path).catch((err) => setWarnings([String(err)]));
            }}
            onRemove={(id) => void handleRemoveHistory(id)}
            onClear={() => void handleClearHistory()}
          />
        )}

        {activeTab === "settings" && (
          <SettingsPanel
            config={config}
            configPath={configPath}
            engines={engines}
            refreshingEngines={refreshingEngines}
            savedNotice={savedNotice}
            onUpdate={(patch) => void handleUpdateConfig(patch)}
            onPickDefaultOutputDir={() => void handlePickDefaultOutputDir()}
            onRefreshEngines={() => void handleRefreshEngines()}
            onCleanupTemp={cleanupTemp}
            onResetDefaults={() => void handleResetDefaults()}
          />
        )}
      </main>

      {activeTab === "convert" && (
        <footer className="sticky bottom-0 border-t border-zinc-200 bg-white/95 px-4 py-3 backdrop-blur dark:border-zinc-800/90 dark:bg-zinc-950/95 sm:px-6">
          <div className="mx-auto flex w-full max-w-4xl flex-wrap items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-2">
              <Folder className="h-4 w-4 shrink-0 text-zinc-500 dark:text-zinc-400" />
              <span
                title={outputDir ?? "Her dosya kendi klasörüne kaydedilir"}
                className="max-w-[240px] truncate text-xs text-zinc-700 dark:text-zinc-300 sm:max-w-[340px]"
              >
                {outputDir ?? "Kaynakla aynı klasör"}
              </span>
              <button
                type="button"
                onClick={() => void handlePickOutputDir()}
                disabled={queueRunning}
                className="rounded-md border border-zinc-300 bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
              >
                Klasör Seç
              </button>
              {outputDir && (
                <button
                  type="button"
                  onClick={() => setOutputDir(null)}
                  disabled={queueRunning}
                  title="Kaynakla aynı klasöre dön"
                  className="inline-flex h-6 w-6 items-center justify-center rounded-md text-zinc-500 transition hover:bg-zinc-200 hover:text-zinc-800 disabled:opacity-50 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2">
              {rows.length > 0 && !queueRunning && (
                <button
                  type="button"
                  onClick={() => {
                    setRows([]);
                    setWarnings([]);
                  }}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-3 py-2 text-xs font-medium text-zinc-700 transition hover:bg-zinc-200 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:border-zinc-700 dark:hover:text-zinc-100"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  <span>Temizle</span>
                </button>
              )}

              {queueRunning ? (
                <button
                  type="button"
                  onClick={() => void cancelAll()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-red-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-red-500"
                >
                  <Square className="h-3.5 w-3.5 fill-current" />
                  <span>İptal Et</span>
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void handleStart()}
                  disabled={runnableCount === 0}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
                >
                  <Play className="h-3.5 w-3.5 fill-current" />
                  <span>
                    {runnableCount > 0
                      ? `Dönüştür (${runnableCount})`
                      : "Dönüştür"}
                  </span>
                </button>
              )}
            </div>
          </div>
        </footer>
      )}
    </div>
  );
}
