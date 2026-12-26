import {
  ArrowLeftRight,
  FileStack,
  History,
  Monitor,
  Moon,
  Settings,
  Sun,
} from "lucide-react";
import type { ThemeMode } from "../lib/tauri";
import { useI18n, type TranslationKey } from "../i18n";

export type AppTab = "convert" | "pdf_tools" | "history" | "settings";

interface SidebarProps {
  activeTab: AppTab;
  queueCount: number;
  queueRunning: boolean;
  historyCount: number;
  theme: ThemeMode;
  onTabChange: (tab: AppTab) => void;
  onCycleTheme: () => void;
}

const THEME_META: Record<ThemeMode, { labelKey: TranslationKey; icon: typeof Moon }> = {
  dark: { labelKey: "nav.themeDark", icon: Moon },
  light: { labelKey: "nav.themeLight", icon: Sun },
  system: { labelKey: "nav.themeSystem", icon: Monitor },
};

const NAV_ITEMS: Array<{ id: AppTab; labelKey: TranslationKey; icon: typeof ArrowLeftRight }> = [
  { id: "convert", labelKey: "nav.convert", icon: ArrowLeftRight },
  { id: "pdf_tools", labelKey: "nav.pdfTools", icon: FileStack },
  { id: "history", labelKey: "nav.history", icon: History },
  { id: "settings", labelKey: "nav.settings", icon: Settings },
];

