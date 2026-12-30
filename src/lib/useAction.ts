import { useState } from "react";
import { useApp } from "../context";

/** Runs one command at a time and shows its error. */
export function useAction() {
  const { fail } = useApp();
  const [busy, setBusy] = useState(false);
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    fail(null);
    try {
      await work();
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };
  return { busy, run };
}
