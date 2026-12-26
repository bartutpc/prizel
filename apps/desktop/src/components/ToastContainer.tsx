import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useI18n } from "../i18n";

export type ToastKind = "success" | "error" | "warning" | "info";

export interface ToastItem {
  id: string;
  kind: ToastKind;
  title: string;
  detail?: string;
}

interface ToastContainerProps {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
}

const STYLE_BY_KIND: Record<
  ToastKind,
  { icon: typeof CheckCircle2; iconClass: string; borderClass: string }
> = {
  success: {
    icon: CheckCircle2,
    iconClass: "text-emerald-600 dark:text-emerald-400",
    borderClass: "border-emerald-500/30",
  },
  error: {
    icon: XCircle,
    iconClass: "text-red-600 dark:text-red-400",
    borderClass: "border-red-500/30",
  },
  warning: {
    icon: AlertTriangle,
    iconClass: "text-amber-600 dark:text-amber-400",
    borderClass: "border-amber-500/35",
  },
  info: {
    icon: Info,
    iconClass: "text-indigo-600 dark:text-indigo-400",
    borderClass: "border-zinc-200 dark:border-zinc-800",
  },
};

export function ToastContainer({ toasts, onDismiss }: ToastContainerProps) {
  const { t } = useI18n();
  if (toasts.length === 0) return null;

  return (
    <div className="pointer-events-none fixed bottom-20 right-4 z-40 flex w-[320px] max-w-[calc(100vw-2rem)] flex-col gap-2 md:bottom-20 md:right-6">
      {toasts.map((toast) => {
        const meta = STYLE_BY_KIND[toast.kind];
        const Icon = meta.icon;
        return (
          <div
            key={toast.id}
            role="status"
            className={`animate-prizel-fade-up pointer-events-auto flex items-start gap-2.5 rounded-xl border bg-white/95 p-3 shadow-lg backdrop-blur dark:bg-[#141418]/95 ${meta.borderClass}`}
          >
            <Icon className={`mt-0.5 h-4 w-4 shrink-0 ${meta.iconClass}`} />
            <div className="min-w-0 flex-1">
              <p className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                {toast.title}
              </p>
              {toast.detail && (
                <p className="mt-0.5 break-words text-[11px] text-zinc-500 dark:text-zinc-400">
                  {toast.detail}
                </p>
              )}
            </div>
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              title={t("common.dismiss")}
              aria-label={t("common.dismiss")}
              className="rounded p-0.5 text-zinc-400 transition hover:bg-zinc-100 hover:text-zinc-700 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
