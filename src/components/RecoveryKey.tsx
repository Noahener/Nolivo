import { useId } from "react";
import { useApp } from "../context";

export interface Saved {
  lastGroup: string;
  checked: boolean;
}

export const notSaved: Saved = { lastGroup: "", checked: false };

export const isSaved = (s: Saved) => s.checked && s.lastGroup.trim().length >= 4;

/** Shows a new recovery key once and asks for proof that it was kept. */
export default function RecoveryKey({ text, value, onChange }: {
  text: string;
  value: Saved;
  onChange: (v: Saved) => void;
}) {
  const { t } = useApp();
  const id = useId();
  return (
    <>
      <p>{t.security.recoveryHelp}</p>
      <output className="recovery-key" dir="ltr" aria-label={t.security.recoveryKey}>{text}</output>
      <p className="notice warning">{t.security.lossWarning}</p>
      <div className="field">
        <label htmlFor={id}>{t.security.typeLastGroup}</label>
        <input
          id={id}
          dir="ltr"
          autoComplete="off"
          spellCheck={false}
          maxLength={8}
          value={value.lastGroup}
          onChange={(e) => onChange({ ...value, lastGroup: e.target.value })}
        />
      </div>
      <label className="check">
        <input type="checkbox" checked={value.checked} onChange={(e) => onChange({ ...value, checked: e.target.checked })} />
        {t.security.iSaved}
      </label>
    </>
  );
}
