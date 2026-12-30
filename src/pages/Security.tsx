import { Lock, ShieldCheck } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { disableEncryption } from "../api/profiles";
import {
  changePassword, deletePlaintextFiles, keychainStatus, plaintextFiles,
  recoveryBegin, recoveryConfirm, setRemember,
} from "../api/vault";
import Button from "../components/Button";
import NewPassword, { emptyPair, pairProblem } from "../components/NewPassword";
import PasswordField from "../components/PasswordField";
import RecoveryKey, { isSaved, notSaved } from "../components/RecoveryKey";
import { useApp } from "../context";
import { useAction } from "../lib/useAction";
import Setup from "./Setup";
import { AUTO_LOCK_MINUTES, type AutoLock } from "../lib/useAutoLock";
import type { Keychain } from "../types/vault";

interface Props {
  autoLock: AutoLock;
  onAutoLock: (value: AutoLock) => void;
  lockOnBackground: boolean;
  onLockOnBackground: (value: boolean) => void;
  onLock: () => void;
  encrypted: boolean;
  /** The archive changed between encrypted and not. */
  onEncryption: () => void;
}

export default function Security({
  autoLock, onAutoLock, lockOnBackground, onLockOnBackground, onLock, encrypted, onEncryption,
}: Props) {
  const { t, fail } = useApp();
  const [keychain, setKeychain] = useState<Keychain | null>(null);
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState(emptyPair);
  const [changed, setChanged] = useState(false);
  const [password, setPassword] = useState("");
  const [recovery, setRecovery] = useState<string | null>(null);
  const [saved, setSaved] = useState(notSaved);
  const [replaced, setReplaced] = useState(false);
  const [files, setFiles] = useState<string[]>([]);
  const [sure, setSure] = useState(false);
  const { busy, run } = useAction();
  const [turningOn, setTurningOn] = useState(false);
  const [offPassword, setOffPassword] = useState("");
  const [offSure, setOffSure] = useState(false);

  const turnOff = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await disableEncryption(offPassword);
      setOffPassword("");
      setOffSure(false);
      onEncryption();
    });
  };

  const loadKeychain = () => Promise.resolve(keychainStatus()).then((s) => setKeychain(s ?? null));
  const loadFiles = () => Promise.resolve(plaintextFiles()).then((f) => setFiles(f ?? []));
  useEffect(() => {
    void loadKeychain().catch(fail);
    void loadFiles().catch(fail);
  }, [fail]);

  const change = (e: FormEvent) => {
    e.preventDefault();
    setChanged(false);
    const problem = pairProblem(next);
    if (problem) return fail(problem);
    void run(async () => {
      await changePassword(current, next.first);
      setCurrent("");
      setNext(emptyPair);
      setChanged(true);
    });
  };

  const newKey = (e: FormEvent) => {
    e.preventDefault();
    setReplaced(false);
    void run(async () => {
      setRecovery(await recoveryBegin(password));
      setPassword("");
      setSaved(notSaved);
    });
  };

  const confirmKey = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await recoveryConfirm(saved.lastGroup);
      setRecovery(null);
      setReplaced(true);
    });
  };

  if (!encrypted) {
    return (
      <>
        <p className="notice" role="note">{t.encryption.off}</p>
        <p>{t.encryption.lockOff}</p>
        {turningOn ? (
          <Setup upgrade onDone={() => { setTurningOn(false); onEncryption(); }} enable />
        ) : (
          <Button variant="primary" icon={ShieldCheck} onClick={() => setTurningOn(true)}>{t.encryption.turnOn}</Button>
        )}
      </>
    );
  }

  return (
    <>
      <p className="meta">{t.encryption.lockExplain}</p>
      <section className="panel">
        <h2>{t.security.lockTitle}</h2>
        <p>{t.security.lockHelp}</p>
        <Button variant="primary" icon={Lock} onClick={onLock}>{t.security.lockNow}</Button>
        <div className="field">
          <label htmlFor="auto-lock">{t.security.autoLock}</label>
          <select id="auto-lock" value={autoLock} onChange={(e) => onAutoLock(e.target.value as AutoLock)}>
            {AUTO_LOCK_MINUTES.map((m) => (
              <option key={m} value={m}>{m === "0" ? t.security.never : t.security.minutes[m]}</option>
            ))}
          </select>
        </div>
        <label className="check">
          <input
            type="checkbox"
            checked={lockOnBackground}
            onChange={(e) => onLockOnBackground(e.target.checked)}
          />
          {t.security.lockOnBackground}
        </label>
        <p className="meta">{t.security.lockOnBackgroundHelp}</p>
        {keychain && (keychain.available ? (
          <>
            <label className="check">
              <input
                type="checkbox"
                checked={keychain.remembered}
                disabled={busy}
                onChange={(e) => {
                  const enabled = e.target.checked;
                  void run(async () => { await setRemember(enabled); await loadKeychain(); });
                }}
              />
              {t.security.remember}
            </label>
            <p className="meta">{t.security.rememberHelp}</p>
          </>
        ) : (
          <p className="meta">{t.security.noKeychain}</p>
        ))}
      </section>

      <form className="panel form" onSubmit={change}>
        <h2>{t.security.changeTitle}</h2>
        <p>{t.security.changeHelp}</p>
        <PasswordField label={t.security.currentPassword} value={current} onChange={setCurrent} autoComplete="current-password" />
        <NewPassword value={next} onChange={setNext} />
        <Button type="submit" busy={busy} disabled={!current || !next.first}>{t.security.changeTitle}</Button>
        {changed && <p className="notice success" role="status">{t.security.changed}</p>}
      </form>

      <section className="panel">
        <h2>{t.security.newKeyTitle}</h2>
        <p>{t.security.newKeyHelp}</p>
        {recovery === null ? (
          <form className="form" onSubmit={newKey}>
            <PasswordField label={t.security.password} value={password} onChange={setPassword} autoComplete="current-password" />
            <Button type="submit" busy={busy} disabled={!password}>{t.security.newKeyTitle}</Button>
          </form>
        ) : (
          <form className="form" onSubmit={confirmKey}>
            <RecoveryKey text={recovery} value={saved} onChange={setSaved} />
            <Button type="submit" variant="primary" busy={busy} disabled={!isSaved(saved)}>{t.security.useNewKey}</Button>
            <Button variant="quiet" onClick={() => setRecovery(null)}>{t.cancel}</Button>
          </form>
        )}
        {replaced && <p className="notice success" role="status">{t.security.newKeyDone}</p>}
      </section>

      <form className="panel form" onSubmit={turnOff}>
        <h2>{t.encryption.offTitle}</h2>
        <p>{t.encryption.offHelp}</p>
        <PasswordField label={t.security.password} value={offPassword} onChange={setOffPassword} autoComplete="current-password" />
        <label className="check">
          <input type="checkbox" checked={offSure} onChange={(e) => setOffSure(e.target.checked)} />
          {t.encryption.offSure}
        </label>
        <Button type="submit" variant="destructive" busy={busy} disabled={!offSure || !offPassword}>{t.encryption.offTitle}</Button>
      </form>

      {files.length > 0 && (
        <section className="panel">
          <h2>{t.security.plainTitle}</h2>
          <p>{t.security.plainHelp}</p>
          {files.map((f) => <span className="path" key={f}>{f}</span>)}
          <label className="check">
            <input type="checkbox" checked={sure} onChange={(e) => setSure(e.target.checked)} />
            {t.security.plainSure}
          </label>
          <Button
            variant="destructive"
            busy={busy}
            disabled={!sure}
            onClick={() => run(async () => {
              const failed = await deletePlaintextFiles();
              setSure(false);
              await loadFiles();
              if (failed) throw "file_error";
            })}
          >
            {t.security.plainDelete}
          </Button>
        </section>
      )}
    </>
  );
}
