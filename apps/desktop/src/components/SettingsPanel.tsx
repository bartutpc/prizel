import {
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Download,
  ExternalLink,
  Folder,
  Globe,
  Loader2,
  Monitor,
  Moon,
  RefreshCw,
  RotateCcw,
  ShieldOff,
  Square,
  Sun,
  Terminal,
  Trash2,
  VolumeX,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  LANGUAGE_NATIVE_NAMES,
  useI18n,
  type AppLanguage,
  type TranslationKey,
} from "../i18n";
import {
  getCombinedInstallCommand,
  getEngineInstallCommand,
  PLATFORM_ORDER,
} from "../lib/engineInstallGuide";
import {
  checkForUpdates,
  type AppConfig,
  type ConflictPolicy,
  type EngineId,
  type EngineInfo,
  type EngineInstallPlanItem,
  type EngineInstallProgress,
  type HostPlatform,
  type MultiPagePdfMode,
  type ThemeMode,
  type UpdateCheckResult,
  type VideoQuality,
  type VideoResolution,
} from "../lib/tauri";
import {
  formatSizeMb,
  packDisplayLabel,
  stageDisplayLabel,
} from "./MissingEngineBanner";
import { Select } from "./Select";

interface SettingsPanelProps {
  config: AppConfig;
  configPath: string;
  engines: EngineInfo[];
  installPlan: EngineInstallPlanItem[];
  installingEngines: boolean;
  installProgress: EngineInstallProgress | null;
  hostPlatform: HostPlatform;
  refreshingEngines: boolean;
  savedNotice: boolean;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onPickDefaultOutputDir: () => void;
  onRefreshEngines: () => void;
  onInstallEngines: (engineIds: EngineId[]) => void;
  onCancelEngineInstall: () => void;
  onUninstallManagedEngine: (engineId: EngineId) => void;
  onOpenUrl: (url: string) => void;
  onCleanupTemp: () => Promise<number>;
  onResetDefaults: () => void;
}

const PLATFORM_LABEL_KEYS: Record<HostPlatform, TranslationKey> = {
  linux_arch: "settings.platformArch",
  linux_debian: "settings.platformDebian",
  linux_fedora: "settings.platformFedora",
  linux_suse: "settings.platformSuse",
  windows: "settings.platformWindows",
  macos: "settings.platformMacos",
  linux_other: "settings.platformLinuxOther",
};

const THEME_OPTIONS: Array<{
  value: ThemeMode;
  labelKey: TranslationKey;
  icon: typeof Moon;
}> = [
  { value: "dark", labelKey: "theme.dark", icon: Moon },
  { value: "light", labelKey: "theme.light", icon: Sun },
  { value: "system", labelKey: "theme.system", icon: Monitor },
];

const CONFLICT_OPTIONS: Array<{
  value: ConflictPolicy;
  labelKey: TranslationKey;
  descKey: TranslationKey;
}> = [
  {
    value: "rename",
    labelKey: "settings.conflictRenameLabel",
    descKey: "settings.conflictRenameDesc",
  },
  {
    value: "overwrite",
    labelKey: "settings.conflictOverwriteLabel",
    descKey: "settings.conflictOverwriteDesc",
  },
  {
    value: "skip",
    labelKey: "settings.conflictSkipLabel",
    descKey: "settings.conflictSkipDesc",
  },
];

const MULTIPAGE_OPTIONS: Array<{
  value: MultiPagePdfMode;
  labelKey: TranslationKey;
  descKey: TranslationKey;
}> = [
  {
    value: "subfolder",
    labelKey: "settings.multipageSubfolderLabel",
    descKey: "settings.multipageSubfolderDesc",
  },
  {
    value: "flat",
    labelKey: "settings.multipageFlatLabel",
    descKey: "settings.multipageFlatDesc",
  },
];

