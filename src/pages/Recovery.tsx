import { useState } from "react";
import Button from "../components/Button";
import RestorePanel from "../components/RestorePanel";
import RestoredNotice from "../components/RestoredNotice";
import SetAside from "../components/SetAside";
import { useApp } from "../context";
import type { Problem } from "../lib/useArchiveStatus";
import type { Restored } from "../types/backup";

/** Shown instead of the app when the archive cannot be opened. */
export default function Recovery({
  problem,
  onOpen,
  onRestoreFailed,
}: {
  problem: Problem;
  onOpen: () => void;
  onRestoreFailed: () => void;
}) {
  const { t } = useApp();
  const [restored, setRestored] = useState<Restored | null>(null);
  // Restoring would be wrong for a newer or a busy archive, and a pending
  // restore only needs a restart.
  const messages: Record<Problem, { text: string; canRestore: boolean; canSetAside?: boolean }> = {
    newer_schema: { text: t.backup.brokenNewer, canRestore: false },
    archive_busy: { text: t.backup.brokenBusy, canRestore: false },
    archive_damaged: { text: t.backup.brokenDamaged, canRestore: true, canSetAside: true },
    archive_unopened: { text: t.backup.brokenOther, canRestore: true },
    restore_pending: { text: t.errors.restore_pending, canRestore: false },
    keys_missing: { text: t.security.keysMissing, canRestore: true, canSetAside: true },
    keys_damaged: { text: t.security.keysDamaged, canRestore: true, canSetAside: true },
    archive_missing: { text: t.security.archiveMissing, canRestore: true, canSetAside: true },
  };
  const { text, canRestore, canSetAside } = messages[problem];

  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.backup.brokenTitle}</h1>
      </header>
      {restored ? (
        <>
          <RestoredNotice result={restored} />
          <Button variant="primary" onClick={onOpen}>{t.backup.continue}</Button>
        </>
      ) : (
        <>
          <p className="notice warning">{text}</p>
          {canRestore && <RestorePanel onRestored={setRestored} onFailed={onRestoreFailed} />}
          {canSetAside && <SetAside onDone={onOpen} />}
        </>
      )}
    </div>
  );
}
