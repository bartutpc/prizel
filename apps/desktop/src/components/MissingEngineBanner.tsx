import { Download, ExternalLink, Loader2, Settings, Square, Wrench } from "lucide-react";
import { useMemo } from "react";
import { useI18n, type TranslationKey } from "../i18n";
import type {
  EngineId,
  EngineInstallPlanItem,
  EngineInstallProgress,
  EngineInstallStage,
} from "../lib/tauri";
import type { QueueRow } from "./FileList";

interface MissingEngineBannerProps {
  rows: QueueRow[];
  installPlan: EngineInstallPlanItem[];
  installing: boolean;
  progress: EngineInstallProgress | null;
  onInstall: (engineIds: EngineId[]) => void;
  onCancelInstall: () => void;
  onOpenUrl: (url: string) => void;
  onOpenSettings: () => void;
}

const PACK_LABEL_KEYS: Record<string, TranslationKey> = {
  ffmpeg: "settings.packNameFfmpeg",
  poppler: "settings.packNamePoppler",
  pandoc: "settings.packNamePandoc",
  libavif: "settings.packNameLibavif",
  libreoffice: "settings.packNameLibreoffice",
  libheif: "settings.packNameLibheif",
  unrar: "settings.packNameUnrar",
  system_batch: "settings.packNameSystemBatch",
};

const STAGE_LABEL_KEYS: Record<EngineInstallStage, TranslationKey> = {
  starting: "settings.installStageStarting",
  downloading: "settings.installStageDownloading",
  verifying: "settings.installStageVerifying",
  extracting: "settings.installStageExtracting",
  installing: "settings.installStageInstalling",
  completed: "settings.installStageCompleted",
  failed: "toasts.engineInstallError",
  cancelled: "toasts.engineInstallCancelled",
};

export function formatSizeMb(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "";
  const mb = Math.max(1, Math.round(bytes / (1024 * 1024)));
  return `~${mb} MB`;
}

export function packDisplayLabel(
  packId: string,
  t: (key: TranslationKey) => string,
): string {
  const key = PACK_LABEL_KEYS[packId];
  return key ? t(key) : packId;
}

export function stageDisplayLabel(
  stage: EngineInstallStage,
  t: (key: TranslationKey) => string,
): string {
  return t(STAGE_LABEL_KEYS[stage]);
}