export function SettingsPanel({
  config,
  configPath,
  engines,
  installPlan,
  installingEngines,
  installProgress,
  hostPlatform,
  refreshingEngines,
  savedNotice,
  onUpdate,
  onPickDefaultOutputDir,
  onRefreshEngines,
  onInstallEngines,
  onCancelEngineInstall,
  onUninstallManagedEngine,
  onOpenUrl,
  onCleanupTemp,
  onResetDefaults,
}: SettingsPanelProps) {
  const { t, systemLocale, getEngineName, formatPercent } = useI18n();
  const [cleanupCount, setCleanupCount] = useState<number | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [confirmUninstallId, setConfirmUninstallId] = useState<EngineId | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [showTerminalGuide, setShowTerminalGuide] = useState(false);
  const [guidePlatform, setGuidePlatform] = useState<HostPlatform>(hostPlatform);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const copyTimerRef = useRef<number | null>(null);
  const mountedRef = useRef(true);
  const [widthDraft, setWidthDraft] = useState(
    config.image_max_width !== null ? String(config.image_max_width) : "",
  );
  const [heightDraft, setHeightDraft] = useState(
    config.image_max_height !== null ? String(config.image_max_height) : "",
  );

  useEffect(() => {
    setGuidePlatform(hostPlatform);
  }, [hostPlatform]);

  useEffect(() => {
    if (!confirmReset) return;
    const timer = window.setTimeout(() => setConfirmReset(false), 4000);
    return () => window.clearTimeout(timer);
  }, [confirmReset]);

  useEffect(() => {
    if (!confirmUninstallId) return;
    const timer = window.setTimeout(() => setConfirmUninstallId(null), 4000);
    return () => window.clearTimeout(timer);
  }, [confirmUninstallId]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const planByEngineId = useMemo(() => {
    const map = new Map<EngineId, EngineInstallPlanItem>();
    for (const item of installPlan) {
      for (const id of item.engine_ids) {
        map.set(id, item);
      }
    }
    return map;
  }, [installPlan]);

  const missingAutoPacks = useMemo(
    () => installPlan.filter((item) => !item.available && item.can_auto_install),
    [installPlan],
  );
  const missingRecommendedPacks = useMemo(
    () => missingAutoPacks.filter((item) => item.recommended),
    [missingAutoPacks],
  );
  const recommendedEngineIds = useMemo(
    () => missingRecommendedPacks.flatMap((item) => item.engine_ids),
    [missingRecommendedPacks],
  );
  const allMissingEngineIds = useMemo(
    () => missingAutoPacks.flatMap((item) => item.engine_ids),
    [missingAutoPacks],
  );
  const recommendedSizeHint = useMemo(
    () =>
      formatSizeMb(
        missingRecommendedPacks.reduce((s, p) => s + (p.estimated_bytes ?? 0), 0),
      ),
    [missingRecommendedPacks],
  );
  const allMissingSizeHint = useMemo(
    () =>
      formatSizeMb(
        missingAutoPacks.reduce((s, p) => s + (p.estimated_bytes ?? 0), 0),
      ),
    [missingAutoPacks],
  );

  const appVersion =
    engines.find((e) => e.id === "native_rust")?.version ?? "1.3.1";

  const missingEngines = useMemo(
    () => engines.filter((e) => !e.available && e.id !== "native_rust"),
    [engines],
  );
  const combinedInstallCmd = useMemo(
    () =>
      getCombinedInstallCommand(
        missingEngines.map((e) => e.id),
        guidePlatform,
      ),
    [guidePlatform, missingEngines],
  );

  const handleCopyCommand = (key: string, cmd: string) => {
    const markCopied = () => {
      setCopiedKey(key);
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      copyTimerRef.current = window.setTimeout(() => setCopiedKey(null), 2000);
    };
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard
        .writeText(cmd)
        .then(markCopied)
        .catch(() => {
          // Clipboard API unavailable in restricted webview contexts
        });
    }
  };

  useEffect(() => {
    setWidthDraft(
      config.image_max_width !== null ? String(config.image_max_width) : "",
    );
  }, [config.image_max_width]);

  useEffect(() => {
    setHeightDraft(
      config.image_max_height !== null ? String(config.image_max_height) : "",
    );
  }, [config.image_max_height]);

  const parseDimDraft = (raw: string): number | null => {
    const trimmed = raw.trim();
    if (!trimmed) return null;
    const n = Number(trimmed);
    if (!Number.isFinite(n) || n <= 0) return null;
    return Math.min(16384, Math.max(16, Math.round(n)));
  };

  const commitImageMaxDims = (nextWRaw = widthDraft, nextHRaw = heightDraft) => {
    const nextW = parseDimDraft(nextWRaw);
    const nextH = parseDimDraft(nextHRaw);
    setWidthDraft(nextW !== null ? String(nextW) : "");
    setHeightDraft(nextH !== null ? String(nextH) : "");
    if (nextW !== config.image_max_width || nextH !== config.image_max_height) {
      onUpdate({ image_max_width: nextW, image_max_height: nextH });
    }
  };

  const handleCleanup = async () => {
    const count = await onCleanupTemp();
    if (!mountedRef.current) return;
    setCleanupCount(count);
    window.setTimeout(() => {
      if (mountedRef.current) setCleanupCount(null);
    }, 3000);
  };

  return (
    <div className="space-y-5 pb-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
            {t("settings.title")}
          </h2>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            {t("settings.subtitle")}
          </p>
        </div>

        {savedNotice && (
          <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 text-xs font-medium text-emerald-700 dark:text-emerald-300">
            <Check className="h-3 w-3" />
            <span>{t("settings.saved")}</span>
          </span>
        )}
      </div>

      {/* Language */}
      <section className="rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div className="flex items-center gap-2">
          <Globe className="h-4 w-4 text-zinc-500 dark:text-zinc-400" />
          <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {t("settings.languageTitle")}
          </h3>
        </div>
        <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
          {t("settings.languageDesc")}
        </p>

        <div className="mt-3">
          <Select<AppLanguage>
            fullWidth
            value={config.language}
            onChange={(language) => onUpdate({ language })}
            options={[
              {
                value: "auto",
                label: t("settings.languageAutoOption", {
                  language: LANGUAGE_NATIVE_NAMES[systemLocale],
                }),
              },
              { value: "tr", label: LANGUAGE_NATIVE_NAMES.tr },
              { value: "en", label: LANGUAGE_NATIVE_NAMES.en },
              { value: "es", label: LANGUAGE_NATIVE_NAMES.es },
              { value: "de", label: LANGUAGE_NATIVE_NAMES.de },
              { value: "zh-CN", label: LANGUAGE_NATIVE_NAMES["zh-CN"] },
            ]}
          />
        </div>
      </section>

      {/* Appearance */}
      <section className="rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
          {t("settings.appearanceTitle")}
        </h3>
        <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
          {t("settings.appearanceDesc")}
        </p>

        <div className="mt-3 grid grid-cols-3 gap-2">
          {THEME_OPTIONS.map(({ value, labelKey, icon: Icon }) => {
            const active = config.theme === value;
            return (
              <button
                key={value}
                type="button"
                onClick={() => onUpdate({ theme: value })}
                className={`flex items-center justify-center gap-2 rounded-lg border px-3 py-2.5 text-xs font-medium transition ${
                  active
                    ? "border-indigo-500 bg-indigo-500/10 text-indigo-700 dark:border-indigo-400 dark:text-indigo-200"
                    : "border-zinc-200 bg-zinc-50 text-zinc-700 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:text-zinc-300 dark:hover:border-zinc-700"
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <span className="truncate">{t(labelKey)}</span>
              </button>
            );
          })}
        </div>
      </section>

      {/* Output & Files */}
      <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div>
          <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {t("settings.outputTitle")}
          </h3>
          <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
            {t("settings.outputDesc")}
          </p>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2.5 dark:border-zinc-800 dark:bg-zinc-950/60">
          <div className="flex min-w-0 items-center gap-2">
            <Folder className="h-4 w-4 shrink-0 text-zinc-500 dark:text-zinc-400" />
            <span className="truncate text-xs text-zinc-800 dark:text-zinc-200">
              {config.default_output_dir ?? t("common.sameAsSourceDir")}
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={onPickDefaultOutputDir}
              className="rounded-md border border-zinc-300 bg-white px-2.5 py-1 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
            >
              {t("common.chooseFolder")}
            </button>
            {config.default_output_dir && (
              <button
                type="button"
                onClick={() => onUpdate({ default_output_dir: null })}
                title={t("common.returnToSourceDir")}
                className="inline-flex h-6 w-6 items-center justify-center rounded-md text-zinc-500 transition hover:bg-zinc-200 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
              >
                <RotateCcw className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </div>

        <div>
          <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            {t("settings.conflictTitle")}
          </label>
          <div className="mt-2 grid gap-2 sm:grid-cols-3">
            {CONFLICT_OPTIONS.map((opt) => {
              const active = config.conflict_policy === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => onUpdate({ conflict_policy: opt.value })}
                  className={`rounded-lg border p-2.5 text-left transition ${
                    active
                      ? "border-indigo-500 bg-indigo-500/10 dark:border-indigo-400"
                      : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
                  }`}
                >
                  <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
                    {t(opt.labelKey)}
                  </p>
                  <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                    {t(opt.descKey)}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            {t("settings.multipageTitle")}
          </label>
          <div className="mt-2 grid gap-2 sm:grid-cols-2">
            {MULTIPAGE_OPTIONS.map((opt) => {
              const active = config.multi_page_pdf_mode === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => onUpdate({ multi_page_pdf_mode: opt.value })}
                  className={`rounded-lg border p-2.5 text-left transition ${
                    active
                      ? "border-indigo-500 bg-indigo-500/10 dark:border-indigo-400"
                      : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
                  }`}
                >
                  <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
                    {t(opt.labelKey)}
                  </p>
                  <p className="mt-0.5 font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
                    {t(opt.descKey)}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <button
          type="button"
          role="switch"
          aria-checked={config.preserve_folder_structure}
          onClick={() =>
            onUpdate({
              preserve_folder_structure: !config.preserve_folder_structure,
            })
          }
          className={`flex w-full items-center justify-between gap-3 rounded-lg border p-3 text-left transition ${
            config.preserve_folder_structure
              ? "border-indigo-500/50 bg-indigo-500/5 dark:border-indigo-400/50"
              : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
          }`}
        >
          <div className="min-w-0 flex-1">
            <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
              {t("settings.preserveStructureTitle")}
            </p>
            <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
              {t("settings.preserveStructureDesc")}
            </p>
          </div>
          <span
            aria-hidden="true"
            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition ${
              config.preserve_folder_structure
                ? "bg-indigo-600"
                : "bg-zinc-300 dark:bg-zinc-700"
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform ${
                config.preserve_folder_structure
                  ? "translate-x-[18px]"
                  : "translate-x-1"
              }`}
            />
          </span>
        </button>
      </section>

      {/* Conversion Defaults */}
      <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div>
          <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {t("settings.defaultsTitle")}
          </h3>
          <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
            {t("settings.defaultsDesc")}
          </p>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-xs">
            <span className="font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.jpegQualityLabel")}
            </span>
            <span className="font-mono font-semibold text-indigo-600 dark:text-indigo-300">
              {formatPercent(config.jpeg_quality)}
            </span>
          </div>
          <input
            type="range"
            min={60}
            max={100}
            step={5}
            value={config.jpeg_quality}
            onChange={(e) => onUpdate({ jpeg_quality: Number(e.target.value) })}
            className="h-2 w-full cursor-pointer appearance-none rounded-lg bg-zinc-200 accent-indigo-600 dark:bg-zinc-800"
          />
          <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
            {t("settings.jpegQualityHint")}
          </p>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between gap-2">
            <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.imageMaxSizeLabel")}
            </label>
            {(config.image_max_width !== null || config.image_max_height !== null) && (
              <button
                type="button"
                onClick={() => {
                  setWidthDraft("");
                  setHeightDraft("");
                  onUpdate({ image_max_width: null, image_max_height: null });
                }}
                className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium text-zinc-500 transition hover:bg-zinc-100 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
              >
                <X className="h-3 w-3" />
                <span>{t("common.clear")}</span>
              </button>
            )}
          </div>
          <div className="grid gap-2 sm:grid-cols-2">
            <input
              type="number"
              inputMode="numeric"
              min={16}
              max={16384}
              value={widthDraft}
              onChange={(e) => setWidthDraft(e.target.value)}
              onBlur={() => commitImageMaxDims()}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  commitImageMaxDims();
                }
              }}
              placeholder={t("settings.imageMaxWidthPlaceholder")}
              aria-label={t("settings.imageMaxWidthPlaceholder")}
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 font-mono text-xs text-zinc-900 outline-none placeholder:font-sans placeholder:text-zinc-400 focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder:text-zinc-500"
            />
            <input
              type="number"
              inputMode="numeric"
              min={16}
              max={16384}
              value={heightDraft}
              onChange={(e) => setHeightDraft(e.target.value)}
              onBlur={() => commitImageMaxDims()}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  commitImageMaxDims();
                }
              }}
              placeholder={t("settings.imageMaxHeightPlaceholder")}
              aria-label={t("settings.imageMaxHeightPlaceholder")}
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-1.5 font-mono text-xs text-zinc-900 outline-none placeholder:font-sans placeholder:text-zinc-400 focus:border-indigo-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder:text-zinc-500"
            />
          </div>
          <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
            {t("settings.imageMaxSizeHint")}
          </p>
        </div>

        <button
          type="button"
          role="switch"
          aria-checked={config.strip_metadata}
          onClick={() => onUpdate({ strip_metadata: !config.strip_metadata })}
          className={`flex w-full items-center justify-between gap-3 rounded-lg border p-3 text-left transition ${
            config.strip_metadata
              ? "border-indigo-500/50 bg-indigo-500/5 dark:border-indigo-400/50"
              : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
          }`}
        >
          <div className="flex min-w-0 flex-1 items-start gap-2.5">
            <ShieldOff className="mt-0.5 h-4 w-4 shrink-0 text-zinc-500 dark:text-zinc-400" />
            <div className="min-w-0">
              <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
                {t("settings.stripMetadataLabel")}
              </p>
              <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                {t("settings.stripMetadataDesc")}
              </p>
            </div>
          </div>
          <span
            aria-hidden="true"
            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition ${
              config.strip_metadata
                ? "bg-indigo-600"
                : "bg-zinc-300 dark:bg-zinc-700"
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform ${
                config.strip_metadata ? "translate-x-[18px]" : "translate-x-1"
              }`}
            />
          </span>
        </button>

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.pdfDpiLabel")}
            </label>
            <Select<number>
              fullWidth
              value={config.pdf_render_dpi}
              onChange={(dpi) => onUpdate({ pdf_render_dpi: dpi })}
              options={[
                { value: 100, label: t("settings.dpi100") },
                { value: 150, label: t("settings.dpi150") },
                { value: 200, label: t("settings.dpi200") },
                { value: 300, label: t("settings.dpi300") },
              ]}
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.timeoutLabel")}
            </label>
            <Select<number>
              fullWidth
              value={config.timeout_secs}
              onChange={(secs) => onUpdate({ timeout_secs: secs })}
              options={[
                { value: 60, label: t("settings.timeout60") },
                { value: 120, label: t("settings.timeout120") },
                { value: 300, label: t("settings.timeout300") },
                { value: 600, label: t("settings.timeout600") },
                { value: 1800, label: t("settings.timeout1800") },
              ]}
            />
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.audioBitrateLabel")}
            </label>
            <Select<number>
              fullWidth
              value={config.audio_bitrate_kbps}
              onChange={(kbps) => onUpdate({ audio_bitrate_kbps: kbps })}
              options={[
                { value: 128, label: t("settings.bitrate128") },
                { value: 192, label: t("settings.bitrate192") },
                { value: 256, label: t("settings.bitrate256") },
                { value: 320, label: t("settings.bitrate320") },
              ]}
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.videoQualityLabel")}
            </label>
            <Select<VideoQuality>
              fullWidth
              value={config.video_quality}
              onChange={(quality) => onUpdate({ video_quality: quality })}
              options={[
                { value: "fast", label: t("settings.videoFast") },
                { value: "balanced", label: t("settings.videoBalanced") },
                { value: "high", label: t("settings.videoHigh") },
              ]}
            />
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              {t("settings.videoResolutionLabel")}
            </label>
            <Select<VideoResolution>
              fullWidth
              value={config.video_resolution}
              onChange={(video_resolution) => onUpdate({ video_resolution })}
              options={[
                { value: "original", label: t("settings.videoResOriginal") },
                { value: "1080p", label: t("settings.videoRes1080p") },
                { value: "720p", label: t("settings.videoRes720p") },
                { value: "480p", label: t("settings.videoRes480p") },
              ]}
            />
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={config.mute_audio}
            onClick={() => onUpdate({ mute_audio: !config.mute_audio })}
            className={`flex w-full items-center justify-between gap-3 rounded-lg border p-3 text-left transition ${
              config.mute_audio
                ? "border-indigo-500/50 bg-indigo-500/5 dark:border-indigo-400/50"
                : "border-zinc-200 bg-zinc-50 hover:border-zinc-300 dark:border-zinc-800 dark:bg-zinc-950/60 dark:hover:border-zinc-700"
            }`}
          >
            <div className="flex min-w-0 flex-1 items-start gap-2.5">
              <VolumeX className="mt-0.5 h-4 w-4 shrink-0 text-zinc-500 dark:text-zinc-400" />
              <div className="min-w-0">
                <p className="text-xs font-medium text-zinc-900 dark:text-zinc-100">
                  {t("settings.muteAudioLabel")}
                </p>
                <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                  {t("settings.muteAudioDesc")}
                </p>
              </div>
            </div>
            <span
              aria-hidden="true"
              className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition ${
                config.mute_audio
                  ? "bg-indigo-600"
                  : "bg-zinc-300 dark:bg-zinc-700"
              }`}
            >
              <span
                className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform ${
                  config.mute_audio ? "translate-x-[18px]" : "translate-x-1"
                }`}
              />
            </span>
          </button>
        </div>

        <div>
          <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
            {t("settings.concurrencyLabel")}
          </label>
          <Select<number>
            fullWidth
            value={config.max_concurrency}
            onChange={(count) => onUpdate({ max_concurrency: count })}
            options={[
              { value: 1, label: t("settings.concurrency1") },
              { value: 2, label: t("settings.concurrencyN", { count: 2 }) },
              { value: 4, label: t("settings.concurrency4") },
              { value: 6, label: t("settings.concurrencyN", { count: 6 }) },
              { value: 8, label: t("settings.concurrencyN", { count: 8 }) },
            ]}
          />
          <p className="mt-1.5 text-[11px] text-zinc-500 dark:text-zinc-400">
            {t("settings.concurrencyHint")}
          </p>
        </div>
      </section>

      {/* Engines & Maintenance */}
      <section className="space-y-3 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              {t("settings.enginesTitle")}
            </h3>
            <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
              {t("settings.enginesDesc")}
            </p>
          </div>
          <button
            type="button"
            onClick={onRefreshEngines}
            disabled={refreshingEngines}
            className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${refreshingEngines ? "animate-spin" : ""}`} />
            <span>{t("settings.rescan")}</span>
          </button>
        </div>

        {installingEngines && (
          <div className="rounded-lg border border-indigo-500/30 bg-indigo-500/[0.06] p-3 dark:border-indigo-400/30 dark:bg-indigo-500/10">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex min-w-0 items-center gap-2">
                <Loader2 className="h-4 w-4 shrink-0 animate-spin text-indigo-600 dark:text-indigo-400" />
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                    {installProgress
                      ? `${packDisplayLabel(installProgress.pack_id, t)} — ${stageDisplayLabel(installProgress.stage, t)}`
                      : t("settings.installStageStarting")}
                  </p>
                  <p className="text-[11px] text-zinc-600 dark:text-zinc-400">
                    {installProgress && installProgress.total_packs > 1
                      ? t("settings.installProgressCount", {
                          current: installProgress.current_index,
                          total: installProgress.total_packs,
                        })
                      : ""}
                    {installProgress &&
                    installProgress.downloaded_bytes > 0 &&
                    installProgress.total_bytes &&
                    installProgress.total_bytes > 0
                      ? `${installProgress.total_packs > 1 ? " · " : ""}${(installProgress.downloaded_bytes / (1024 * 1024)).toFixed(1)} / ${(installProgress.total_bytes / (1024 * 1024)).toFixed(1)} MB`
                      : ""}
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={onCancelEngineInstall}
                className="inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-red-600 px-2.5 py-1.5 text-[11px] font-semibold text-white transition hover:bg-red-500"
              >
                <Square className="h-3 w-3 fill-current" />
                <span>{t("common.cancel")}</span>
              </button>
            </div>
            <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-indigo-200/70 dark:bg-indigo-950/70">
              {installProgress?.progress !== null &&
              installProgress?.progress !== undefined ? (
                <div
                  style={{ width: `${Math.max(2, installProgress.progress)}%` }}
                  className="h-full rounded-full bg-indigo-600 transition-all duration-150 dark:bg-indigo-400"
                />
              ) : (
                <div className="animate-prizel-indeterminate h-full w-2/5 rounded-full bg-indigo-600 dark:bg-indigo-400" />
              )}
            </div>
          </div>
        )}

        {!installingEngines && missingAutoPacks.length > 0 && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-indigo-500/25 bg-indigo-500/[0.05] p-3 dark:border-indigo-400/25 dark:bg-indigo-500/[0.08]">
            <div className="min-w-0 flex-1">
              <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                {t("settings.autoInstallTitle")}
              </p>
              <p className="mt-0.5 text-[11px] text-zinc-600 dark:text-zinc-400">
                {t("settings.autoInstallDesc", { count: missingEngines.length })}
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {missingRecommendedPacks.length > 0 && (
                <button
                  type="button"
                  onClick={() => onInstallEngines(recommendedEngineIds)}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-indigo-500"
                >
                  <Download className="h-3.5 w-3.5" />
                  <span>
                    {t("settings.installRecommendedBtn")}
                    {recommendedSizeHint ? ` (${recommendedSizeHint})` : ""}
                  </span>
                </button>
              )}
              {missingAutoPacks.length > missingRecommendedPacks.length && (
                <button
                  type="button"
                  onClick={() => onInstallEngines(allMissingEngineIds)}
                  className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
                    missingRecommendedPacks.length === 0
                      ? "bg-indigo-600 text-white hover:bg-indigo-500"
                      : "border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                  }`}
                >
                  <Download className="h-3.5 w-3.5" />
                  <span>
                    {t("settings.installAllMissingBtn")}
                    {allMissingSizeHint ? ` (${allMissingSizeHint})` : ""}
                  </span>
                </button>
              )}
            </div>
          </div>
        )}

        <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
          {engines.map((engine) => {
            const installCmd =
              showTerminalGuide && !engine.available
                ? getEngineInstallCommand(engine.id, guidePlatform)
                : null;
            const rowCopyKey = `engine-${engine.id}`;
            const planItem = planByEngineId.get(engine.id);
            const sizeHint = formatSizeMb(planItem?.estimated_bytes);
            const confirmingUninstall = confirmUninstallId === engine.id;
            return (
              <li key={engine.id} className="px-3 py-2 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          engine.available
                            ? "bg-emerald-500"
                            : "bg-zinc-400 dark:bg-zinc-600"
                        }`}
                      />
                      <span className="font-medium text-zinc-900 dark:text-zinc-100">
                        {getEngineName(engine.id, engine.name)}
                      </span>
                      <span className="text-[11px] text-zinc-500 dark:text-zinc-400">
                        {engine.available
                          ? t("settings.engineActive")
                          : t("settings.engineMissing")}
                      </span>
                      {engine.available && engine.managed && (
                        <span className="rounded-full border border-indigo-500/25 bg-indigo-500/10 px-1.5 py-0.5 text-[10px] font-medium text-indigo-700 dark:text-indigo-300">
                          {t("settings.engineManagedBadge")}
                        </span>
                      )}
                    </div>
                    {engine.path && (
                      <p className="mt-0.5 truncate pl-4 font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
                        {engine.path}
                      </p>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    {engine.version && (
                      <span className="max-w-[180px] truncate text-[11px] text-zinc-500 dark:text-zinc-400">
                        {engine.version}
                      </span>
                    )}
                    {!engine.available && planItem?.can_auto_install && (
                      <button
                        type="button"
                        disabled={installingEngines}
                        onClick={() => onInstallEngines([engine.id])}
                        className="inline-flex items-center gap-1 rounded-md border border-indigo-500/30 bg-indigo-500/10 px-2 py-1 text-[11px] font-medium text-indigo-700 transition hover:bg-indigo-500/20 disabled:opacity-50 dark:text-indigo-300"
                      >
                        <Download className="h-3 w-3 shrink-0" />
                        <span>
                          {t("settings.installOneBtn")}
                          {sizeHint ? ` (${sizeHint})` : ""}
                        </span>
                      </button>
                    )}
                    {!engine.available &&
                      !planItem?.can_auto_install &&
                      planItem?.download_url && (
                        <button
                          type="button"
                          onClick={() => onOpenUrl(planItem.download_url!)}
                          className="inline-flex items-center gap-1 rounded-md border border-zinc-300 bg-white px-2 py-1 text-[11px] font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
                        >
                          <ExternalLink className="h-3 w-3 shrink-0" />
                          <span>{t("settings.openDownloadPage")}</span>
                        </button>
                      )}
                    {engine.available &&
                      engine.managed &&
                      (confirmingUninstall ? (
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            disabled={installingEngines}
                            onClick={() => {
                              setConfirmUninstallId(null);
                              onUninstallManagedEngine(engine.id);
                            }}
                            className="inline-flex items-center gap-1 rounded-md bg-red-600 px-2 py-1 text-[11px] font-semibold text-white transition hover:bg-red-500 disabled:opacity-50"
                          >
                            <Trash2 className="h-3 w-3 shrink-0" />
                            <span>{t("settings.uninstallConfirm")}</span>
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmUninstallId(null)}
                            className="rounded-md border border-zinc-300 bg-white px-1.5 py-1 text-[11px] text-zinc-600 hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
                          >
                            {t("common.cancel")}
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          disabled={installingEngines}
                          onClick={() => setConfirmUninstallId(engine.id)}
                          className="inline-flex items-center gap-1 rounded-md border border-zinc-300 bg-transparent px-2 py-1 text-[11px] font-medium text-zinc-600 transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-600 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-400 dark:hover:text-red-300"
                        >
                          <Trash2 className="h-3 w-3 shrink-0" />
                          <span>{t("settings.uninstallBtn")}</span>
                        </button>
                      ))}
                  </div>
                </div>
                {installCmd && (
                  <div className="mt-1.5 flex items-center gap-2 pl-4">
                    <code className="min-w-0 flex-1 truncate rounded border border-zinc-200 bg-zinc-50 px-2 py-1 font-mono text-[10px] text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950/70 dark:text-zinc-300">
                      {installCmd}
                    </code>
                    <button
                      type="button"
                      onClick={() => handleCopyCommand(rowCopyKey, installCmd)}
                      title={
                        copiedKey === rowCopyKey
                          ? t("settings.copied")
                          : t("settings.copyCommand")
                      }
                      aria-label={t("settings.copyCommand")}
                      className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded border border-zinc-200 bg-white text-zinc-500 transition hover:bg-zinc-100 hover:text-zinc-800 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                    >
                      {copiedKey === rowCopyKey ? (
                        <Check className="h-3 w-3 text-emerald-500" />
                      ) : (
                        <Copy className="h-3 w-3" />
                      )}
                    </button>
                  </div>
                )}
              </li>
            );
          })}
        </ul>

        {missingEngines.length > 0 && combinedInstallCmd && (
          <div className="space-y-2">
            <button
              type="button"
              onClick={() => setShowTerminalGuide((prev) => !prev)}
              className="inline-flex items-center gap-1.5 text-[11px] font-medium text-zinc-500 transition hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-zinc-200"
            >
              <Terminal className="h-3.5 w-3.5" />
              <span>
                {showTerminalGuide
                  ? t("settings.hideTerminalGuide")
                  : t("settings.showTerminalGuide")}
              </span>
              {showTerminalGuide ? (
                <ChevronUp className="h-3.5 w-3.5" />
              ) : (
                <ChevronDown className="h-3.5 w-3.5" />
              )}
            </button>

            {showTerminalGuide && (
              <div className="space-y-2.5 rounded-lg border border-amber-500/25 bg-amber-500/5 p-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Terminal className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
                    <div>
                      <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                        {t("settings.installGuideTitle")}
                      </p>
                      <p className="text-[11px] text-zinc-600 dark:text-zinc-400">
                        {t("settings.installGuideDesc", {
                          count: missingEngines.length,
                        })}
                      </p>
                    </div>
                  </div>
                  <Select<HostPlatform>
                    value={guidePlatform}
                    onChange={setGuidePlatform}
                    options={PLATFORM_ORDER.map((p) => ({
                      value: p,
                      label: t(PLATFORM_LABEL_KEYS[p]),
                    }))}
                  />
                </div>

                <div>
                  <p className="mb-1 text-[10px] font-medium uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
                    {t("settings.installGuideAllCmd")}
                  </p>
                  <div className="flex items-center gap-2">
                    <code className="min-w-0 flex-1 overflow-x-auto whitespace-nowrap rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 font-mono text-[11px] text-zinc-800 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-200">
                      {combinedInstallCmd}
                    </code>
                    <button
                      type="button"
                      onClick={() => handleCopyCommand("combined", combinedInstallCmd)}
                      className="inline-flex shrink-0 items-center gap-1 rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-[11px] font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
                    >
                      {copiedKey === "combined" ? (
                        <>
                          <Check className="h-3 w-3 text-emerald-500" />
                          <span>{t("settings.copied")}</span>
                        </>
                      ) : (
                        <>
                          <Copy className="h-3 w-3" />
                          <span>{t("settings.copyCommand")}</span>
                        </>
                      )}
                    </button>
                  </div>
                </div>

                <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
                  {t("settings.installGuideRescanHint")}
                </p>
              </div>
            )}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void handleCleanup()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-3 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>{t("settings.cleanupTemp")}</span>
            </button>
            {cleanupCount !== null && (
              <span className="text-xs text-zinc-500 dark:text-zinc-400">
                {cleanupCount > 0
                  ? t("settings.cleanupDone", { count: cleanupCount })
                  : t("settings.cleanupNone")}
              </span>
            )}
          </div>

          {confirmReset ? (
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => {
                  setConfirmReset(false);
                  onResetDefaults();
                }}
                className="inline-flex items-center gap-1.5 rounded-lg bg-red-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-red-500"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                <span>{t("settings.resetConfirm")}</span>
              </button>
              <button
                type="button"
                onClick={() => setConfirmReset(false)}
                className="rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
              >
                {t("common.cancel")}
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setConfirmReset(true)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-transparent px-3 py-1.5 text-xs font-medium text-zinc-600 transition hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              <span>{t("settings.resetDefaults")}</span>
            </button>
          )}
        </div>
      </section>

      {/* About */}
      <section className="rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              {t("settings.aboutTitle")}
            </h3>
            <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
              {t("settings.aboutDesc")}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <span className="rounded-full border border-zinc-200 bg-zinc-50 px-2.5 py-1 font-mono text-xs font-medium text-zinc-700 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-300">
              Prizel v{appVersion}
            </span>
            <button
              type="button"
              disabled={checkingUpdate}
              onClick={() => {
                setCheckingUpdate(true);
                setUpdateError(null);
                setUpdateResult(null);
                void checkForUpdates()
                  .then((res) => {
                    if (mountedRef.current) setUpdateResult(res);
                  })
                  .catch((err: unknown) => {
                    if (mountedRef.current) {
                      setUpdateError(err instanceof Error ? err.message : String(err));
                    }
                  })
                  .finally(() => {
                    if (mountedRef.current) setCheckingUpdate(false);
                  });
              }}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 disabled:cursor-not-allowed disabled:opacity-60 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
            >
              {checkingUpdate ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <RefreshCw className="h-3.5 w-3.5" />
              )}
              <span>
                {checkingUpdate
                  ? t("settings.updateChecking")
                  : t("settings.checkUpdates")}
              </span>
            </button>
          </div>
        </div>

        <p className="mt-2 text-[11px] text-zinc-500 dark:text-zinc-400">
          {t("settings.updateManualHint")}
        </p>

        {updateResult && updateResult.update_available && (
          <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-indigo-500/30 bg-indigo-500/10 px-3 py-2 text-xs text-indigo-900 dark:text-indigo-200">
            <span className="font-medium">
              {t("settings.updateAvailable", {
                version: updateResult.latest_version,
              })}
            </span>
            <button
              type="button"
              onClick={() => onOpenUrl(updateResult.release_url)}
              className="inline-flex items-center gap-1 rounded-md bg-indigo-600 px-2.5 py-1 text-[11px] font-semibold text-white transition hover:bg-indigo-500"
            >
              <ExternalLink className="h-3 w-3" />
              <span>{t("settings.updateOpenRelease")}</span>
            </button>
          </div>
        )}

        {updateResult && !updateResult.update_available && (
          <div className="mt-2.5 flex items-center gap-1.5 text-xs text-emerald-700 dark:text-emerald-400">
            <Check className="h-3.5 w-3.5 shrink-0" />
            <span>
              {t("settings.updateUpToDate", {
                version: updateResult.current_version,
              })}
            </span>
          </div>
        )}

        {updateError && (
          <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-900 dark:text-amber-200">
            <span>
              {updateError === "rate_limited"
                ? t("settings.updateRateLimited")
                : t("settings.updateFailed")}
            </span>
            <button
              type="button"
              onClick={() => onOpenUrl("https://github.com/bartutpc/prizel/releases")}
              className="inline-flex items-center gap-1 rounded-md border border-amber-500/40 bg-white px-2.5 py-1 text-[11px] font-medium text-amber-900 transition hover:bg-amber-50 dark:bg-zinc-900 dark:text-amber-200 dark:hover:bg-zinc-800"
            >
              <ExternalLink className="h-3 w-3" />
              <span>{t("settings.updateOpenReleasesPage")}</span>
            </button>
          </div>
        )}

        {configPath && (
          <p className="mt-3 truncate border-t border-zinc-100 pt-2.5 font-mono text-[10px] text-zinc-400 dark:border-zinc-800/70 dark:text-zinc-500">
            {t("settings.configFileLabel", { path: configPath })}
          </p>
        )}
      </section>
    </div>
  );
}
