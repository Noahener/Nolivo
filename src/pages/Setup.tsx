import { ShieldCheck } from "lucide-react";
import { type FormEvent, useState } from "react";
import { setupPlain } from "../api/profiles";
import { setupBegin, setupConfirm } from "../api/vault";
import Button from "../components/Button";
import NewPassword, { emptyPair, pairProblem } from "../components/NewPassword";
import RecoveryKey, { isSaved, notSaved } from "../components/RecoveryKey";
import RestorePanel from "../components/RestorePanel";
import SetAside from "../components/SetAside";
import { useApp } from "../context";
import { useAction } from "../lib/useAction";

/** First run, or the first run of an encrypting version over an older archive. */
interface Props {
  upgrade: boolean;
  onDone: () => void;
  /** Turning encryption on for an open archive: no way to decline again. */
  enable?: boolean;
}

export default function Setup({ upgrade, onDone, enable }: Props) {
  const { t, fail } = useApp();
  const [recovery, setRecovery] = useState<string | null>(null);
  const [password, setPassword] = useState(emptyPair);
  const [saved, setSaved] = useState(notSaved);
  const [damaged, setDamaged] = useState(false);
  const { busy, run } = useAction();

  const [declining, setDeclining] = useState(false);
  const [sure, setSure] = useState(false);
  const decline = () => run(async () => { await setupPlain().finally(onDone); });

  const begin = () => run(async () => setRecovery(await setupBegin()));

  const create = (e: FormEvent) => {
    e.preventDefault();
    const problem = pairProblem(password);
    if (problem) return fail(problem);
    void run(async () => {
      await setupConfirm(password.first, saved.lastGroup)
        .catch((error: unknown) => {
          setDamaged(error === "archive_damaged");
          throw error;
        })
        // Asked again either way: a failure can still have changed the state.
        .finally(onDone);
    });
  };

  return (
    <div className={enable ? undefined : "page"}>
      {!enable && (
        <header className="page-header">
          <h1>{upgrade ? t.security.upgradeTitle : t.security.setupTitle}</h1>
        </header>
      )}
      <p>{enable ? t.encryption.onText : upgrade ? t.security.upgradeText : t.security.setupText}</p>
      {recovery === null ? (
        <>
          <Button variant="primary" icon={ShieldCheck} busy={busy} onClick={begin}>{t.security.start}</Button>
          {!enable && (
            <section className="panel">
              {declining ? (
                <>
                  <p>{t.encryption.skipHelp}</p>
                  <label className="check">
                    <input type="checkbox" checked={sure} onChange={(e) => setSure(e.target.checked)} />
                    {t.encryption.offSure}
                  </label>
                  <Button variant="destructive" busy={busy} disabled={!sure} onClick={decline}>{t.encryption.skip}</Button>
                </>
              ) : (
                <Button variant="quiet" onClick={() => setDeclining(true)}>{t.encryption.skip}</Button>
              )}
            </section>
          )}
          {!upgrade && (
            <section className="panel">
              <h2>{t.security.haveBackup}</h2>
              <p>{t.security.haveBackupHelp}</p>
              <RestorePanel onRestored={onDone} onFailed={onDone} />
            </section>
          )}
        </>
      ) : (
        <form className="panel form" onSubmit={create}>
          <NewPassword value={password} onChange={setPassword} />
          <RecoveryKey text={recovery} value={saved} onChange={setSaved} />
          <Button type="submit" variant="primary" busy={busy} disabled={!isSaved(saved) || !password.first}>
            {busy ? t.security.working : upgrade ? t.security.encrypt : t.security.create}
          </Button>
        </form>
      )}
      {damaged && <SetAside onDone={onDone} />}
    </div>
  );
}
