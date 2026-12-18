// The language the windows speak, decided by the shell (crates/sendbox-app/src/language.rs) so
// that both windows and the shell always agree, and the strings they show in it.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { createContext, type ReactNode, useContext, useEffect } from "react";
import { en, type Strings } from "./i18n/en";
import { fr } from "./i18n/fr";
import { useShellValue } from "./live";

/**
 * The languages Sendbox speaks, by code: each by its own name, whatever the language the windows
 * speak, and its strings. A language more is an entry more here.
 */
const LANGUAGES = {
  en: { name: "English", strings: en },
  fr: { name: "Français", strings: fr },
} satisfies Record<string, { name: string; strings: Strings }>;

/** A language Sendbox speaks. Mirrors `Lang` in the shell. */
export type Lang = keyof typeof LANGUAGES;

/** Each language Sendbox speaks, by its own name. */
export const LANGUAGE_NAMES = Object.entries(LANGUAGES).map(([lang, { name }]) => ({
  lang: lang as Lang,
  name,
}));

/** The language the windows speak now. */
export function getLanguage(): Promise<Lang> {
  return invoke("language");
}

/** Calls `handler` whenever the language changes, until the returned function is called. */
export function onLanguageChanged(handler: (lang: Lang) => void): Promise<UnlistenFn> {
  return listen<Lang>("language-changed", (event) => handler(event.payload));
}

const LanguageContext = createContext<Lang>("en");

/**
 * Renders `children` in the language the shell speaks, once known, and again in each new one;
 * in English if the shell cannot say. It also gives the page that language, for screen readers.
 */
export function LanguageProvider({ children }: { children: ReactNode }) {
  const lang = useShellValue<Lang>(getLanguage, onLanguageChanged, "en");

  useEffect(() => {
    if (lang !== null) document.documentElement.lang = lang;
  }, [lang]);

  // Nothing until the language is known, rather than a flash of English.
  return lang === null ? null : <LanguageContext value={lang}>{children}</LanguageContext>;
}

/** The language the windows speak, for dates and numbers. */
export function useLanguage(): Lang {
  return useContext(LanguageContext);
}

/** The strings of the language the windows speak. */
export function useStrings(): Strings {
  return LANGUAGES[useLanguage()].strings;
}
