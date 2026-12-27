import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { EngineId, ErrorPayload } from "../lib/tauri";
import { de } from "./locales/de";
import { en } from "./locales/en";
import { es } from "./locales/es";
import { tr } from "./locales/tr";
import { zhCN } from "./locales/zh-CN";
import type {
  AppLanguage,
  ResolvedLocale,
  TranslateParams,
  TranslationKey,
  Translations,
} from "./types";

export {
  LANGUAGE_NATIVE_NAMES,
  SUPPORTED_LOCALES,
  type AppLanguage,
  type ResolvedLocale,
  type TranslateParams,
  type TranslationKey,
  type Translations,
} from "./types";

const DICTIONARIES: Record<ResolvedLocale, Translations> = {
  tr,
  en,
  es,
  de,
  "zh-CN": zhCN,
};

const LEGACY_NATIVE_RUST_NAME = "Yerleşik Rust";

export function detectSystemLocale(): ResolvedLocale {
  const candidates =
    typeof navigator !== "undefined"
      ? navigator.languages && navigator.languages.length > 0
        ? navigator.languages
        : navigator.language
          ? [navigator.language]
          : []
      : [];

  for (const raw of candidates) {
    const tag = raw.toLowerCase();
    if (tag === "tr" || tag.startsWith("tr-")) return "tr";
    if (tag === "en" || tag.startsWith("en-")) return "en";
    if (tag === "es" || tag.startsWith("es-")) return "es";
    if (tag === "de" || tag.startsWith("de-")) return "de";
    if (tag === "zh" || tag.startsWith("zh-")) return "zh-CN";
  }

  return "en";
}

export function resolveLocale(language: AppLanguage): ResolvedLocale {
  if (language === "auto") return detectSystemLocale();
  return language;
}

function interpolate(template: string, params?: TranslateParams): string {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (match, key: string) => {
    const val = params[key];
    return val === undefined ? match : String(val);
  });
}

function isErrorPayload(value: unknown): value is ErrorPayload {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof (value as { code: unknown }).code === "string"
  );
}

interface I18nContextValue {
  language: AppLanguage;
  locale: ResolvedLocale;
  systemLocale: ResolvedLocale;
  setLanguage: (lang: AppLanguage) => void;
  t: (key: TranslationKey, params?: TranslateParams) => string;
  getEngineName: (
    engine: EngineId | null | undefined,
    fallbackName?: string,
  ) => string;
  formatError: (err: unknown) => string;
  formatDuration: (ms: number) => string;
  formatTimestamp: (ms: number) => string;
  formatPercent: (value: number) => string;
}