export function Sidebar({
  activeTab,
  queueCount,
  queueRunning,
  historyCount,
  theme,
  onTabChange,
  onCycleTheme,
}: SidebarProps) {
  const { t } = useI18n();
  const themeMeta = THEME_META[theme];
  const ThemeIcon = themeMeta.icon;
  const themeLabel = t(themeMeta.labelKey);

  const badgeFor = (id: AppTab): number => {
    if (id === "convert") return queueCount;
    if (id === "history") return historyCount;
    return 0;
  };

  return (
    <>
      {/* Desktop Left Sidebar */}
      <aside className="hidden w-56 shrink-0 flex-col border-r border-zinc-200/90 bg-white px-3 py-4 dark:border-zinc-800/80 dark:bg-[#0d0d10] md:flex">
        <div className="mb-6 flex items-center gap-2.5 px-2">
          <svg
            viewBox="0 0 512 512"
            className="h-7 w-7 shrink-0 rounded-lg shadow-sm shadow-indigo-500/20"
            aria-hidden="true"
          >
            <defs>
              <linearGradient id="prizel-mark-bg" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#312e81" />
                <stop offset="52%" stopColor="#4f46e5" />
                <stop offset="100%" stopColor="#7c3aed" />
              </linearGradient>
            </defs>
            <rect width="512" height="512" rx="112" fill="url(#prizel-mark-bg)" />
            <polygon points="256,104 136,256 256,224" fill="#ffffff" />
            <polygon points="256,104 376,256 256,224" fill="#c7d2fe" />
            <polygon points="136,256 256,408 256,224" fill="#67e8f9" fillOpacity="0.92" />
            <polygon points="376,256 256,408 256,224" fill="#e9d5ff" fillOpacity="0.92" />
          </svg>
          <div className="flex items-baseline gap-2">
            <span className="text-[15px] font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
              Prizel
            </span>
            <span className="font-mono text-[10px] font-medium text-zinc-400 dark:text-zinc-500">
              v1.0.1
            </span>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1">
          {NAV_ITEMS.map(({ id, labelKey, icon: Icon }) => {
            const active = activeTab === id;
            const badge = badgeFor(id);
            const label = t(labelKey);
            return (
              <button
                key={id}
                type="button"
                onClick={() => onTabChange(id)}
                className={`group relative flex items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-[13px] font-medium transition ${
                  active
                    ? "bg-zinc-100 text-zinc-950 dark:bg-zinc-800/80 dark:text-zinc-50"
                    : "text-zinc-600 hover:bg-zinc-100/70 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800/40 dark:hover:text-zinc-200"
                }`}
              >
                {active && (
                  <span className="absolute left-0 top-1/2 h-4 w-[3px] -translate-y-1/2 rounded-r-full bg-indigo-500" />
                )}
                <span className="flex min-w-0 items-center gap-2.5">
                  <Icon
                    className={`h-4 w-4 shrink-0 ${
                      active
                        ? "text-indigo-600 dark:text-indigo-400"
                        : "text-zinc-400 group-hover:text-zinc-600 dark:text-zinc-500 dark:group-hover:text-zinc-300"
                    }`}
                  />
                  <span className="truncate">{label}</span>
                </span>
                {badge > 0 && (
                  <span
                    className={`inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 py-0.5 font-mono text-[10px] font-semibold leading-none ${
                      active
                        ? "bg-indigo-500/15 text-indigo-700 dark:text-indigo-300"
                        : "bg-zinc-200/80 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400"
                    }`}
                  >
                    {id === "convert" && queueRunning && (
                      <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-indigo-500" />
                    )}
                    {badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        <div className="mt-4 space-y-2.5 border-t border-zinc-200/80 pt-3.5 dark:border-zinc-800/80">
          <div className="space-y-1.5 px-2 text-[11px] text-zinc-500">
            <div className="flex items-center justify-between gap-2">
              <span className="truncate">{t("nav.shortcutAddFiles")}</span>
              <kbd className="shrink-0 rounded border border-zinc-200 bg-zinc-50 px-1.5 py-0.5 font-mono text-[10px] text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                Ctrl+O
              </kbd>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="truncate">{t("nav.shortcutConvert")}</span>
              <kbd className="shrink-0 rounded border border-zinc-200 bg-zinc-50 px-1.5 py-0.5 font-mono text-[10px] text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400">
                Ctrl+↵
              </kbd>
            </div>
          </div>

          <button
            type="button"
            onClick={onCycleTheme}
            title={t("nav.cycleThemeTitle")}
            className="flex w-full items-center justify-between rounded-lg border border-zinc-200/90 bg-zinc-50 px-2.5 py-1.5 text-xs font-medium text-zinc-700 transition hover:border-zinc-300 hover:bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-900/70 dark:text-zinc-300 dark:hover:border-zinc-700 dark:hover:bg-zinc-800"
          >
            <span className="flex min-w-0 items-center gap-2">
              <ThemeIcon className="h-3.5 w-3.5 shrink-0 text-zinc-500 dark:text-zinc-400" />
              <span className="truncate">{themeLabel}</span>
            </span>
          </button>
        </div>
      </aside>

      {/* Mobile / Narrow Top Header */}
      <header className="flex items-center justify-between border-b border-zinc-200/90 bg-white px-4 py-2.5 dark:border-zinc-800/80 dark:bg-[#0d0d10] md:hidden">
        <div className="flex items-center gap-2">
          <svg
            viewBox="0 0 512 512"
            className="h-6 w-6 shrink-0 rounded-md"
            aria-hidden="true"
          >
            <defs>
              <linearGradient id="prizel-mark-bg-sm" x1="0%" y1="0%" x2="100%" y2="100%">
                <stop offset="0%" stopColor="#312e81" />
                <stop offset="52%" stopColor="#4f46e5" />
                <stop offset="100%" stopColor="#7c3aed" />
              </linearGradient>
            </defs>
            <rect width="512" height="512" rx="112" fill="url(#prizel-mark-bg-sm)" />
            <polygon points="256,104 136,256 256,224" fill="#ffffff" />
            <polygon points="256,104 376,256 256,224" fill="#c7d2fe" />
            <polygon points="136,256 256,408 256,224" fill="#67e8f9" fillOpacity="0.92" />
            <polygon points="376,256 256,408 256,224" fill="#e9d5ff" fillOpacity="0.92" />
          </svg>
          <span className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            Prizel
          </span>
          <span className="font-mono text-[10px] text-zinc-400">v1.0.1</span>
        </div>
        <button
          type="button"
          onClick={onCycleTheme}
          title={themeLabel}
          className="inline-flex h-7 w-7 items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 text-zinc-600 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300"
        >
          <ThemeIcon className="h-3.5 w-3.5" />
        </button>
      </header>

      {/* Mobile / Narrow Bottom Nav Bar */}
      <nav className="fixed bottom-0 left-0 right-0 z-30 flex items-center justify-around border-t border-zinc-200/90 bg-white/95 px-2 py-1.5 backdrop-blur dark:border-zinc-800/80 dark:bg-[#0d0d10]/95 md:hidden">
        {NAV_ITEMS.map(({ id, labelKey, icon: Icon }) => {
          const active = activeTab === id;
          const badge = badgeFor(id);
          const label = t(labelKey);
          return (
            <button
              key={id}
              type="button"
              onClick={() => onTabChange(id)}
              className={`relative flex min-w-0 flex-1 flex-col items-center gap-0.5 rounded-lg px-1 py-1 text-[10px] font-medium transition ${
                active
                  ? "text-indigo-600 dark:text-indigo-400"
                  : "text-zinc-500 dark:text-zinc-400"
              }`}
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span className="max-w-full truncate">{label}</span>
              {badge > 0 && (
                <span className="absolute right-2 top-0.5 inline-flex items-center gap-0.5 rounded-full bg-indigo-500 px-1 font-mono text-[9px] font-semibold leading-tight text-white">
                  {id === "convert" && queueRunning && (
                    <span className="h-1 w-1 animate-pulse rounded-full bg-white" />
                  )}
                  {badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>
    </>
  );
}