export function MissingEngineBanner({
  rows,
  installPlan,
  installing,
  progress,
  onInstall,
  onCancelInstall,
  onOpenUrl,
  onOpenSettings,
}: MissingEngineBannerProps) {
  const { t } = useI18n();

  const neededPacks = useMemo(() => {
    if (installPlan.length === 0 || rows.length === 0) return [];
    const blockingIds = new Set<EngineId>();
    const secondaryIds = new Set<EngineId>();

    for (const row of rows) {
      for (const opt of row.targets) {
        if (!opt.available) {
          if (row.targetFormat === null) blockingIds.add(opt.engine);
          else secondaryIds.add(opt.engine);
        }
      }
    }

    const orderedMissing = new Set<EngineId>([...blockingIds, ...secondaryIds]);
    if (orderedMissing.size === 0) return [];

    const byBlockingPriority: EngineInstallPlanItem[] = [];
    const bySecondary: EngineInstallPlanItem[] = [];

    for (const item of installPlan) {
      if (item.available) continue;
      if (item.engine_ids.some((id) => blockingIds.has(id))) {
        byBlockingPriority.push(item);
      } else if (item.engine_ids.some((id) => secondaryIds.has(id))) {
        bySecondary.push(item);
      }
    }

    return [...byBlockingPriority, ...bySecondary];
  }, [installPlan, rows]);

  if (installing) {
    const pct = progress?.progress ?? null;
    const stageText = progress
      ? stageDisplayLabel(progress.stage, t)
      : t("settings.installStageStarting");
    const packText = progress ? packDisplayLabel(progress.pack_id, t) : "";
    const downloadedMb =
      progress && progress.downloaded_bytes > 0
        ? (progress.downloaded_bytes / (1024 * 1024)).toFixed(1)
        : null;
    const totalMb =
      progress && progress.total_bytes && progress.total_bytes > 0
        ? (progress.total_bytes / (1024 * 1024)).toFixed(1)
        : null;

    return (
      <div className="mt-3 rounded-xl border border-indigo-500/30 bg-indigo-500/[0.06] p-3.5 dark:border-indigo-400/30 dark:bg-indigo-500/10">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2">
            <Loader2 className="h-4 w-4 shrink-0 animate-spin text-indigo-600 dark:text-indigo-400" />
            <div className="min-w-0">
              <p className="truncate text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                {packText ? `${packText} — ${stageText}` : stageText}
              </p>
              <p className="text-[11px] text-zinc-600 dark:text-zinc-400">
                {progress && progress.total_packs > 1
                  ? `${t("settings.installProgressCount", {
                      current: progress.current_index,
                      total: progress.total_packs,
                    })}${downloadedMb && totalMb ? ` · ${downloadedMb} / ${totalMb} MB` : ""}`
                  : downloadedMb && totalMb
                    ? `${downloadedMb} / ${totalMb} MB`
                    : ""}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onCancelInstall}
            className="inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-red-600 px-2.5 py-1.5 text-[11px] font-semibold text-white transition hover:bg-red-500"
          >
            <Square className="h-3 w-3 fill-current" />
            <span>{t("common.cancel")}</span>
          </button>
        </div>

        <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-indigo-200/70 dark:bg-indigo-950/70">
          {pct !== null ? (
            <div
              style={{ width: `${Math.max(2, pct)}%` }}
              className="h-full rounded-full bg-indigo-600 transition-all duration-150 dark:bg-indigo-400"
            />
          ) : (
            <div className="animate-prizel-indeterminate h-full w-2/5 rounded-full bg-indigo-600 dark:bg-indigo-400" />
          )}
        </div>
      </div>
    );
  }

  if (neededPacks.length === 0) return null;

  const autoPacks = neededPacks.filter((p) => p.can_auto_install);
  const autoEngineIds = autoPacks.flatMap((p) => p.engine_ids);
  const totalAutoBytes = autoPacks.reduce(
    (sum, p) => sum + (p.estimated_bytes ?? 0),
    0,
  );
  const totalSizeHint = formatSizeMb(totalAutoBytes);

  return (
    <div className="mt-3 rounded-xl border border-amber-500/30 bg-amber-500/[0.06] p-3.5 dark:border-amber-400/25 dark:bg-amber-500/[0.08]">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 flex-1 items-start gap-2.5">
          <Wrench className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
          <div className="min-w-0">
            <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
              {t("convert.missingEnginesTitle")}
            </p>
            <p className="mt-0.5 text-[11px] text-zinc-600 dark:text-zinc-400">
              {t("convert.missingEnginesDesc")}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {autoPacks.length >= 2 && (
            <button
              type="button"
              onClick={() => onInstall(autoEngineIds)}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 text-[11px] font-semibold text-white transition hover:bg-indigo-500"
            >
              <Download className="h-3.5 w-3.5" />
              <span>
                {t("convert.installAllNeeded")}
                {totalSizeHint ? ` (${totalSizeHint})` : ""}
              </span>
            </button>
          )}
          <button
            type="button"
            onClick={onOpenSettings}
            className="inline-flex items-center gap-1 rounded-lg border border-zinc-300 bg-white px-2.5 py-1.5 text-[11px] font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
          >
            <Settings className="h-3 w-3" />
            <span>{t("convert.openSettingsEngines")}</span>
          </button>
        </div>
      </div>

      <div className="mt-2.5 flex flex-wrap gap-1.5 pl-6">
        {neededPacks.map((item) => {
          const label = packDisplayLabel(item.pack_id, t);
          const sizeHint = formatSizeMb(item.estimated_bytes);
          if (item.can_auto_install) {
            return (
              <button
                key={item.pack_id}
                type="button"
                onClick={() => onInstall(item.engine_ids)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-indigo-500/30 bg-white px-2.5 py-1 text-[11px] font-medium text-indigo-700 transition hover:border-indigo-500/60 hover:bg-indigo-50 dark:border-indigo-400/30 dark:bg-zinc-900 dark:text-indigo-300 dark:hover:bg-indigo-500/15"
              >
                <Download className="h-3 w-3 shrink-0" />
                <span>
                  {t("convert.installPackAction", { pack: label })}
                  {sizeHint ? ` (${sizeHint})` : ""}
                </span>
              </button>
            );
          }
          if (item.download_url) {
            return (
              <button
                key={item.pack_id}
                type="button"
                onClick={() => onOpenUrl(item.download_url!)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-white px-2.5 py-1 text-[11px] font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800"
              >
                <ExternalLink className="h-3 w-3 shrink-0" />
                <span>{label}</span>
              </button>
            );
          }
          return null;
        })}
      </div>
    </div>
  );
}
