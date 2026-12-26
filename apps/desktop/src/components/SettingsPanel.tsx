import {
  Check,
  Folder,
  Monitor,
  Moon,
  RefreshCw,
  RotateCcw,
  Sun,
  Trash2,
} from "lucide-react";
import { useState } from "react";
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

const THEME_OPTIONS: Array<{ value: ThemeMode; label: string; icon: typeof Moon }> = [
  { value: "dark", label: "Koyu", icon: Moon },
  { value: "light", label: "Açık", icon: Sun },
  { value: "system", label: "Sistem", icon: Monitor },
];

const CONFLICT_OPTIONS: Array<{
  value: ConflictPolicy;
  label: string;
  desc: string;
}> = [
  { value: "rename", label: "Otomatik numaralandır", desc: "rapor_1.pdf" },
  { value: "overwrite", label: "Üzerine yaz", desc: "Mevcut dosyayı değiştir" },
  { value: "skip", label: "Atla", desc: "Mevcutsa hata bildirip geç" },
];

const MULTIPAGE_OPTIONS: Array<{
  value: MultiPagePdfMode;
  label: string;
  desc: string;
}> = [
  { value: "subfolder", label: "Alt klasör aç", desc: "rapor_sayfalar/sayfa_01.png" },
  { value: "flat", label: "Aynı klasöre kaydet", desc: "rapor_sayfa_01.png" },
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
  const [cleanupMsg, setCleanupMsg] = useState<string | null>(null);

  const handleCleanup = async () => {
    const count = await onCleanupTemp();
    setCleanupMsg(
      count > 0
        ? `${count} eski geçici klasör temizlendi.`
        : "Temizlenecek geçici klasör yok.",
    );
    window.setTimeout(() => setCleanupMsg(null), 3000);
  };

  return (
    <div className="space-y-5 pb-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold text-zinc-900 dark:text-zinc-100">
            Ayarlar
          </h2>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            Tüm değişiklikler otomatik olarak kaydedilir.
          </p>
        </div>

        {savedNotice && (
          <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 text-xs font-medium text-emerald-700 dark:text-emerald-300">
            <Check className="h-3 w-3" />
            <span>Kaydedildi</span>
          </span>
        )}
      </div>

      {/* Appearance */}
      <section className="rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
          Görünüm
        </h3>
        <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
          Arayüz temasını seç.
        </p>

        <div className="mt-3 grid grid-cols-3 gap-2">
          {THEME_OPTIONS.map(({ value, label, icon: Icon }) => {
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
                <Icon className="h-4 w-4" />
                <span>{label}</span>
              </button>
            );
          })}
        </div>
      </section>

      {/* Output & Files */}
      <section className="space-y-4 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div>
          <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            Çıktı &amp; Dosya Yönetimi
          </h3>
          <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
            Varsayılan hedef klasör ve dosya çakışma kuralları.
          </p>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-2.5 dark:border-zinc-800 dark:bg-zinc-950/60">
          <div className="flex min-w-0 items-center gap-2">
            <Folder className="h-4 w-4 shrink-0 text-zinc-500 dark:text-zinc-400" />
            <span className="truncate text-xs text-zinc-800 dark:text-zinc-200">
              {config.default_output_dir ?? "Kaynakla aynı klasör"}
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={onPickDefaultOutputDir}
              className="rounded-md border border-zinc-300 bg-white px-2.5 py-1 text-xs font-medium text-zinc-800 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
            >
              Klasör Seç
            </button>
            {config.default_output_dir && (
              <button
                type="button"
                onClick={() => onUpdate({ default_output_dir: null })}
                title="Kaynakla aynı klasöre dön"
                className="inline-flex h-6 w-6 items-center justify-center rounded-md text-zinc-500 transition hover:bg-zinc-200 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
              >
                <RotateCcw className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </div>

        <div>
          <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            Aynı isimde dosya zaten varsa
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
                    {opt.label}
                  </p>
                  <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                    {opt.desc}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
            Çok sayfalı PDF → Görsel çıktısı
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
                    {opt.label}
                  </p>
                  <p className="mt-0.5 font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
                    {opt.desc}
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
            Dönüştürme Varsayılanları
          </h3>
          <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
            Görsel sıkıştırma, PDF çözünürlüğü ve zaman aşımı sınırları.
          </p>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-xs">
            <span className="font-medium text-zinc-700 dark:text-zinc-300">
              Varsayılan JPG / Görsel → PDF kalitesi
            </span>
            <span className="font-mono font-semibold text-indigo-600 dark:text-indigo-300">
              %{config.jpeg_quality}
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
            WebP saf Rust ile kayıpsız (lossless) olarak kaydedilir; bu ayar JPG ve Görsel → PDF için kullanılır.
          </p>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              Varsayılan PDF → Görsel DPI
            </label>
            <Select<number>
              fullWidth
              value={config.pdf_render_dpi}
              onChange={(dpi) => onUpdate({ pdf_render_dpi: dpi })}
              options={[
                { value: 100, label: "100 DPI (Hızlı / küçük dosya)" },
                { value: 150, label: "150 DPI (Dengeli — önerilen)" },
                { value: 200, label: "200 DPI (Keskin)" },
                { value: 300, label: "300 DPI (Baskı kalitesi)" },
              ]}
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              Harici motor zaman aşımı
            </label>
            <Select<number>
              fullWidth
              value={config.timeout_secs}
              onChange={(secs) => onUpdate({ timeout_secs: secs })}
              options={[
                { value: 60, label: "60 saniye" },
                { value: 120, label: "120 saniye (önerilen)" },
                { value: 300, label: "300 saniye (5 dakika)" },
                { value: 600, label: "600 saniye (10 dakika)" },
                { value: 1800, label: "1800 saniye (30 dakika)" },
              ]}
            />
          </div>
        </div>

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              Varsayılan ses bit hızı
            </label>
            <Select<number>
              fullWidth
              value={config.audio_bitrate_kbps}
              onChange={(kbps) => onUpdate({ audio_bitrate_kbps: kbps })}
              options={[
                { value: 128, label: "128 kbps (Küçük dosya)" },
                { value: 192, label: "192 kbps (Dengeli — önerilen)" },
                { value: 256, label: "256 kbps (Yüksek)" },
                { value: 320, label: "320 kbps (Maksimum)" },
              ]}
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
              Varsayılan video kalitesi
            </label>
            <Select<VideoQuality>
              fullWidth
              value={config.video_quality}
              onChange={(quality) => onUpdate({ video_quality: quality })}
              options={[
                { value: "fast", label: "Hızlı (Düşük süre / boyut)" },
                { value: "balanced", label: "Dengeli (önerilen)" },
                { value: "high", label: "Yüksek (Maksimum netlik)" },
              ]}
            />
          </div>
        </div>

        <div>
          <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-zinc-300">
            Eşzamanlı işlem sayısı (paralel kuyruk)
          </label>
          <Select<number>
            fullWidth
            value={config.max_concurrency}
            onChange={(count) => onUpdate({ max_concurrency: count })}
            options={[
              { value: 1, label: "1 (Sıralı mod — en düşük RAM)" },
              { value: 2, label: "2 paralel işlem" },
              { value: 4, label: "4 paralel işlem (önerilen)" },
              { value: 6, label: "6 paralel işlem" },
              { value: 8, label: "8 paralel işlem" },
            ]}
          />
          <p className="mt-1.5 text-[11px] text-zinc-500 dark:text-zinc-400">
            Kaynak kullanımını korumak için LibreOffice ve FFmpeg aynı anda en fazla 2 paralel işlem çalıştırır.
          </p>
        </div>
      </section>

      {/* Engines & Maintenance */}
      <section className="space-y-3 rounded-xl border border-zinc-200/90 bg-white p-4 dark:border-zinc-800/80 dark:bg-[#111114]">
        <div className="flex items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
              Motorlar &amp; Bakım
            </h3>
            <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
              Algılanan dönüştürme motorları ve geçici dosya temizliği.
            </p>
          </div>
          <button
            type="button"
            onClick={onRefreshEngines}
            disabled={refreshingEngines}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-2.5 py-1.5 text-xs font-medium text-zinc-800 transition hover:bg-zinc-200 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${refreshingEngines ? "animate-spin" : ""}`} />
            <span>Yeniden Tara</span>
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
                    {engine.name}
                  </span>
                  <span className="text-[11px] text-zinc-500 dark:text-zinc-400">
                    {engine.available ? "Aktif" : "Bulunamadı"}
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
              <span>Geçici Dosyaları Temizle</span>
            </button>
            {cleanupMsg && (
              <span className="text-xs text-zinc-500 dark:text-zinc-400">
                {cleanupMsg}
              </span>
            )}
          </div>

          <button
            type="button"
            onClick={onResetDefaults}
            className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-300 bg-transparent px-3 py-1.5 text-xs font-medium text-zinc-600 transition hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-700 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>Varsayılanlara Sıfırla</span>
          </button>
        </div>

        {configPath && (
          <p className="truncate pt-1 font-mono text-[10px] text-zinc-400 dark:text-zinc-500">
            Ayar dosyası: {configPath}
          </p>
        )}
      </section>
    </div>
  );
}
