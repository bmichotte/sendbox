// Text with code in it, such as an address: the dictionaries give it, `Rich` shows it.

/** Plain strings and `code()` parts, in order. */
export type RichText = (string | { code: string })[];

/** A part of a `RichText` shown as code. */
export function code(text: string): { code: string } {
  return { code: text };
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
