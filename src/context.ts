import { createContext, useContext } from "react";
import type { Lang, Strings } from "./i18n";
import type { ItemKind } from "./types/item";

export type View = "home" | "journal" | "notes" | "web" | "library" | "memory" | "explore" | "backup" | "settings" | "trash";

export interface AppContextValue {
  lang: Lang;
  t: Strings;
  /** Opens an entry where its kind lives; "new" starts an empty one. */
  open: (id: string | null, kind?: ItemKind) => void;
  /** Changes when something was saved from outside the page on screen. */
  stamp: number;
  /** An entry was taken out of the suggestions; offers to take that back. */
  hid: (id: string) => void;
  /** Shows an error from a failed command. */
  fail: (code: unknown) => void;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const value = useContext(AppContext);
  if (!value) throw new Error("AppContext is missing");
  return value;
}
