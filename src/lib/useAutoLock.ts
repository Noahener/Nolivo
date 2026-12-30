import { useEffect } from "react";

export const AUTO_LOCK_MINUTES = ["0", "5", "15", "60"] as const;
export type AutoLock = (typeof AUTO_LOCK_MINUTES)[number];

const ACTIVITY = ["keydown", "pointerdown", "pointermove", "wheel", "input"] as const;

/**
 * Locks after a time without input. Wall-clock time is compared, so waking from
 * sleep locks at once instead of starting the wait again.
 */
export function useAutoLock(minutes: AutoLock, active: boolean, lock: () => void) {
  useEffect(() => {
    const limit = Number(minutes) * 60_000;
    if (!active || limit === 0) return;
    let last = Date.now();
    const check = () => {
      if (Date.now() - last >= limit) lock();
    };
    const seen = () => {
      check();
      last = Date.now();
    };
    for (const name of ACTIVITY) window.addEventListener(name, seen, true);
    document.addEventListener("visibilitychange", check);
    const timer = window.setInterval(check, 5_000);
    return () => {
      for (const name of ACTIVITY) window.removeEventListener(name, seen, true);
      document.removeEventListener("visibilitychange", check);
      window.clearInterval(timer);
    };
  }, [minutes, active, lock]);
}
