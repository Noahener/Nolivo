import { type ReactNode, useEffect, useRef } from "react";

interface Props {
  labelledBy: string;
  describedBy?: string;
  /** "alertdialog" for confirmations, "dialog" for a small form. */
  role?: "alertdialog" | "dialog";
  className?: string;
  /** Escape, or anything else that dismisses without acting. */
  onClose: () => void;
  children: ReactNode;
}

/** A modal confirmation. Put `data-autofocus` on the safe choice. */
export default function Dialog({ labelledBy, describedBy, className, role = "alertdialog", onClose, children }: Props) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    const before = document.activeElement as HTMLElement | null;
    // The native modal keeps focus inside; test DOMs do not implement it.
    if (dialog.showModal) dialog.showModal();
    else dialog.setAttribute("open", "");
    dialog.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    return () => {
      dialog.close?.();
      if (before?.isConnected) before.focus();
    };
  }, []);

  return (
    <dialog
      ref={ref}
      role={role}
      className={className}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      // Some engines close on a second Escape without a cancel event.
      onClose={() => !ref.current?.open && onClose()}
    >
      {children}
    </dialog>
  );
}
