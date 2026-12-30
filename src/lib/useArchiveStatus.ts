import { useCallback, useEffect, useState } from "react";
import { archiveStatus } from "../api/backup";
import { GATES, type Gate, PROBLEMS, type Problem } from "../types/vault";
import { forgetDrafts, initDrafts } from "./draft";

export type { Problem };

export type ArchiveState =
  | { kind: "checking" }
  | { kind: "ready" }
  /** A normal step before the archive is open: first run, upgrade, unlock. */
  | { kind: "gate"; gate: Gate }
  | { kind: "broken"; problem: Problem }
  /** The check itself failed, so nothing is known about the archive. */
  | { kind: "unknown" };

/** Only an explicit `ready` from the core means the archive is open. */
function toState(answer: unknown): ArchiveState {
  if (answer === "ready") return { kind: "ready" };
  const gate = GATES.find((g) => g === answer);
  if (gate) return { kind: "gate", gate };
  const problem = PROBLEMS.find((p) => p === answer);
  return problem ? { kind: "broken", problem } : { kind: "unknown" };
}

export function useArchiveStatus(onDraftsUnavailable: () => void) {
  const [state, setState] = useState<ArchiveState>({ kind: "checking" });

  /** Asks again, keeping the current screen until there is an answer. */
  const check = useCallback(() => {
    void archiveStatus().then(
      async (answer) => {
        const next = toState(answer);
        // Pages read drafts as soon as they are shown.
        if (next.kind === "ready") await initDrafts().catch(onDraftsUnavailable);
        else forgetDrafts();
        setState(next);
      },
      () => setState({ kind: "unknown" }),
    );
  }, [onDraftsUnavailable]);
  useEffect(check, [check]);

  return { state, check };
}