const I18nContext = createContext<I18nContextValue | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [language, setLanguage] = useState<AppLanguage>("auto");
  const systemLocale = useMemo(() => detectSystemLocale(), []);
  const locale: ResolvedLocale = language === "auto" ? systemLocale : language;

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const t = useCallback(
    (key: TranslationKey, params?: TranslateParams): string => {
      const dict = DICTIONARIES[locale];
      return interpolate(dict[key], params);
    },
    [locale],
  );

  const getEngineName = useCallback(
    (engine: EngineId | null | undefined, fallbackName?: string): string => {
      if (engine === "native_rust" || fallbackName === LEGACY_NATIVE_RUST_NAME) {
        return t("engine.nativeRust");
      }
      if (fallbackName) return fallbackName;
      switch (engine) {
        case "libre_office":
          return "LibreOffice";
        case "pandoc":
          return "Pandoc";
        case "pdf_to_text":
          return "pdftotext";
        case "pdf_to_ppm":
          return "pdftoppm";
        case "ffmpeg":
          return "FFmpeg";
        case "ffprobe":
          return "ffprobe";
        case "rsvg_convert":
          return "rsvg-convert";
        case "heif_convert":
          return "heif-convert";
        case "avif_dec":
          return "avifdec";
        case "avif_enc":
          return "avifenc";
        case "unrar":
          return "unrar";
        default:
          return "";
      }
    },
    [t],
  );

  const formatError = useCallback(
    (err: unknown): string => {
      if (isErrorPayload(err)) {
        switch (err.code) {
          case "unsupported_format":
            return t("errors.unsupportedFormat", { path: err.path });
          case "engine_unavailable":
            return t("errors.engineUnavailable", {
              engine: getEngineName(null, err.engine),
            });
          case "conversion_failed":
            return t("errors.conversionFailed", {
              engine: getEngineName(null, err.engine),
              detail: err.detail,
            });
          case "empty_output":
            return t("errors.emptyOutput", {
              engine: getEngineName(null, err.engine),
            });
          case "timed_out":
            return t("errors.timedOut", {
              engine: getEngineName(null, err.engine),
              seconds: err.seconds,
            });
          case "file_already_exists":
            return t("errors.fileAlreadyExists", { path: err.path });
          case "cancelled":
            return t("errors.cancelled");
          case "io":
            return t("errors.io", { path: err.path, detail: err.detail });
          case "invalid_input":
            return t("errors.invalidInput", { detail: err.detail });
          case "path_not_a_file":
            return t("errors.pathNotAFile", { path: err.path });
          case "same_source_and_target":
            return t("errors.sameSourceAndTarget", { format: err.format });
          case "unsupported_conversion":
            return t("errors.unsupportedConversion", {
              source: err.source,
              target: err.target,
            });
          case "no_media_stream":
            return t("errors.noMediaStream");
          case "pdf_no_pages":
            return t("errors.pdfNoPages");
          case "pdf_empty_file":
            return t("errors.pdfEmptyFile", { path: err.path });
          case "pdf_invalid_page_number":
            return t("errors.pdfInvalidPageNumber", { value: err.value });
          case "pdf_invalid_page_range":
            return t("errors.pdfInvalidPageRange", {
              value: err.value,
              total: err.total,
            });
          case "pdf_page_out_of_range":
            return t("errors.pdfPageOutOfRange", {
              page: err.page,
              total: err.total,
            });
          case "pdf_range_empty":
            return t("errors.pdfRangeEmpty");
          case "pdf_merge_needs_two":
            return t("errors.pdfMergeNeedsTwo");
          case "pdf_extract_empty":
            return t("errors.pdfExtractEmpty");
          case "pdf_invalid_rotation":
            return t("errors.pdfInvalidRotation", { degrees: err.degrees });
          case "queue_empty":
            return t("errors.queueEmpty");
          case "queue_already_running":
            return t("errors.queueAlreadyRunning");
          case "reveal_failed":
            return t("errors.revealFailed", { detail: err.detail });
        }
      }
      if (err instanceof Error) return err.message;
      if (typeof err === "string") return err;
      return String(err);
    },
    [getEngineName, t],
  );

  const formatDuration = useCallback(
    (ms: number): string => {
      if (ms < 1000) return t("common.durationMs", { value: ms });
      return t("common.durationSec", { value: (ms / 1000).toFixed(1) });
    },
    [t],
  );

  const formatTimestamp = useCallback(
    (ms: number): string => {
      try {
        return new Intl.DateTimeFormat(locale, {
          day: "2-digit",
          month: "short",
          hour: "2-digit",
          minute: "2-digit",
        }).format(new Date(ms));
      } catch {
        return "";
      }
    },
    [locale],
  );

  const formatPercent = useCallback(
    (value: number): string => t("common.percent", { value }),
    [t],
  );

  const value = useMemo<I18nContextValue>(
    () => ({
      language,
      locale,
      systemLocale,
      setLanguage,
      t,
      getEngineName,
      formatError,
      formatDuration,
      formatTimestamp,
      formatPercent,
    }),
    [
      language,
      locale,
      systemLocale,
      t,
      getEngineName,
      formatError,
      formatDuration,
      formatTimestamp,
      formatPercent,
    ],
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error("useI18n must be used within I18nProvider");
  }
  return ctx;
}
