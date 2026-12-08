// Traduction de l'interface. Le français est la langue source : chaque fichier de `strings/`
// définit ses textes en français, puis en anglais, espagnol et allemand avec exactement les
// mêmes clés (vérifié par TypeScript).

import { useSyncExternalStore } from "react";
import type { Lang } from "./define";
import { app } from "./strings/app";
import { claude } from "./strings/claude";
import { dictation } from "./strings/dictation";
import { engines } from "./strings/engines";
import { record } from "./strings/record";
import { sessions } from "./strings/sessions";
import { stats } from "./strings/stats";

export type { Lang };
export { defineStrings } from "./define";
export const LANGS: { id: Lang; label: string }[] = [
  { id: "en", label: "English" },
  { id: "fr", label: "Français" },
  { id: "es", label: "Español" },
  { id: "de", label: "Deutsch" },
];

const INTL: Record<Lang, string> = { fr: "fr-FR", en: "en-US", es: "es-ES", de: "de-DE" };

// Ajouter ici chaque nouveau groupe de `strings/`.
const groups = [app, record, sessions, engines, dictation, stats, claude] as const;

type Merge<G> = G extends readonly [infer H, ...infer R] ? (H extends Record<Lang, infer D> ? D : never) & Merge<R> : unknown;
export type Key = keyof Merge<typeof groups> & string;

const dicts = Object.fromEntries(
  (["fr", "en", "es", "de"] as Lang[]).map((l) => [l, Object.assign({}, ...groups.map((g) => g[l]))]),
) as Record<Lang, Record<Key, string>>;

/** Langue du système si elle est prise en charge, sinon l'anglais. */
export function systemLang(): Lang {
  for (const l of navigator.languages ?? [navigator.language]) {
    const code = l.slice(0, 2).toLowerCase();
    if (code === "fr" || code === "en" || code === "es" || code === "de") return code;
  }
  return "en";
}

export const isLang = (v: string): v is Lang => v === "fr" || v === "en" || v === "es" || v === "de";

let current: Lang = systemLang();
const subs = new Set<() => void>();

export function setLang(l: Lang) {
  if (l === current) return;
  current = l;
  document.documentElement.lang = l;
  subs.forEach((f) => f());
}

export const getLang = () => current;
/** Locale `Intl` de la langue courante (dates, nombres). */
export const locale = () => INTL[current];

/**
 * Texte traduit. `{nom}` est remplacé par `vars.nom`.
 * Pluriel : si `vars.n` est défini et que la clé `<clé>_one` existe, elle est utilisée pour n = 1
 * (et n = 0 en français).
 */
export function t(key: Key, vars?: Record<string, string | number>): string {
  const d = dicts[current];
  let s: string = d[key] ?? dicts.fr[key] ?? key;
  if (vars && typeof vars.n === "number") {
    const one = vars.n === 1 || (current === "fr" && vars.n === 0);
    const k = `${key}_one` as Key;
    if (one && d[k]) s = d[k];
  }
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  return s;
}

/** Abonne le composant aux changements de langue et renvoie `t`. */
export function useT() {
  useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => current,
  );
  return t;
}
