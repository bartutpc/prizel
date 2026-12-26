import { CheckCheck, RotateCw } from "lucide-react";
import { useI18n } from "../i18n";
import type { QueueRow } from "./FileList";

interface QueueProgressBarProps {
  rows: QueueRow[];
  queueRunning: boolean;
  onRetryFailed: () => void;
  onClearCompleted: () => void;
}

export function QueueProgressBar({
  rows,
  queueRunning,
  onRetryFailed,
  onClearCompleted,
}: QueueProgressBarProps) {
  const { t } = useI18n();
  if (rows.length === 0) return null;

  const total = rows.length;
  const completed = rows.filter((r) => r.status.state === "completed").length;
  const failed = rows.filter((r) => r.status.state === "failed").length;
  const cancelled = rows.filter((r) => r.status.state === "cancelled").length;
  const running = rows.filter((r) => r.status.state === "running").length;

  const touched = completed + failed + cancelled + running;
  if (!queueRunning && touched === 0) return null;

  const pct = (count: number) => `${(count / total) * 100}%`;
  const retryableCount = failed + cancelled;

  return (
    <div className="mt-4 rounded-xl border border-zinc-200/90 bg-white px-4 py-3 dark:border-zinc-800/80 dark:bg-[#111114]">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <span className="font-semibold text-zinc-900 dark:text-zinc-100">
            {t("queue.progressSummary", { completed, total })}
          </span>
          {running > 0 && (
            <span className="text-indigo-600 dark:text-indigo-400">
              · {t("queue.runningCount", { count: running })}
            </span>
          )}
          {failed > 0 && (
            <span className="text-red-600 dark:text-red-400">
              · {t("queue.failedCount", { count: failed })}
            </span>
          )}
          {cancelled > 0 && (
            <span className="text-amber-600 dark:text-amber-400">
              · {t("queue.cancelledCount", { count: cancelled })}
            </span>
          )}
        </div>

        {!queueRunning && (retryableCount > 0 || completed > 0) && (
          <div className="flex flex-wrap items-center gap-2">
            {retryableCount > 0 && (
              <button
                type="button"
                onClick={onRetryFailed}
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-[11px] font-medium text-zinc-700 transition hover:border-zinc-300 hover:bg-zinc-100 dark:border-zinc-700/80 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
              >
                <RotateCw className="h-3 w-3" />
                <span>{t("queue.retryFailed", { count: retryableCount })}</span>
              </button>
            )}
            {completed > 0 && (
              <button
                type="button"
                onClick={onClearCompleted}
                className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-[11px] font-medium text-zinc-600 transition hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
              >
                <CheckCheck className="h-3 w-3" />
                <span>{t("queue.clearCompleted")}</span>
              </button>
            )}
          </div>
        )}
      </div>

      <div className="mt-2.5 flex h-1.5 w-full overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800/90">
        {completed > 0 && (
          <div
            style={{ width: pct(completed) }}
            className="h-full bg-emerald-500 transition-all duration-300"
          />
        )}
        {running > 0 && (
          <div
            style={{ width: pct(running) }}
            className="h-full animate-pulse bg-indigo-500 transition-all duration-300"
          />
        )}
        {cancelled > 0 && (
          <div
            style={{ width: pct(cancelled) }}
            className="h-full bg-amber-500 transition-all duration-300"
          />
        )}
        {failed > 0 && (
          <div
            style={{ width: pct(failed) }}
            className="h-full bg-red-500 transition-all duration-300"
          />
        )}
      </div>
    </div>
  );
}
