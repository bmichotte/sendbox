// The language the windows speak, decided by the shell (crates/sendbox-app/src/language.rs) so
// that both windows and the shell always agree, and the strings they show in it.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { createContext, type ReactNode, useContext, useEffect, useState } from "react";
import { en, type Strings } from "./i18n/en";
import type { RichText } from "./i18n/format";
import { fr } from "./i18n/fr";
import { stopListening } from "./live";

/** A language Sendbox speaks. Mirrors `Lang` in the shell. */
export type Lang = "en" | "fr";

const STRINGS: Record<Lang, Strings> = { en, fr };

/** Each language by its own name, whatever the language the windows speak. */
export const LANGUAGE_NAMES: Record<Lang, string> = { en: "English", fr: "Français" };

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
 * Renders `children` in the language the shell speaks, once known, and again in each new one. It
 * also gives the page that language, for screen readers.
 */
export function LanguageProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang | null>(null);

  useEffect(() => {
    let active = true;
    let changes = 0;
    const listening = onLanguageChanged((next) => {
      changes++;
      if (active) setLang(next);
    });
    // Asked once listening, so that no change slips in between; a change heard while asking is
    // newer than the answer. Without an answer, English rather than nothing.
    listening
      .then(() => getLanguage())
      .then(
        (current) => {
          if (active && changes === 0) setLang(current);
        },
        () => {
          if (active && changes === 0) setLang("en");
        },
      );
    return () => {
      active = false;
      stopListening(listening);
    };
  }, []);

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
  return STRINGS[useLanguage()];
}

/** Shows `text`, its code parts in a monospace font. */
export function Rich({ text }: { text: RichText }) {
  return text.map((part, index) =>
    typeof part === "string" ? (
      part
    ) : (
      <code key={index} className="font-mono">
        {part.code}
      </code>
    ),
  );
}
