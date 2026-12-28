import { Folder, Play, RotateCcw, Square, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { BulkTargetBar } from "./components/BulkTargetBar";
import { DragOverlay } from "./components/DragOverlay";
import { DropZone } from "./components/DropZone";
import { FileList, type QueueRow } from "./components/FileList";
import { FormatCatalogModal } from "./components/FormatCatalogModal";
import { HistoryPanel } from "./components/HistoryPanel";
import { MissingEngineBanner } from "./components/MissingEngineBanner";
import { PdfToolsPanel } from "./components/PdfToolsPanel";
import { QueueProgressBar } from "./components/QueueProgressBar";
import { SettingsPanel } from "./components/SettingsPanel";
import { Sidebar, type AppTab } from "./components/Sidebar";
import {
  ToastContainer,
  type ToastItem,
  type ToastKind,
} from "./components/ToastContainer";
import { useI18n } from "./i18n";
import {
  cancelAll,
  cancelEngineInstall,
  cancelJob,
  cleanupTemp,
  clearHistory,
  expandPaths,
  getConfig,
  getConfigPath,
  getEngineInstallPlan,
  getEngines,
  getHistory,
  getHostPlatform,
  getImageThumbnail,
  inspectFiles,
  inspectPaths,
  installEngines,
  onEngineInstallProgress,
  onEnginesUpdated,
  onExternalFilesOpened,
  onHistoryUpdated,
  onJobUpdated,
  onNativeFileDrop,
  onQueueFinished,
  openExternalUrl,
  pickFiles,
  pickInputFolders,
  pickOutputDir,
  refreshEngines,
  removeHistoryItem,
  resetConfig,
  revealFile,
  saveConfig,
  startQueue,
  takeInitialFiles,
  uninstallManagedEngine,
  type AppConfig,
  type EngineId,
  type EngineInfo,
  type EngineInstallPlanItem,
  type EngineInstallProgress,
  type Format,
  type FormatCategory,
  type HistoryEntry,
  type HostPlatform,
  type JobItemInput,
  type ThemeMode,
} from "./lib/tauri";

const DEFAULT_CONFIG: AppConfig = {
  language: "auto",
  theme: "dark",
  default_output_dir: null,
  conflict_policy: "rename",
  jpeg_quality: 85,
  pdf_render_dpi: 150,
  multi_page_pdf_mode: "subfolder",
  timeout_secs: 120,
  max_concurrency: 4,
  audio_bitrate_kbps: 192,
  video_quality: "balanced",
  video_resolution: "original",
  mute_audio: false,
  preserve_folder_structure: true,
  image_max_width: null,
  image_max_height: null,
  strip_metadata: false,
};

const THEME_CYCLE: ThemeMode[] = ["dark", "light", "system"];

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

function isRowRunnable(row: QueueRow): boolean {
  return (
    row.targetFormat !== null &&
    row.targets.some((t) => t.format === row.targetFormat && t.available) &&
    (row.status.state === "idle" ||
      row.status.state === "failed" ||
      row.status.state === "cancelled")
  );
}

export default function App() {
  const { t, formatError, setLanguage } = useI18n();
  const [activeTab, setActiveTab] = useState<AppTab>("convert");
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [configPath, setConfigPath] = useState("");
  const [savedNotice, setSavedNotice] = useState(false);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [engines, setEngines] = useState<EngineInfo[]>([]);
  const [installPlan, setInstallPlan] = useState<EngineInstallPlanItem[]>([]);
  const [installingEngines, setInstallingEngines] = useState(false);
  const [installProgress, setInstallProgress] = useState<EngineInstallProgress | null>(
    null,
  );
  const [hostPlatform, setHostPlatform] = useState<HostPlatform>("linux_other");
  const [refreshingEngines, setRefreshingEngines] = useState(false);
  const [rows, setRows] = useState<QueueRow[]>([]);
  const [thumbnails, setThumbnails] = useState<Record<string, string>>({});
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [dragging, setDragging] = useState(false);
  const [outputDir, setOutputDir] = useState<string | null>(null);
  const [queueRunning, setQueueRunning] = useState(false);
  const [catalogOpen, setCatalogOpen] = useState(false);
  const [catalogCategory, setCatalogCategory] = useState<FormatCategory | "all">("all");

  const rowCounter = useRef(0);
  const toastCounter = useRef(0);
  const toastTimers = useRef<Map<string, number>>(new Map());
  const savedTimer = useRef<number | null>(null);
  const thumbRequested = useRef<Set<string>>(new Set());
  const activeRunIds = useRef<Set<string>>(new Set());
  const rowsRef = useRef<QueueRow[]>([]);
  const queueRunningRef = useRef(false);
  const mountedRef = useRef(true);
  const i18nRef = useRef({ t, formatError });
  const activeTabRef = useRef<AppTab>("convert");
  const mainRef = useRef<HTMLElement | null>(null);
  const catalogOpenRef = useRef(false);
  const configRef = useRef<AppConfig>(DEFAULT_CONFIG);
  const configSaveChainRef = useRef<Promise<void>>(Promise.resolve());
  const configSeqRef = useRef(0);
  const dialogOpenRef = useRef(false);
  const refreshingEnginesRef = useRef(false);
  const pdfDropHandlerRef = useRef<((paths: string[]) => void) | null>(null);

  rowsRef.current = rows;
  queueRunningRef.current = queueRunning;
  i18nRef.current = { t, formatError };
  activeTabRef.current = activeTab;
  catalogOpenRef.current = catalogOpen;
  configRef.current = config;

  const registerPdfDropHandler = useCallback(
    (handler: ((paths: string[]) => void) | null) => {
      pdfDropHandlerRef.current = handler;
    },
    [],
  );

  useEffect(() => {
    setLanguage(config.language);
  }, [config.language, setLanguage]);

  useEffect(() => {
    if (mainRef.current) {
      mainRef.current.scrollTop = 0;
    }
  }, [activeTab]);

  const dismissToast = useCallback((id: string) => {
    const timer = toastTimers.current.get(id);
    if (timer !== undefined) {
      window.clearTimeout(timer);
      toastTimers.current.delete(id);
    }
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const pushToast = useCallback(
    (kind: ToastKind, title: string, detail?: string) => {
      toastCounter.current += 1;
      const id = `toast-${toastCounter.current}`;
      setToasts((prev) => [...prev.slice(-3), { id, kind, title, detail }]);
      const duration = kind === "error" || kind === "warning" ? 5000 : 3500;
      const timer = window.setTimeout(() => dismissToast(id), duration);
      toastTimers.current.set(id, timer);
    },
    [dismissToast],
  );

  const flashSaved = useCallback(() => {
    setSavedNotice(true);
    if (savedTimer.current !== null) {
      window.clearTimeout(savedTimer.current);
    }
    savedTimer.current = window.setTimeout(() => setSavedNotice(false), 1800);
  }, []);

  const loadThumbnail = useCallback((path: string) => {
    if (thumbRequested.current.has(path)) return;
    thumbRequested.current.add(path);
    void getImageThumbnail(path)
      .then((dataUrl) => {
        if (!mountedRef.current) return;
        setThumbnails((prev) => ({ ...prev, [path]: dataUrl }));
      })
      .catch(() => {
        // Fallback icon stays visible
      });
  }, []);

  const addPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      const expanded = await inspectPaths(paths);
      if (expanded.truncated) {
        pushToast("warning", t("toasts.folderScanTruncated", { max: 1000 }));
      }
      if (expanded.depth_limited) {
        pushToast("info", t("toasts.folderScanDepthLimited", { max: 16 }));
      }
      const nextRows: QueueRow[] = [];
      const unsupported: string[] = [];

      for (const file of expanded.entries) {
        if (file.error || !file.format || !file.format_label || !file.category) {
          const reason = file.error_payload
            ? formatError(file.error_payload)
            : (file.error ?? t("errors.unsupportedGeneric"));
          unsupported.push(`${file.file_name}: ${reason}`);
          continue;
        }

        rowCounter.current += 1;
        nextRows.push({
          id: `job-${rowCounter.current}-${Date.now()}`,
          path: file.path,
          fileName: file.file_name,
          relativeDir: file.relative_dir ?? null,
          sizeBytes: file.size_bytes,
          category: file.category,
          sourceFormat: file.format,
          sourceLabel: file.format_label,
          targets: file.targets,
          targetFormat: pickDefaultTarget(file.targets),
          jpegQualityOverride: null,
          dpiOverride: null,
          audioBitrateOverride: null,
          videoQualityOverride: null,
          videoResolutionOverride: null,
          muteAudioOverride: null,
          imageMaxWidthOverride: undefined,
          imageMaxHeightOverride: undefined,
          stripMetadataOverride: null,
          status: { state: "idle" },
        });
      }

      if (unsupported.length > 0) {
        pushToast(
          "warning",
          unsupported.length === 1
            ? t("toasts.unsupportedSingle")
            : t("toasts.unsupportedMultiple", { count: unsupported.length }),
          unsupported[0],
        );
      }

      if (nextRows.length > 0) {
        const existingPaths = new Set(rowsRef.current.map((r) => r.path));
        const unique = nextRows.filter((r) => !existingPaths.has(r.path));

        if (unique.length > 0) {
          setActiveTab("convert");
          setRows((prev) => {
            const seen = new Set(prev.map((r) => r.path));
            return [...prev, ...unique.filter((r) => !seen.has(r.path))];
          });
          for (const row of unique) {
            if (
              row.category === "image" &&
              row.sourceFormat !== "heic" &&
              row.sourceFormat !== "avif"
            ) {
              loadThumbnail(row.path);
            }
          }
          pushToast(
            "info",
            unique.length === 1
              ? t("toasts.filesAddedSingle")
              : t("toasts.filesAddedMultiple", { count: unique.length }),
          );
        }
      }
    },
    [formatError, loadThumbnail, pushToast, t],
  );

  const addPathsRef = useRef(addPaths);
  addPathsRef.current = addPaths;

  const syncAfterEngineChange = useCallback(async (fresh: EngineInfo[]) => {
    if (mountedRef.current) {
      setEngines(fresh);
    }
    try {
      const plan = await getEngineInstallPlan();
      if (mountedRef.current) {
        setInstallPlan(plan);
      }
    } catch {
      // Ignore if running in non-desktop context
    }
    const currentRows = rowsRef.current;
    if (currentRows.length > 0 && !queueRunningRef.current) {
      try {
        const inspected = await inspectFiles(currentRows.map((r) => r.path));
        if (!mountedRef.current) return;
        setRows((prev) =>
          prev.map((row) => {
            const match = inspected.find((f) => f.path === row.path);
            if (!match || !match.format) return row;
            const stillValid = match.targets.some(
              (opt) => opt.format === row.targetFormat && opt.available,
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
      } catch {
        // Leave existing rows unchanged if re-inspection fails
      }
    }
  }, []);

  const syncEnginesRef = useRef(syncAfterEngineChange);
  syncEnginesRef.current = syncAfterEngineChange;

  const runRows = useCallback(
    async (targetRows: QueueRow[]) => {
      if (targetRows.length === 0 || queueRunningRef.current) return;

      const ids = new Set(targetRows.map((r) => r.id));
      activeRunIds.current = ids;
      setRows((prev) =>
        prev.map((row) =>
          ids.has(row.id) ? { ...row, status: { state: "queued" } } : row,
        ),
      );
      setQueueRunning(true);

      const items: JobItemInput[] = targetRows.map((r) => {
        const hasOverride =
          r.jpegQualityOverride !== null ||
          r.dpiOverride !== null ||
          r.audioBitrateOverride !== null ||
          r.videoQualityOverride !== null ||
          r.videoResolutionOverride !== null ||
          r.muteAudioOverride !== null ||
          r.imageMaxWidthOverride !== undefined ||
          r.imageMaxHeightOverride !== undefined ||
          r.stripMetadataOverride !== null;
        return {
          id: r.id,
          input_path: r.path,
          target_format: r.targetFormat!,
          relative_dir: r.relativeDir ?? undefined,
          options: hasOverride
            ? {
                jpeg_quality: r.jpegQualityOverride ?? config.jpeg_quality,
                pdf_render_dpi: r.dpiOverride ?? config.pdf_render_dpi,
                conflict_policy: config.conflict_policy,
                multi_page_pdf_mode: config.multi_page_pdf_mode,
                audio_bitrate_kbps:
                  r.audioBitrateOverride ?? config.audio_bitrate_kbps,
                video_quality: r.videoQualityOverride ?? config.video_quality,
                video_resolution:
                  r.videoResolutionOverride ?? config.video_resolution,
                mute_audio:
                  r.muteAudioOverride !== null
                    ? r.muteAudioOverride
                    : config.mute_audio,
                preserve_folder_structure: config.preserve_folder_structure,
                image_max_width:
                  r.imageMaxWidthOverride !== undefined
                    ? r.imageMaxWidthOverride
                    : config.image_max_width,
                image_max_height:
                  r.imageMaxHeightOverride !== undefined
                    ? r.imageMaxHeightOverride
                    : config.image_max_height,
                strip_metadata:
                  r.stripMetadataOverride !== null
                    ? r.stripMetadataOverride
                    : config.strip_metadata,
              }
            : undefined,
        };
      });

      try {
        await startQueue(items, outputDir);
      } catch (err) {
        activeRunIds.current.clear();
        setQueueRunning(false);
        pushToast("error", t("toasts.queueStartError"), formatError(err));
      }
    },
    [config, formatError, outputDir, pushToast, t],
  );

  const handleStart = useCallback(async () => {
    const runnable = rowsRef.current.filter(isRowRunnable);
    await runRows(runnable);
  }, [runRows]);

  const handlePickFiles = useCallback(async () => {
    if (catalogOpenRef.current || dialogOpenRef.current) return;
    dialogOpenRef.current = true;
    try {
      const selected = await pickFiles({
        title: t("dialogs.pickFilesTitle"),
        allSupported: t("dialogs.filterAllSupported"),
        documents: t("dialogs.filterDocuments"),
        office: t("dialogs.filterOffice"),
        images: t("dialogs.filterImages"),
        video: t("dialogs.filterVideo"),
        audio: t("dialogs.filterAudio"),
        subtitles: t("dialogs.filterSubtitles"),
        dataArchive: t("dialogs.filterDataArchive"),
        allFiles: t("dialogs.filterAllFiles"),
      });
      await addPaths(selected);
    } catch {
      // Ignore cancelled or failed native dialog calls
    } finally {
      dialogOpenRef.current = false;
    }
  }, [addPaths, t]);

  const handlePickFolders = useCallback(async () => {
    if (catalogOpenRef.current || dialogOpenRef.current) return;
    dialogOpenRef.current = true;
    try {
      const selected = await pickInputFolders(t("dialogs.pickFoldersTitle"));
      await addPaths(selected);
    } catch {
      // Ignore cancelled or failed native dialog calls
    } finally {
      dialogOpenRef.current = false;
    }
  }, [addPaths, t]);

  useEffect(() => {
    mountedRef.current = true;
    const timers = toastTimers.current;
    return () => {
      mountedRef.current = false;
      if (savedTimer.current !== null) {
        window.clearTimeout(savedTimer.current);
      }
      for (const timer of timers.values()) {
        window.clearTimeout(timer);
      }
      timers.clear();
    };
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

    void getEngineInstallPlan()
      .then((plan) => {
        if (active) setInstallPlan(plan);
      })
      .catch(() => {
        // Ignore on non-desktop targets
      });

    void onEngineInstallProgress((progress) => {
      if (active) setInstallProgress(progress);
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void onEnginesUpdated((list) => {
      if (active) void syncEnginesRef.current(list);
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void getHostPlatform()
      .then((platform) => {
        if (active) setHostPlatform(platform);
      })
      .catch(() => {
        // Fallback remains linux_other
      });

    void getConfig().then((loaded) => {
      if (!active) return;
      configRef.current = loaded;
      setConfig(loaded);
      setOutputDir(loaded.default_output_dir);
    });

    void getConfigPath().then((path) => {
      if (active) setConfigPath(path);
    });

    void getHistory().then((entries) => {
      if (active) setHistory(entries);
    });

    void onExternalFilesOpened((paths) => {
      if (active && paths.length > 0) {
        void addPathsRef.current(paths);
      }
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    void takeInitialFiles().then((paths) => {
      if (active && paths.length > 0) {
        void addPathsRef.current(paths);
      }
    });

    void onNativeFileDrop({
      onDragChange: (isOver) => {
        if (active) setDragging(isOver);
      },
      onDrop: (paths) => {
        if (!active) return;
        if (activeTabRef.current === "pdf_tools" && pdfDropHandlerRef.current) {
          void expandPaths(paths)
            .then((expanded) => {
              if (!active || !pdfDropHandlerRef.current) return;
              if (expanded.truncated) {
                pushToast(
                  "warning",
                  i18nRef.current.t("toasts.folderScanTruncated", { max: 1000 }),
                );
              }
              if (expanded.depth_limited) {
                pushToast(
                  "info",
                  i18nRef.current.t("toasts.folderScanDepthLimited", { max: 16 }),
                );
              }
              pdfDropHandlerRef.current(expanded.files.map((f) => f.path));
            })
            .catch(() => {
              if (active && pdfDropHandlerRef.current) {
                pdfDropHandlerRef.current(paths);
              }
            });
        } else {
          void addPathsRef.current(paths);
        }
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
      if (!active) return;
      const runIds = activeRunIds.current;
      const finishedRows = rowsRef.current.filter((r) => runIds.has(r.id));
      const completedCount = finishedRows.filter(
        (r) => r.status.state === "completed",
      ).length;
      const failedCount = finishedRows.filter(
        (r) => r.status.state === "failed",
      ).length;
      const cancelledCount = finishedRows.filter(
        (r) => r.status.state === "cancelled",
      ).length;

      activeRunIds.current = new Set();
      setQueueRunning(false);

      if (finishedRows.length === 0) return;

      const tr = i18nRef.current.t;
      if (failedCount === 0 && cancelledCount === 0) {
        pushToast(
          "success",
          completedCount === 1
            ? tr("toasts.queueDoneSingle")
            : tr("toasts.queueDoneMultiple", { count: completedCount }),
        );
      } else if (failedCount > 0) {
        pushToast(
          "warning",
          tr("toasts.queueDoneWithErrors", {
            completed: completedCount,
            failed: failedCount,
          }),
          cancelledCount > 0
            ? tr("toasts.queueCancelledNote", { count: cancelledCount })
            : undefined,
        );
      } else {
        pushToast(
          "info",
          tr("toasts.queueDoneWithCancelled", {
            completed: completedCount,
            cancelled: cancelledCount,
          }),
        );
      }
    }).then((unlisten) => {
      if (active) cleanups.push(unlisten);
      else unlisten();
    });

    return () => {
      active = false;
      for (const cleanup of cleanups) cleanup();
    };
  }, [pushToast]);

  // Global keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (catalogOpenRef.current) return;
      const mod = event.ctrlKey || event.metaKey;
      if (!mod) return;

      const target = event.target as HTMLElement | null;
      const isEditing =
        target?.tagName === "INPUT" || target?.tagName === "TEXTAREA";

      if (event.key === "Enter") {
        if (!queueRunningRef.current && rowsRef.current.some(isRowRunnable)) {
          event.preventDefault();
          void handleStart();
        }
        return;
      }

      if (isEditing) return;

      const lower = event.key.toLowerCase();
      if (lower === "o") {
        if (!queueRunningRef.current) {
          event.preventDefault();
          void handlePickFiles();
        }
      } else if (event.key === "1") {
        event.preventDefault();
        setActiveTab("convert");
      } else if (event.key === "2") {
        event.preventDefault();
        setActiveTab("pdf_tools");
      } else if (event.key === "3") {
        event.preventDefault();
        setActiveTab("history");
      } else if (event.key === "4") {
        event.preventDefault();
        setActiveTab("settings");
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handlePickFiles, handleStart]);

  const handleUpdateConfig = (patch: Partial<AppConfig>) => {
    const next = { ...configRef.current, ...patch };
    configRef.current = next;
    setConfig(next);
    if ("default_output_dir" in patch) {
      setOutputDir(patch.default_output_dir ?? null);
    }
    const seq = ++configSeqRef.current;
    configSaveChainRef.current = configSaveChainRef.current
      .catch(() => {})
      .then(async () => {
        try {
          const saved = await saveConfig(next);
          if (!mountedRef.current) return;
          if (seq === configSeqRef.current) {
            configRef.current = saved;
            setConfig(saved);
            flashSaved();
          }
        } catch (err) {
          if (mountedRef.current) {
            pushToast(
              "error",
              i18nRef.current.t("toasts.configSaveError"),
              i18nRef.current.formatError(err),
            );
          }
        }
      });
  };

  const handleCycleTheme = () => {
    const idx = THEME_CYCLE.indexOf(configRef.current.theme);
    const nextTheme = THEME_CYCLE[(idx + 1) % THEME_CYCLE.length];
    handleUpdateConfig({ theme: nextTheme });
  };

  const handleResetDefaults = () => {
    const seq = ++configSeqRef.current;
    configSaveChainRef.current = configSaveChainRef.current
      .catch(() => {})
      .then(async () => {
        try {
          const saved = await resetConfig();
          if (!mountedRef.current) return;
          if (seq === configSeqRef.current) {
            configRef.current = saved;
            setConfig(saved);
            setOutputDir(saved.default_output_dir);
            flashSaved();
            pushToast("success", i18nRef.current.t("toasts.configResetSuccess"));
          }
        } catch (err) {
          if (mountedRef.current) {
            pushToast(
              "error",
              i18nRef.current.t("toasts.configResetError"),
              i18nRef.current.formatError(err),
            );
          }
        }
      });
  };

  const handleRefreshEngines = async () => {
    if (refreshingEnginesRef.current) return;
    refreshingEnginesRef.current = true;
    setRefreshingEngines(true);
    try {
      const fresh = await refreshEngines();
      await syncAfterEngineChange(fresh);
      if (mountedRef.current) {
        pushToast("info", t("toasts.enginesRefreshed"));
      }
    } catch (err) {
      if (mountedRef.current) {
        pushToast("error", t("settings.rescan"), formatError(err));
      }
    } finally {
      refreshingEnginesRef.current = false;
      if (mountedRef.current) {
        setRefreshingEngines(false);
      }
    }
  };

  const handleInstallEngines = useCallback(
    async (engineIds: EngineId[]) => {
      if (engineIds.length === 0 || installingEngines) return;
      setInstallingEngines(true);
      setInstallProgress(null);
      try {
        const fresh = await installEngines(engineIds);
        await syncAfterEngineChange(fresh);
        pushToast("success", t("toasts.enginesInstalled"));
      } catch (err) {
        const detail =
          typeof err === "object" && err !== null && "detail" in err
            ? String((err as { detail: unknown }).detail)
            : String(err);
        if (detail === "cancelled") {
          pushToast("info", t("toasts.engineInstallCancelled"));
        } else {
          pushToast("error", t("toasts.engineInstallError"), detail);
        }
      } finally {
        if (mountedRef.current) {
          setInstallingEngines(false);
          setInstallProgress(null);
        }
      }
    },
    [installingEngines, pushToast, syncAfterEngineChange, t],
  );

  const handleCancelEngineInstall = useCallback(() => {
    void cancelEngineInstall();
  }, []);

  const handleUninstallManagedEngine = useCallback(
    async (engineId: EngineId) => {
      try {
        const fresh = await uninstallManagedEngine(engineId);
        await syncAfterEngineChange(fresh);
        pushToast("info", t("toasts.engineUninstalled"));
      } catch (err) {
        pushToast("error", t("toasts.engineUninstallError"), formatError(err));
      }
    },
    [formatError, pushToast, syncAfterEngineChange, t],
  );

  const handleOpenUrl = useCallback(
    (url: string) => {
      void openExternalUrl(url).catch((err) => {
        pushToast("error", t("toasts.engineInstallError"), String(err));
      });
    },
    [pushToast, t],
  );

  const handleApplyCategoryTarget = (category: FormatCategory, target: Format) => {
    let updated = 0;
    setRows((prev) =>
      prev.map((row) => {
        if (row.category !== category) {
          return row;
        }
        const supported = row.targets.some(
          (opt) => opt.format === target && opt.available,
        );
        if (!supported) return row;
        updated += 1;
        return {
          ...row,
          targetFormat: target,
          status: { state: "idle" },
        };
      }),
    );
    if (updated > 0) {
      pushToast(
        "info",
        t("toasts.bulkTargetUpdated", {
          count: updated,
          format: target.toUpperCase(),
        }),
      );
    }
  };

  const handleRemoveRow = (id: string) => {
    setRows((prev) => {
      const target = prev.find((r) => r.id === id);
      const rest = prev.filter((r) => r.id !== id);
      if (target && rest.every((r) => r.path !== target.path)) {
        thumbRequested.current.delete(target.path);
        setThumbnails((t) => {
          if (!(target.path in t)) return t;
          const next = { ...t };
          delete next[target.path];
          return next;
        });
      }
      return rest;
    });
  };

  const handleClearCompleted = () => {
    setRows((prev) => {
      const kept = prev.filter((r) => r.status.state !== "completed");
      const keptPaths = new Set(kept.map((r) => r.path));
      setThumbnails((t) => {
        const next: Record<string, string> = {};
        for (const [k, v] of Object.entries(t)) {
          if (keptPaths.has(k)) next[k] = v;
          else thumbRequested.current.delete(k);
        }
        return next;
      });
      return kept;
    });
  };

  const handleClearAllRows = () => {
    setRows([]);
    setThumbnails({});
    thumbRequested.current.clear();
  };

  const handleRetryRow = (id: string) => {
    const row = rows.find((r) => r.id === id);
    if (row && isRowRunnable(row)) {
      void runRows([row]);
    }
  };

  const handleRetryFailed = () => {
    const failed = rows.filter(
      (r) =>
        (r.status.state === "failed" || r.status.state === "cancelled") &&
        isRowRunnable(r),
    );
    if (failed.length > 0) {
      void runRows(failed);
    }
  };

  const handleRemoveHistory = async (id: string) => {
    try {
      const updated = await removeHistoryItem(id);
      setHistory(updated);
    } catch (err) {
      pushToast("error", t("toasts.historyRemoveError"), formatError(err));
    }
  };

  const handleClearHistory = async () => {
    try {
      await clearHistory();
      setHistory([]);
      pushToast("success", t("toasts.historyCleared"));
    } catch (err) {
      pushToast("error", t("toasts.historyClearError"), formatError(err));
    }
  };

  const handleCleanupTemp = async (): Promise<number> => {
    try {
      const count = await cleanupTemp();
      if (mountedRef.current) {
        pushToast(
          "info",
          count > 0
            ? t("settings.cleanupDone", { count })
            : t("settings.cleanupNone"),
        );
      }
      return count;
    } catch {
      return 0;
    }
  };

  const handlePickOutputDir = async () => {
    if (dialogOpenRef.current) return;
    dialogOpenRef.current = true;
    try {
      const dir = await pickOutputDir(t("dialogs.pickOutputDirTitle"));
      if (dir) setOutputDir(dir);
    } catch {
      // Ignore cancelled or failed native dialog calls
    } finally {
      dialogOpenRef.current = false;
    }
  };

  const handlePickDefaultOutputDir = async () => {
    if (dialogOpenRef.current) return;
    dialogOpenRef.current = true;
    try {
      const dir = await pickOutputDir(t("dialogs.pickOutputDirTitle"));
      if (dir) handleUpdateConfig({ default_output_dir: dir });
    } catch {
      // Ignore cancelled or failed native dialog calls
    } finally {
      dialogOpenRef.current = false;
    }
  };

  const handleReveal = (path: string) => {
    void revealFile(path).catch((err) =>
      pushToast("error", t("toasts.revealError"), formatError(err)),
    );
  };

  const handleOpenCatalog = useCallback((category: FormatCategory | "all" = "all") => {
    setCatalogCategory(category);
    setCatalogOpen(true);
  }, []);

  const handleCloseCatalog = useCallback(() => {
    setCatalogOpen(false);
  }, []);

  const handleRequeueFromHistory = useCallback(
    async (inputPath: string, targetFormat: Format) => {
      try {
        const [file] = await inspectFiles([inputPath]);
        if (!file || file.error || !file.format || !file.format_label || !file.category) {
          const reason = file?.error_payload
            ? formatError(file.error_payload)
            : (file?.error ?? t("errors.unsupportedGeneric"));
          pushToast("error", t("toasts.requeueError"), reason);
          return;
        }

        const preferredTarget = file.targets.some(
          (opt) => opt.format === targetFormat && opt.available,
        )
          ? targetFormat
          : pickDefaultTarget(file.targets);

        const existing = rowsRef.current.find((r) => r.path === file.path);
        if (existing) {
          setRows((prev) =>
            prev.map((row) =>
              row.id === existing.id
                ? {
                    ...row,
                    targets: file.targets,
                    targetFormat: preferredTarget,
                    status: { state: "idle" },
                  }
                : row,
            ),
          );
        } else {
          rowCounter.current += 1;
          const nextRow: QueueRow = {
            id: `job-${rowCounter.current}-${Date.now()}`,
            path: file.path,
            fileName: file.file_name,
            relativeDir: null,
            sizeBytes: file.size_bytes,
            category: file.category,
            sourceFormat: file.format,
            sourceLabel: file.format_label,
            targets: file.targets,
            targetFormat: preferredTarget,
            jpegQualityOverride: null,
            dpiOverride: null,
            audioBitrateOverride: null,
            videoQualityOverride: null,
            videoResolutionOverride: null,
            muteAudioOverride: null,
            imageMaxWidthOverride: undefined,
            imageMaxHeightOverride: undefined,
            stripMetadataOverride: null,
            status: { state: "idle" },
          };
          setRows((prev) => [...prev, nextRow]);
          if (
            nextRow.category === "image" &&
            nextRow.sourceFormat !== "heic" &&
            nextRow.sourceFormat !== "avif"
          ) {
            loadThumbnail(nextRow.path);
          }
        }

        setActiveTab("convert");
        pushToast("info", t("toasts.requeued"), file.file_name);
      } catch (err) {
        pushToast("error", t("toasts.requeueError"), formatError(err));
      }
    },
    [formatError, loadThumbnail, pushToast, t],
  );

  const runnableCount = rows.filter(isRowRunnable).length;

  return (
    <div
      aria-hidden={catalogOpen || undefined}
      className={`flex h-screen flex-col overflow-hidden bg-zinc-50 text-zinc-900 dark:bg-[#09090b] dark:text-zinc-100 md:flex-row ${
        catalogOpen ? "pointer-events-none select-none" : ""
      }`}
    >
      <Sidebar
        activeTab={activeTab}
        queueCount={rows.length}
        queueRunning={queueRunning}
        historyCount={history.length}
        theme={config.theme}
        onTabChange={setActiveTab}
        onCycleTheme={handleCycleTheme}
      />

      <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
        <main
          key={activeTab}
          ref={mainRef}
          className="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-5 pb-20 sm:px-7 md:pb-6"
        >
          <div className="mx-auto flex w-full max-w-4xl flex-1 flex-col">
            {activeTab === "convert" && (
              <>
                <div className="mb-4">
                  <h1 className="text-lg font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
                    {t("convert.title")}
                  </h1>
                  <p className="text-xs text-zinc-500 dark:text-zinc-400">
                    {t("convert.subtitle")}
                  </p>
                </div>

                <DropZone
                  compact={rows.length > 0}
                  disabled={queueRunning}
                  onPickFiles={() => void handlePickFiles()}
                  onPickFolders={() => void handlePickFolders()}
                  onOpenCatalog={handleOpenCatalog}
                />

                <QueueProgressBar
                  rows={rows}
                  queueRunning={queueRunning}
                  onRetryFailed={handleRetryFailed}
                  onClearCompleted={handleClearCompleted}
                />

                <BulkTargetBar
                  rows={rows}
                  queueRunning={queueRunning}
                  onApplyCategory={handleApplyCategoryTarget}
                />

                <MissingEngineBanner
                  rows={rows}
                  installPlan={installPlan}
                  installing={installingEngines}
                  progress={installProgress}
                  onInstall={(ids) => void handleInstallEngines(ids)}
                  onCancelInstall={handleCancelEngineInstall}
                  onOpenUrl={handleOpenUrl}
                  onOpenSettings={() => setActiveTab("settings")}
                />

                <FileList
                  rows={rows}
                  thumbnails={thumbnails}
                  queueRunning={queueRunning}
                  defaultQuality={config.jpeg_quality}
                  defaultDpi={config.pdf_render_dpi}
                  defaultAudioBitrate={config.audio_bitrate_kbps}
                  defaultVideoQuality={config.video_quality}
                  defaultVideoResolution={config.video_resolution}
                  defaultMuteAudio={config.mute_audio}
                  defaultImageMaxWidth={config.image_max_width}
                  defaultImageMaxHeight={config.image_max_height}
                  defaultStripMetadata={config.strip_metadata}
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
                  onAudioBitrateChange={(id, kbps) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              audioBitrateOverride: kbps,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onVideoQualityChange={(id, quality) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              videoQualityOverride: quality,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onVideoResolutionChange={(id, resolution) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              videoResolutionOverride: resolution,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onMuteAudioChange={(id, value) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              muteAudioOverride: value,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onImageMaxDimChange={(id, maxWidth, maxHeight) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              imageMaxWidthOverride: maxWidth,
                              imageMaxHeightOverride: maxHeight,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onStripMetadataChange={(id, value) =>
                    setRows((prev) =>
                      prev.map((row) =>
                        row.id === id
                          ? {
                              ...row,
                              stripMetadataOverride: value,
                              status: { state: "idle" },
                            }
                          : row,
                      ),
                    )
                  }
                  onRetryRow={handleRetryRow}
                  onRemove={handleRemoveRow}
                  onCancelJob={(id) => void cancelJob(id)}
                  onReveal={handleReveal}
                />
              </>
            )}

            {activeTab === "pdf_tools" && (
              <PdfToolsPanel
                defaultOutputDir={outputDir}
                defaultJpegQuality={config.jpeg_quality}
                onReveal={handleReveal}
                onNotify={pushToast}
                onRegisterDropHandler={registerPdfDropHandler}
              />
            )}

            {activeTab === "history" && (
              <HistoryPanel
                entries={history}
                onReveal={handleReveal}
                onRequeue={(inputPath, targetFormat) =>
                  void handleRequeueFromHistory(inputPath, targetFormat)
                }
                onRemove={(id) => void handleRemoveHistory(id)}
                onClear={() => void handleClearHistory()}
              />
            )}

            {activeTab === "settings" && (
              <SettingsPanel
                config={config}
                configPath={configPath}
                engines={engines}
                installPlan={installPlan}
                installingEngines={installingEngines}
                installProgress={installProgress}
                hostPlatform={hostPlatform}
                refreshingEngines={refreshingEngines}
                savedNotice={savedNotice}
                onUpdate={(patch) => void handleUpdateConfig(patch)}
                onPickDefaultOutputDir={() => void handlePickDefaultOutputDir()}
                onRefreshEngines={() => void handleRefreshEngines()}
                onInstallEngines={(ids) => void handleInstallEngines(ids)}
                onCancelEngineInstall={handleCancelEngineInstall}
                onUninstallManagedEngine={(id) => void handleUninstallManagedEngine(id)}
                onOpenUrl={handleOpenUrl}
                onCleanupTemp={handleCleanupTemp}
                onResetDefaults={() => void handleResetDefaults()}
              />
            )}
          </div>
        </main>

        {activeTab === "convert" && (
          <footer className="mb-14 shrink-0 border-t border-zinc-200/90 bg-white/95 px-4 py-3 backdrop-blur dark:border-zinc-800/80 dark:bg-[#0d0d10]/95 sm:px-7 md:mb-0">
            <div className="mx-auto flex w-full max-w-4xl flex-wrap items-center justify-between gap-3">
              <div className="flex min-w-0 items-center gap-2">
                <Folder className="h-4 w-4 shrink-0 text-zinc-400 dark:text-zinc-500" />
                <span
                  title={outputDir ?? t("convert.outputDirTooltip")}
                  className="max-w-[200px] truncate text-xs text-zinc-700 dark:text-zinc-300 sm:max-w-[320px]"
                >
                  {outputDir ?? t("common.sameAsSourceDir")}
                </span>
                <button
                  type="button"
                  onClick={() => void handlePickOutputDir()}
                  disabled={queueRunning}
                  className="rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-xs font-medium text-zinc-800 transition hover:border-zinc-300 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                >
                  {t("common.chooseFolder")}
                </button>
                {outputDir && (
                  <button
                    type="button"
                    onClick={() => setOutputDir(null)}
                    disabled={queueRunning}
                    title={t("common.returnToSourceDir")}
                    aria-label={t("common.returnToSourceDir")}
                    className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 disabled:opacity-50 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>

              <div className="flex items-center gap-2">
                {rows.length > 0 && !queueRunning && (
                  <button
                    type="button"
                    onClick={handleClearAllRows}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2 text-xs font-medium text-zinc-700 transition hover:border-zinc-300 hover:bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:border-zinc-700 dark:hover:text-zinc-100"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    <span>{t("common.clear")}</span>
                  </button>
                )}

                {queueRunning ? (
                  <button
                    type="button"
                    onClick={() => void cancelAll()}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-red-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-red-500"
                  >
                    <Square className="h-3.5 w-3.5 fill-current" />
                    <span>{t("common.cancel")}</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => void handleStart()}
                    disabled={runnableCount === 0}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-sm shadow-indigo-600/20 transition hover:bg-indigo-500 disabled:cursor-not-allowed disabled:bg-zinc-200 disabled:text-zinc-400 disabled:shadow-none dark:disabled:bg-zinc-800 dark:disabled:text-zinc-500"
                  >
                    <Play className="h-3.5 w-3.5 fill-current" />
                    <span>
                      {runnableCount > 0
                        ? t("convert.startWithCount", { count: runnableCount })
                        : t("convert.start")}
                    </span>
                  </button>
                )}
              </div>
            </div>
          </footer>
        )}
      </div>

      <FormatCatalogModal
        open={catalogOpen}
        initialCategory={catalogCategory}
        engines={engines}
        onClose={handleCloseCatalog}
      />
      <DragOverlay
        visible={dragging}
        context={activeTab === "pdf_tools" ? "pdf_tools" : "convert"}
      />
      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}
