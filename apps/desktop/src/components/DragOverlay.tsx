import { FileUp } from "lucide-react";

interface DragOverlayProps {
  visible: boolean;
}

export function DragOverlay({ visible }: DragOverlayProps) {
  if (!visible) return null;

  return (
    <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-zinc-950/45 p-6 backdrop-blur-md">
      <div className="flex w-full max-w-md flex-col items-center justify-center rounded-2xl border-2 border-dashed border-indigo-400 bg-white/95 px-8 py-12 text-center shadow-2xl dark:bg-[#111114]/95">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-indigo-500/15 text-indigo-600 dark:text-indigo-400">
          <FileUp className="h-7 w-7" />
        </div>
        <p className="mt-4 text-base font-semibold text-zinc-900 dark:text-zinc-100">
          Dosyaları buraya bırak
        </p>
        <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
          Belgeler ve görseller doğrudan dönüştürme kuyruğuna eklenir.
        </p>
      </div>
    </div>
  );
}
