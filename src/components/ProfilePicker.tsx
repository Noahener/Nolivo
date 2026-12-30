import { useApp } from "../context";
import type { ProfileList } from "../types/profile";

/** Which archive is in front. Shown only when there is more than one. */
export default function ProfilePicker({ list, onSwitch }: { list: ProfileList; onSwitch: (id: string) => void }) {
  const { t } = useApp();
  if (list.profiles.length < 2) return null;
  return (
    <label className="profile-picker">
      <span className="label">{t.profiles.switcher}</span>
      <select value={list.active} onChange={(e) => onSwitch(e.target.value)}>
        {list.profiles.map((p) => <option key={p.id} value={p.id}>{p.name || t.profiles.main}</option>)}
      </select>
    </label>
  );
}
