export type Lang = "fr" | "en" | "es" | "de";

/** Other languages must have exactly the French keys. */
export function defineStrings<T extends Record<string, string>>(fr: T, others: Record<Exclude<Lang, "fr">, Record<keyof T, string>>) {
  return { fr, ...others } as Record<Lang, Record<keyof T, string>>;
}
