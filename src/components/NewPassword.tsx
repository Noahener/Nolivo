import { useApp } from "../context";
import { MIN_PASSWORD } from "../types/vault";
import PasswordField from "./PasswordField";

export interface PasswordPair {
  first: string;
  again: string;
}

export const emptyPair: PasswordPair = { first: "", again: "" };

/** An error code for the pair, or `null` when it can be used. */
export const pairProblem = ({ first, again }: PasswordPair) =>
  [...first].length < MIN_PASSWORD ? "password_too_short" : first !== again ? "password_mismatch" : null;

export default function NewPassword({ value, onChange }: { value: PasswordPair; onChange: (v: PasswordPair) => void }) {
  const { t } = useApp();
  return (
    <>
      <PasswordField label={t.security.newPassword} value={value.first} onChange={(first) => onChange({ ...value, first })} />
      <p className="meta">{t.security.passwordHelp}</p>
      <PasswordField label={t.security.repeatPassword} value={value.again} onChange={(again) => onChange({ ...value, again })} />
    </>
  );
}
