import { KeyRound, LockOpen } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { keychainStatus, recover, unlock } from "../api/vault";
import Button from "../components/Button";
import NewPassword, { emptyPair, pairProblem } from "../components/NewPassword";
import PasswordField from "../components/PasswordField";
import SetAside from "../components/SetAside";
import { useApp } from "../context";
import { useAction } from "../lib/useAction";

export default function Unlock({ onDone }: { onDone: () => void }) {
  const { t, fail } = useApp();
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(false);
  const [keychain, setKeychain] = useState(false);
  const [forgot, setForgot] = useState(false);
  const [recovery, setRecovery] = useState("");
  const [next, setNext] = useState(emptyPair);
  const { busy, run } = useAction();

  useEffect(() => {
    void Promise.resolve(keychainStatus()).then(
      (status) => {
        setKeychain(!!status?.available);
        setRemember(!!status?.remembered);
      },
      () => {},
    );
  }, []);

  const open = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      // Asked again either way: a right password can find a damaged archive.
      await unlock(password, remember).finally(onDone);
    });
  };

  const reset = (e: FormEvent) => {
    e.preventDefault();
    const problem = pairProblem(next);
    if (problem) return fail(problem);
    void run(async () => {
      await recover(recovery, next.first).finally(onDone);
    });
  };

  return (
    <div className="page">
      <header className="page-header">
        <h1>{forgot ? t.security.recoverTitle : t.security.unlockTitle}</h1>
      </header>
      {forgot ? (
        <form className="panel form" onSubmit={reset}>
          <p>{t.security.recoverText}</p>
          <div className="field">
            <label htmlFor="recovery">{t.security.recoveryKey}</label>
            <input id="recovery" dir="ltr" autoComplete="off" spellCheck={false} autoFocus value={recovery} onChange={(e) => setRecovery(e.target.value)} />
          </div>
          <NewPassword value={next} onChange={setNext} />
          <Button type="submit" variant="primary" icon={KeyRound} busy={busy} disabled={!recovery || !next.first}>{t.security.recoverAction}</Button>
        </form>
      ) : (
        <form className="panel form" onSubmit={open}>
          <PasswordField label={t.security.password} value={password} onChange={setPassword} autoComplete="current-password" autoFocus />
          {keychain && (
            <label className="check">
              <input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} />
              {t.security.remember}
            </label>
          )}
          <Button type="submit" variant="primary" icon={LockOpen} busy={busy} disabled={!password}>
            {busy ? t.security.working : t.security.unlock}
          </Button>
        </form>
      )}
      {forgot && <SetAside onDone={onDone} />}
      <Button variant="quiet" className="accent" onClick={() => { fail(null); setForgot(!forgot); }}>
        {forgot ? t.cancel : t.security.forgot}
      </Button>
    </div>
  );
}
