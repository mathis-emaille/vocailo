export type Lang = "fr" | "en" | "es" | "de";

/** Déclare un groupe de textes : les autres langues doivent avoir exactement les clés du français. */
export function defineStrings<T extends Record<string, string>>(fr: T, others: Record<Exclude<Lang, "fr">, Record<keyof T, string>>) {
  return { fr, ...others } as Record<Lang, Record<keyof T, string>>;
}
