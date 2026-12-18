// What the dictionaries build their strings with: plurals, and text with code in it.

/** Text with code in it, such as an address: plain strings and `code()` parts, in order. */
export type RichText = (string | { code: string })[];

/** A part of a `RichText` shown as code. */
export function code(text: string): { code: string } {
  return { code: text };
}

/** `forms.one` or `forms.other`, as the plural rules of `lang` choose for `count`. */
export function plural(lang: string, count: number, forms: { one: string; other: string }): string {
  return new Intl.PluralRules(lang).select(count) === "one" ? forms.one : forms.other;
}
