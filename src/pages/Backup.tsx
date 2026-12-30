import { Download } from "lucide-react";
import { useState } from "react";
import { createBackup } from "../api/backup";
import Button from "../components/Button";
import RestorePanel from "../components/RestorePanel";
import RestoredNotice from "../components/RestoredNotice";
import Transfer from "../components/Transfer";
import { useApp } from "../context";
import type { Created, Restored } from "../types/backup";

interface Props {
  onRestored: () => void;
  onRestoreFailed: () => void;
}

export default function Backup({ onRestored, onRestoreFailed }: Props) {
  const { t, fail } = useApp();
  const [created, setCreated] = useState<Created | null>(null);
  const [restored, setRestored] = useState<Restored | null>(null);
  const [busy, setBusy] = useState(false);

  const create = async () => {
    setBusy(true);
    setCreated(null);
    fail(null);
    try {
      setCreated(await createBackup());
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.nav.backup}</h1>
      </header>

      <section className="panel">
        <h2>{t.backup.createTitle}</h2>
        <p>{t.backup.createHelp}</p>
        <Button variant="primary" icon={Download} busy={busy} onClick={create}>
          {busy ? t.backup.working : t.backup.create}
        </Button>
        {created && (
          <div className="notice success" role="status">
            <p>{t.backup.created}<span className="path">{created.path}</span></p>
            <p className="meta">
              {t.backup.entries}: {created.info.entries} · {t.backup.trashed}: {created.info.trashed}
            </p>
          </div>
        )}
      </section>

      <section className="panel">
        <h2>{t.backup.restoreTitle}</h2>
        <p>{t.backup.restoreHelp}</p>
        <RestorePanel
          onFailed={onRestoreFailed}
          onRestored={(result) => {
            setRestored(result);
            setCreated(null);
            onRestored();
          }}
        />
        {restored && <RestoredNotice result={restored} />}
      </section>

      <Transfer />
    </div>
  );
}
