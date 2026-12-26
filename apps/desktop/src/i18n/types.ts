import type { tr } from "./locales/tr";

export type AppLanguage = "auto" | "tr" | "en" | "es" | "de" | "zh-CN";
export type ResolvedLocale = "tr" | "en" | "es" | "de" | "zh-CN";

export const SUPPORTED_LOCALES: ResolvedLocale[] = [
  "tr",
  "en",
  "es",
  "de",
  "zh-CN",
];

export const LANGUAGE_NATIVE_NAMES: Record<ResolvedLocale, string> = {
  tr: "Türkçe",
  en: "English",
  es: "Español",
  de: "Deutsch",
  "zh-CN": "简体中文",
};

export type TranslationKey = keyof typeof tr;
export type Translations = Record<TranslationKey, string>;
export type TranslateParams = Record<string, string | number>;
