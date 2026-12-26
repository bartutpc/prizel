import { ArrowLeftRight, History, Settings } from "lucide-react";

export type AppTab = "convert" | "history" | "settings";

interface EngineBarProps {
  activeTab: AppTab;
  historyCount: number;
  onTabChange: (tab: AppTab) => void;
}

export function EngineBar({
  activeTab,
  historyCount,
  onTabChange,
}: EngineBarProps) {
  return (
    <header className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 bg-white/90 px-4 py-3 backdrop-blur dark:border-zinc-800/90 dark:bg-zinc-950/90 sm:px-6">
      <div className="flex items-center gap-2">
        <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-gradient-to-br from-indigo-500 to-indigo-700 shadow-sm">
          <div className="h-2.5 w-2.5 rotate-45 rounded-[2px] border-2 border-white" />
        </div>
        <h1 className="text-base font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
          Morpho
        </h1>
        <span className="rounded-md border border-indigo-500/30 bg-indigo-500/10 px-1.5 py-0.5 text-[11px] font-medium text-indigo-700 dark:text-indigo-300">
          v0.3-beta
        </span>
      </div>

      <nav className="inline-flex rounded-lg border border-zinc-200 bg-zinc-100 p-0.5 dark:border-zinc-800 dark:bg-zinc-900">
        <button
          type="button"
          onClick={() => onTabChange("convert")}
          className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
            activeTab === "convert"
              ? "bg-white text-zinc-900 shadow-xs dark:bg-zinc-800 dark:text-zinc-100"
              : "text-zinc-500 hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-zinc-200"
          }`}
        >
          <ArrowLeftRight className="h-3.5 w-3.5" />
          <span>Dönüştür</span>
        </button>

        <button
          type="button"
          onClick={() => onTabChange("history")}
          className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
            activeTab === "history"
              ? "bg-white text-zinc-900 shadow-xs dark:bg-zinc-800 dark:text-zinc-100"
              : "text-zinc-500 hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-zinc-200"
          }`}
        >
          <History className="h-3.5 w-3.5" />
          <span>Geçmiş</span>
          {historyCount > 0 && (
            <span className="rounded-full bg-zinc-200 px-1.5 py-0.5 text-[10px] font-semibold leading-none text-zinc-700 dark:bg-zinc-700 dark:text-zinc-200">
              {historyCount}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => onTabChange("settings")}
          className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
            activeTab === "settings"
              ? "bg-white text-zinc-900 shadow-xs dark:bg-zinc-800 dark:text-zinc-100"
              : "text-zinc-500 hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-zinc-200"
          }`}
        >
          <Settings className="h-3.5 w-3.5" />
          <span>Ayarlar</span>
        </button>
      </nav>
    </header>
  );
}
