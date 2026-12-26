import {
  Check,
  Folder,
  Globe,
  Monitor,
  Moon,
  RefreshCw,
  RotateCcw,
  Sun,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import {
  LANGUAGE_NATIVE_NAMES,
  useI18n,
  type AppLanguage,
  type TranslationKey,
} from "../i18n";
import type {
  AppConfig,
  ConflictPolicy,
  EngineInfo,
  MultiPagePdfMode,
  ThemeMode,
  VideoQuality,
} from "../lib/tauri";
import { Select } from "./Select";

interface SettingsPanelProps {
  config: AppConfig;
  configPath: string;
  engines: EngineInfo[];
  refreshingEngines: boolean;
  savedNotice: boolean;
  onUpdate: (patch: Partial<AppConfig>) => void;
  onPickDefaultOutputDir: () => void;
  onRefreshEngines: () => void;
  onCleanupTemp: () => Promise<number>;
  onResetDefaults: () => void;
}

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
  refreshingEngines,
  savedNotice,
  onUpdate,
  onPickDefaultOutputDir,
  onRefreshEngines,
  onCleanupTemp,
  onResetDefaults,
}: SettingsPanelProps) {
  const { t, systemLocale, getEngineName, formatPercent } = useI18n();
  const [cleanupCount, setCleanupCount] = useState<number | null>(null);

  const handleCleanup = async () => {
    const count = await onCleanupTemp();
    setCleanupCount(count);
    window.setTimeout(() => setCleanupCount(null), 3000);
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

        <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
          {engines.map((engine) => (
            <li
              key={engine.id}
              className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs"
            >
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span
                    className={`h-2 w-2 rounded-full ${
                      engine.available ? "bg-emerald-500" : "bg-zinc-400 dark:bg-zinc-600"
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
                </div>
                {engine.path && (
                  <p className="mt-0.5 truncate pl-4 font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
                    {engine.path}
                  </p>
                )}
              </div>
              <span className="max-w-[260px] truncate text-[11px] text-zinc-500 dark:text-zinc-400">
                {engine.version ?? "-"}
              </span>
            </li>
          ))}
        </ul>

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

          <button
            type="button"
            onClick={onResetDefaults}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-transparent px-3 py-1.5 text-xs font-medium text-zinc-600 transition hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>{t("settings.resetDefaults")}</span>
          </button>
        </div>

        {configPath && (
          <p className="truncate pt-1 font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
            {t("settings.configFileLabel", { path: configPath })}
          </p>
        )}
      </section>
    </div>
  );
}
