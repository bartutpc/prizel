import {
  Braces,
  Captions,
  FileArchive,
  FileSpreadsheet,
  FileText,
  Film,
  Image as ImageIcon,
  Music,
  Presentation,
} from "lucide-react";
import { useI18n, type TranslationKey } from "../i18n";
import type { Format, FormatCategory } from "../lib/tauri";
import type { QueueRow } from "./FileList";
import { Select, type SelectOption } from "./Select";

interface BulkTargetBarProps {
  rows: QueueRow[];
  queueRunning: boolean;
  onApplyCategory: (category: FormatCategory, target: Format) => void;
}

const CATEGORY_META: Array<{
  category: FormatCategory;
  labelKey: TranslationKey;
  icon: typeof FileText;
  iconClass: string;
}> = [
  { category: "document", labelKey: "category.document", icon: FileText, iconClass: "text-zinc-500 dark:text-zinc-400" },
  { category: "spreadsheet", labelKey: "category.spreadsheet", icon: FileSpreadsheet, iconClass: "text-emerald-600 dark:text-emerald-400" },
  { category: "presentation", labelKey: "category.presentation", icon: Presentation, iconClass: "text-orange-600 dark:text-orange-400" },
  { category: "image", labelKey: "category.image", icon: ImageIcon, iconClass: "text-sky-600 dark:text-sky-400" },
  { category: "video", labelKey: "category.video", icon: Film, iconClass: "text-amber-600 dark:text-amber-400" },
  { category: "audio", labelKey: "category.audio", icon: Music, iconClass: "text-emerald-600 dark:text-emerald-400" },
  { category: "data", labelKey: "category.data", icon: Braces, iconClass: "text-cyan-600 dark:text-cyan-400" },
  { category: "subtitle", labelKey: "category.subtitle", icon: Captions, iconClass: "text-violet-600 dark:text-violet-400" },
  { category: "archive", labelKey: "category.archive", icon: FileArchive, iconClass: "text-orange-600 dark:text-orange-400" },
];

function collectCategoryOptions(
  rows: QueueRow[],
  category: FormatCategory,
): SelectOption<Format>[] {
  const map = new Map<Format, string>();
  for (const row of rows) {
    if (row.category !== category) continue;
    for (const opt of row.targets) {
      if (!opt.available) continue;
      if (!map.has(opt.format)) {
        map.set(opt.format, opt.label);
      }
    }
  }
  return Array.from(map.entries()).map(([value, label]) => ({ value, label }));
}

export function BulkTargetBar({
  rows,
  queueRunning,
  onApplyCategory,
}: BulkTargetBarProps) {
  const { t } = useI18n();
  if (rows.length < 2 || queueRunning) return null;

  const activeGroups = CATEGORY_META.map((meta) => {
    const count = rows.filter((r) => r.category === meta.category).length;
    const options = count > 0 ? collectCategoryOptions(rows, meta.category) : [];
    return { ...meta, count, options };
  }).filter((g) => g.count > 0 && g.options.length > 0);

  if (activeGroups.length === 0) return null;

  return (
    <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-zinc-200/90 bg-white px-3.5 py-2.5 text-xs dark:border-zinc-800/80 dark:bg-[#111114]">
      <span className="font-medium text-zinc-500 dark:text-zinc-400">
        {t("convert.bulkTargetLabel", { count: rows.length })}
      </span>

      <div className="flex flex-wrap items-center gap-3">
        {activeGroups.map(({ category, labelKey, icon: Icon, iconClass, count, options }) => (
          <div key={category} className="flex items-center gap-2">
            <span className="inline-flex items-center gap-1 text-zinc-700 dark:text-zinc-300">
              <Icon className={`h-3.5 w-3.5 ${iconClass}`} />
              <span>
                {t(labelKey)} ({count})
              </span>
            </span>
            <Select<Format>
              value={null}
              placeholder={t("convert.bulkSelectFormat")}
              options={options}
              onChange={(fmt) => onApplyCategory(category, fmt)}
            />
          </div>
        ))}
      </div>
    </div>
  );
}
