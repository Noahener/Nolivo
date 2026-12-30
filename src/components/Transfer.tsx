import { FileDown, FileUp } from "lucide-react";
import { useState } from "react";
import {
  cancelImport, chooseImport, confirmImport, exportPackage, openChosenImport,
} from "../api/transfer";
import { useApp } from "../context";
import { locale } from "../i18n";
import { useAction } from "../lib/useAction";
import type { Exported, ImportChoice, ImportSummary } from "../types/transfer";
import Button from "./Button";
import Dialog from "./Dialog";
import PasswordField from "./PasswordField";

function ExportPanel() {
  const { t } = useApp();
  const [sure, setSure] = useState(false);
  const [done, setDone] = useState<Exported | null>(null);
  const { busy, run } = useAction();
  return (
    <section className="panel">
      <h2>{t.transfer.exportTitle}</h2>
      <p>{t.transfer.exportHelp}</p>
      <p className="notice warning">{t.transfer.exportWarning}</p>
      <label className="check">
        <input type="checkbox" checked={sure} onChange={(e) => setSure(e.target.checked)} />
        {t.transfer.exportSure}
      </label>
      <Button icon={FileDown} busy={busy} disabled={!sure}
        onClick={() => run(async () => { setDone(null); setDone(await exportPackage()); setSure(false); })}>
        {t.transfer.export}
      </Button>
      {done && (
        <div className="notice success" role="status">
          <p>{t.transfer.exported}<span className="path">{done.path}</span></p>
        </div>
      )}
    </section>
  );
}

function ImportPanel() {
  const { t, lang } = useApp();
  const [choice, setChoice] = useState<ImportChoice | null>(null);
  const [secret, setSecret] = useState("");
  const [copies, setCopies] = useState(false);
  const [done, setDone] = useState<ImportSummary | null>(null);
  const { busy, run } = useAction();
  const count = (n: number) => new Intl.NumberFormat(locale(lang)).format(n);

  const show = (next: ImportChoice | null) => {
    setSecret("");
    setCopies(false);
    setChoice(next);
  };
  const cancel = () => {
    show(null);
    void cancelImport();
  };
  const rows = (s: ImportSummary): [string, number][] => [
    [t.transfer.newEntries, s.new],
    [t.transfer.already, s.identical + s.duplicates],
    [t.transfer.conflicts, s.conflicts],
    [t.files.title, s.attachments],
    [t.connections, s.relations],
  ];
  const table = (s: ImportSummary) => (
    <table>
      <tbody>
        {rows(s).map(([label, n]) => (
          <tr key={label}><th scope="row">{label}</th><td>{count(n)}</td></tr>
        ))}
      </tbody>
    </table>
  );

  return (
    <section className="panel">
      <h2>{t.transfer.importTitle}</h2>
      <p>{t.transfer.importHelp}</p>
      <Button icon={FileUp} busy={busy}
        onClick={() => run(async () => { setDone(null); show(null); show(await chooseImport()); })}>
        {t.transfer.choose}
      </Button>
      {choice?.kind === "needs_password" && (
        <form className="form" onSubmit={(e) => {
          e.preventDefault();
          void run(async () => show(await openChosenImport(secret)));
        }}>
          <p>{t.security.backupPassword}</p>
          <span className="path">{choice.path}</span>
          <PasswordField label={t.security.passwordOrKey} value={secret} onChange={setSecret} autoComplete="current-password" autoFocus />
          <Button type="submit" variant="primary" busy={busy} disabled={!secret}>{t.security.openBackup}</Button>
          <Button variant="quiet" onClick={cancel}>{t.cancel}</Button>
        </form>
      )}
      {choice?.kind === "ready" && (
        <Dialog className="confirm" labelledBy="import-title" describedBy="import-text" onClose={cancel}>
          <h2 id="import-title">{t.transfer.confirmTitle}</h2>
          <span className="path">{choice.path}</span>
          {table(choice.summary)}
          <p id="import-text">{t.transfer.confirmText}</p>
          {choice.summary.conflicts > 0 && (
            <label className="check">
              <input type="checkbox" checked={copies} onChange={(e) => setCopies(e.target.checked)} />
              {t.transfer.keepBoth}
            </label>
          )}
          <div className="dialog-actions">
            <Button data-autofocus onClick={cancel}>{t.cancel}</Button>
            <Button variant="primary" onClick={() => {
              const { token } = choice;
              setChoice(null);
              void run(async () => setDone(await confirmImport(token, copies)));
            }}>{t.transfer.import}</Button>
          </div>
        </Dialog>
      )}
      {done && (
        <div className="notice success" role="status">
          <p>{t.transfer.imported}</p>
          {table(done)}
        </div>
      )}
    </section>
  );
}

export default function Transfer() {
  return (
    <>
      <ExportPanel />
      <ImportPanel />
    </>
  );
}
