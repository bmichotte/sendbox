// What the dictionaries build their strings with: plurals and file sizes, as each language has them.

/** `forms.one` or `forms.other`, as the plural rules of `lang` choose for `count`. */
export function plural(lang: string, count: number, forms: { one: string; other: string }): string {
  return new Intl.PluralRules(lang).select(count) === "one" ? forms.one : forms.other;
}

/**
 * `bytes` as people read them in `lang`, with its `units` from bytes up, each 1024 times the last:
 * whole bytes, then one decimal below 10 (512 B, 3.4 KB, 12 MB; 512 o, 3,4 Ko, 12 Mo).
 */
export function fileSize(lang: string, bytes: number, units: readonly string[]): string {
  let size = bytes;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  const decimals = unit > 0 && size < 10 ? 1 : 0;
  const amount = size.toLocaleString(lang, {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
    useGrouping: false,
  });
  // Never split from its unit at the end of a line.
  return `${amount}\u00a0${units[unit]}`;
}
