import { useSyncExternalStore } from "react";

/**
 * A touch screen that is not wide: a phone, or a small tablet. A narrow desktop
 * window keeps the sidebar, because its pointer is a mouse.
 */
export const PHONE_QUERY = "(pointer: coarse) and (max-width: 60rem)";

const media = () => window.matchMedia?.(PHONE_QUERY);
const subscribe = (change: () => void) => {
  const query = media();
  query?.addEventListener("change", change);
  return () => query?.removeEventListener("change", change);
};

export function usePhone() {
  return useSyncExternalStore(subscribe, () => media()?.matches ?? false);
}

export function isCoarsePointer(): boolean {
  return Boolean(window.matchMedia?.("(pointer: coarse)")?.matches);
}
