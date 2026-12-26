import { FileText, Image as ImageIcon } from "lucide-react";
import type { Format, FormatCategory } from "../lib/tauri";
import type { QueueRow } from "./FileList";
import { Select, type SelectOption } from "./Select";

interface BulkTargetBarProps {
  rows: QueueRow[];
  queueRunning: boolean;
  onApplyCategory: (category: FormatCategory, target: Format) => void;
}

function collectCategoryOptions(
  rows: QueueRow[],
  category: FormatCategory,
): SelectOption<Format>[] {
  const map = new Map<Format, { label: string; available: boolean }>();
  for (const row of rows) {
    if (row.category !== category) continue;
    for (const opt of row.targets) {
      if (!opt.available) continue;
      if (!map.has(opt.format)) {
        map.set(opt.format, { label: opt.label, available: true });
      }
    }
  }
  return Array.from(map.entries()).map(([value, info]) => ({
    value,
    label: info.label,
  }));
}

export function BulkTargetBar({
  rows,
  queueRunning,
  onApplyCategory,
}: BulkTargetBarProps) {
  if (rows.length < 2 || queueRunning) return null;

  const docCount = rows.filter((r) => r.category === "document").length;
  const imgCount = rows.filter((r) => r.category === "image").length;

  const docOptions = docCount > 0 ? collectCategoryOptions(rows, "document") : [];
  const imgOptions = imgCount > 0 ? collectCategoryOptions(rows, "image") : [];

  if (docOptions.length === 0 && imgOptions.length === 0) return null;

  return (
    <div className="mt-4 flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-zinc-200 bg-white px-3.5 py-2.5 text-xs shadow-xs dark:border-zinc-800/90 dark:bg-zinc-900/60 dark:shadow-none">
      <span className="font-medium text-zinc-600 dark:text-zinc-400">
        Toplu hedef ({rows.length} dosya)
      </span>

      <div className="flex flex-wrap items-center gap-3">
        {docOptions.length > 0 && (
          <div className="flex items-center gap-2">
            <span className="inline-flex items-center gap-1 text-zinc-700 dark:text-zinc-300">
              <FileText className="h-3.5 w-3.5 text-zinc-500 dark:text-zinc-400" />
              <span>Tüm Belgeler ({docCount})</span>
            </span>
            <Select<Format>
              value={null}
              placeholder="Format seç"
              options={docOptions}
              onChange={(fmt) => onApplyCategory("document", fmt)}
            />
          </div>
        )}

        {imgOptions.length > 0 && (
          <div className="flex items-center gap-2">
            <span className="inline-flex items-center gap-1 text-zinc-700 dark:text-zinc-300">
              <ImageIcon className="h-3.5 w-3.5 text-sky-600 dark:text-sky-400" />
              <span>Tüm Görseller ({imgCount})</span>
            </span>
            <Select<Format>
              value={null}
              placeholder="Format seç"
              options={imgOptions}
              onChange={(fmt) => onApplyCategory("image", fmt)}
            />
          </div>
        )}
      </div>
    </div>
  );
}
