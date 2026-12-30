import { FolderOpen } from "lucide-react";
import { useState } from "react";
import { cancelRestore, chooseBackup, confirmRestore, openChosenBackup } from "../api/backup";
import { useApp } from "../context";
import { locale } from "../i18n";
import { countDrafts } from "../lib/draft";
import type { BackupInfo, Choice, Preview, Restored } from "../types/backup";
import Button from "./Button";
import Dialog from "./Dialog";
import PasswordField from "./PasswordField";

interface Props {
  onRestored: (result: Restored) => void;
  /** A failed restore can leave the archive closed; the app must look again. */
  onFailed: () => void;
}

/** Choose, review, then explicitly confirm a restore. */
export default function RestorePanel({ onRestored, onFailed }: Props) {
  const { t, lang, fail } = useApp();
  const [preview, setPreview] = useState<Preview | null>(null);
  const [understood, setUnderstood] = useState(false);
  /** The path of a backup that is waiting for its password. */
  const [locked, setLocked] = useState<string | null>(null);
  const [secret, setSecret] = useState("");
  const [busy, setBusy] = useState(false);

  const run = async (work: () => Promise<void>) => {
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

  const show = (choice: Choice | null) => {
    setSecret("");
    setLocked(choice?.kind === "needs_password" ? choice.path : null);
    setPreview(choice?.kind === "ready" ? choice : null);
  };

  const choose = () =>
    run(async () => {
      show(null);
      setUnderstood(false);
      show(await chooseBackup());
    });

  const cancel = () => {
    show(null);
    cancelRestore().catch(fail);
  };

  const replace = (token: string) =>
    run(async () => {
      // The check is used up either way: after a failure, choose again.
      setPreview(null);
      onRestored(
        await confirmRestore(token).catch((error: unknown) => {
          onFailed();
          throw error;
        }),
      );
    });

  const when = (ms: number | null) =>
    ms === null
      ? "—"
      : new Intl.DateTimeFormat(locale(lang), { dateStyle: "medium", timeStyle: "short" }).format(ms);
  const count = (n: number) => new Intl.NumberFormat(locale(lang)).format(n);
  const cell = (info: BackupInfo | null, show: (i: BackupInfo) => string) =>
    info ? show(info) : t.backup.unreadable;
  const drafts = preview ? countDrafts() : 0;

  return (
    <>
      <Button icon={FolderOpen} busy={busy} onClick={choose}>{busy ? t.backup.working : t.backup.choose}</Button>
      {locked && (
        <form
          className="form"
          onSubmit={(e) => {
            e.preventDefault();
            void run(async () => show(await openChosenBackup(secret)));
          }}
        >
          <p>{t.security.backupPassword}</p>
          <span className="path">{locked}</span>
          <PasswordField label={t.security.passwordOrKey} value={secret} onChange={setSecret} autoComplete="current-password" autoFocus />
          <Button type="submit" variant="primary" busy={busy} disabled={!secret}>{t.security.openBackup}</Button>
          <Button variant="quiet" onClick={cancel}>{t.cancel}</Button>
        </form>
      )}
      {preview && (
        <Dialog className="confirm" labelledBy="confirm-title" describedBy="confirm-text" onClose={cancel}>
          <h2 id="confirm-title">{t.backup.confirmTitle}</h2>
          <span className="path">{preview.path}</span>
          <span className="meta">{t.backup.fileDate}: {when(preview.file_modified)}</span>
          <table>
            <thead>
              <tr><th /><th>{t.backup.inBackup}</th><th>{t.backup.inArchive}</th></tr>
            </thead>
            <tbody>
              {[
                [t.backup.entries, (i: BackupInfo) => count(i.entries)] as const,
                [t.backup.trashed, (i: BackupInfo) => count(i.trashed)] as const,
                [t.files.title, (i: BackupInfo) => count(i.attachments)] as const,
                [t.backup.lastChange, (i: BackupInfo) => when(i.latest_change)] as const,
              ].map(([label, show]) => (
                <tr key={label}>
                  <th scope="row">{label}</th>
                  <td>{cell(preview.backup, show)}</td>
                  <td>{cell(preview.current, show)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p id="confirm-text">{t.backup.confirmText}</p>
          {drafts > 0 && (
            <p className="notice warning">{t.backup.drafts} {count(drafts)}. {t.backup.draftsHelp}</p>
          )}
          <label>
            <input type="checkbox" checked={understood} onChange={(e) => setUnderstood(e.target.checked)} />
            {t.backup.understand}
          </label>
          <div className="dialog-actions">
            <Button data-autofocus onClick={cancel}>{t.backup.cancel}</Button>
            <Button variant="destructive" disabled={!understood} onClick={() => replace(preview.token)}>
              {t.backup.replace}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}
