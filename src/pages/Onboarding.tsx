import { useEffect, useState } from "react";
import { archiveStatus } from "../api/backup";
import { archiveInfo, createProfile, renameProfile, switchProfile } from "../api/profiles";
import { keychainStatus, setRemember } from "../api/vault";
import Button from "../components/Button";
import Appearance, { type AppearanceProps } from "../components/settings/Appearance";
import { useApp } from "../context";
import { useAction } from "../lib/useAction";
import { AUTO_LOCK_MINUTES, type AutoLock } from "../lib/useAutoLock";
import type { Keychain } from "../types/vault";
import { DEFAULT_PROFILE, type ProfileList } from "../types/profile";
import Setup from "./Setup";

const STEPS = ["welcome", "profile", "security", "lock", "appearance", "done"] as const;
type Step = (typeof STEPS)[number];

interface Props extends AppearanceProps {
  profiles: ProfileList;
  autoLock: AutoLock;
  onAutoLock: (value: AutoLock) => void;
  onDone: () => void;
}

/**
 * The first run. Only the security choice cannot be skipped, because the
 * archive has to be created one way or the other.
 */
export default function Onboarding(props: Props) {
  const { t, fail } = useApp();
  // A switch to a new profile reloads the app; it comes back to the next step.
  const [step, setStep] = useState<Step>(() => (props.profiles.active === DEFAULT_PROFILE ? "welcome" : "security"));
  const [name, setName] = useState("");
  const [separate, setSeparate] = useState(false);
  const [encrypted, setEncrypted] = useState(true);
  const [keychain, setKeychain] = useState<Keychain | null>(null);
  const { busy, run } = useAction();

  useEffect(() => {
    if (step === "lock") void Promise.resolve(keychainStatus()).then((k) => setKeychain(k ?? null), fail);
  }, [step, fail]);

  const saveProfile = () => run(async () => {
    const wanted = name.trim();
    if (wanted && separate) {
      const profile = await createProfile(wanted);
      await switchProfile(profile.id);
      window.location.reload();
      return;
    }
    if (wanted) await renameProfile(DEFAULT_PROFILE, wanted);
    setStep("security");
  });

  // Setup reports success and failure alike; ask what is true now.
  const secured = () => {
    void archiveStatus().then(async (status) => {
      if (status === "new") return;
      // A restored backup arrives locked: the unlock screen takes it from here.
      if (status !== "ready") return props.onDone();
      const info = await Promise.resolve(archiveInfo()).catch(() => null);
      const isEncrypted = info?.encrypted !== false;
      setEncrypted(isEncrypted);
      setStep(isEncrypted ? "lock" : "appearance");
    }, fail);
  };

  if (step === "security") return <Setup upgrade={false} onDone={secured} />;

  return (
    <div className="page onboarding">
      <p className="meta">{t.onboarding.step} {STEPS.indexOf(step) + 1} / {STEPS.length}</p>
      {step === "welcome" && (
        <>
          <img src="/nolivo.svg" alt="" width={56} height={56} />
          <h1>{t.onboarding.welcome}</h1>
          <p className="tagline">{t.onboarding.tagline}</p>
          <ul>{t.onboarding.points.map((point) => <li key={point}>{point}</li>)}</ul>
          <Button variant="primary" onClick={() => setStep("profile")}>{t.onboarding.start}</Button>
          <Button variant="quiet" onClick={() => setStep("security")}>{t.onboarding.skip}</Button>
        </>
      )}
      {step === "profile" && (
        <>
          <h1>{t.onboarding.profileTitle}</h1>
          <p>{t.onboarding.profileHelp}</p>
          <div className="field">
            <label htmlFor="profile-name">{t.profiles.name}</label>
            <input id="profile-name" dir="auto" maxLength={60} placeholder={t.profiles.main} value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <label className="check">
            <input type="checkbox" checked={separate} onChange={(e) => setSeparate(e.target.checked)} />
            {t.onboarding.newInstead}
          </label>
          <Button variant="primary" busy={busy} disabled={separate && !name.trim()} onClick={saveProfile}>{t.onboarding.next}</Button>
          <Button variant="quiet" onClick={() => setStep("security")}>{t.onboarding.skip}</Button>
        </>
      )}
      {step === "lock" && encrypted && (
        <>
          <h1>{t.onboarding.lockTitle}</h1>
          <p>{t.encryption.lockExplain}</p>
          <div className="field">
            <label htmlFor="first-auto-lock">{t.security.autoLock}</label>
            <select id="first-auto-lock" value={props.autoLock} onChange={(e) => props.onAutoLock(e.target.value as AutoLock)}>
              {AUTO_LOCK_MINUTES.map((m) => (
                <option key={m} value={m}>{m === "0" ? t.security.never : t.security.minutes[m]}</option>
              ))}
            </select>
          </div>
          {keychain?.available && (
            <>
              <label className="check">
                <input
                  type="checkbox"
                  checked={keychain.remembered}
                  disabled={busy}
                  onChange={(e) => {
                    const enabled = e.target.checked;
                    void run(async () => { await setRemember(enabled); setKeychain({ ...keychain, remembered: enabled }); });
                  }}
                />
                {t.security.remember}
              </label>
              <p className="meta">{t.security.rememberHelp}</p>
            </>
          )}
          <Button variant="primary" onClick={() => setStep("appearance")}>{t.onboarding.next}</Button>
        </>
      )}
      {step === "appearance" && (
        <>
          <h1>{t.onboarding.appearanceTitle}</h1>
          <Appearance {...props} />
          <Button variant="primary" onClick={() => setStep("done")}>{t.onboarding.next}</Button>
        </>
      )}
      {step === "done" && (
        <>
          <h1>{t.onboarding.doneTitle}</h1>
          <p>{t.onboarding.doneHelp}</p>
          <Button variant="primary" onClick={props.onDone}>{t.onboarding.open}</Button>
        </>
      )}
    </div>
  );
}
