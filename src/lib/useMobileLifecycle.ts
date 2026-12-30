import { useEffect } from "react";
import { savesDone } from "./draft";

interface LifecycleOptions {
  /** Whether the archive is currently open and encrypted. */
  lockable: boolean;
  /** Lock as soon as the app moves to the background. */
  lockOnBackground: boolean;
  onLock: () => void;
  /** Called before hiding/unloading so unsaved text is persisted. */
  onBackground?: () => void;
  /** Mobile hardware/gesture back button handler. Return true if handled. */
  onBack?: () => boolean;
}

/**
 * Handles smartphone lifecycle interruptions:
 * - flushes in-flight writes on backgrounding and pagehide;
 * - optionally locks an encrypted archive when backgrounded;
 * - marks `<html data-keyboard="open">` while the soft keyboard shrinks the viewport;
 * - routes Android hardware/gesture Back presses through `onBack`.
 */
export function useMobileLifecycle({
  lockable,
  lockOnBackground,
  onLock,
  onBackground,
  onBack,
}: LifecycleOptions) {
  // Background / suspension / unexpected termination protection.
  useEffect(() => {
    const flushAndMaybeLock = () => {
      onBackground?.();
      void savesDone();
      if (lockable && lockOnBackground) onLock();
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") flushAndMaybeLock();
    };
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("pagehide", flushAndMaybeLock);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("pagehide", flushAndMaybeLock);
    };
  }, [lockable, lockOnBackground, onLock, onBackground]);

  // Soft-keyboard detection so bottom navigation and FAB stay out of the way.
  useEffect(() => {
    const root = document.documentElement;
    const isEditable = (el: Element | null) =>
      el instanceof HTMLInputElement ||
      el instanceof HTMLTextAreaElement ||
      (el instanceof HTMLElement && el.isContentEditable);

    let baseline = window.visualViewport?.height ?? window.innerHeight;
    const update = () => {
      const vp = window.visualViewport;
      const height = vp?.height ?? window.innerHeight;
      if (height > baseline) baseline = height;
      const shrunk = baseline - height > 120;
      const focused = isEditable(document.activeElement);
      if (shrunk && focused) root.dataset.keyboard = "open";
      else delete root.dataset.keyboard;
    };
    const onResize = () => update();
    const onFocusChange = () => window.setTimeout(update, 50);

    window.visualViewport?.addEventListener("resize", onResize);
    window.addEventListener("resize", onResize);
    document.addEventListener("focusin", onFocusChange, true);
    document.addEventListener("focusout", onFocusChange, true);
    return () => {
      delete root.dataset.keyboard;
      window.visualViewport?.removeEventListener("resize", onResize);
      window.removeEventListener("resize", onResize);
      document.removeEventListener("focusin", onFocusChange, true);
      document.removeEventListener("focusout", onFocusChange, true);
    };
  }, []);

  // Android back-button integration via history state.
  useEffect(() => {
    if (!onBack) return;
    const onPop = () => {
      if (onBack()) {
        window.history.pushState({ nolivo: true }, "");
      }
    };
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, [onBack]);
}
