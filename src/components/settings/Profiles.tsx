import { type FormEvent, useState } from "react";
import { createProfile, deleteProfile, renameProfile } from "../../api/profiles";
import { useApp } from "../../context";
import { useAction } from "../../lib/useAction";
import { DEFAULT_PROFILE, type Profile, type ProfileList } from "../../types/profile";
import Button from "../Button";
import Dialog from "../Dialog";

interface Props {
  list: ProfileList;
  onChanged: () => void;
  onSwitch: (id: string) => void;
}

export default function Profiles({ list, onChanged, onSwitch }: Props) {
  const { t } = useApp();
  const { busy, run } = useAction();
  const [name, setName] = useState("");
  const [renaming, setRenaming] = useState<Profile | null>(null);
  const [deleting, setDeleting] = useState<Profile | null>(null);
  const [typed, setTyped] = useState("");
  const shown = (p: Profile) => p.name || t.profiles.main;

  const create = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await createProfile(name);
      setName("");
      onChanged();
    });
  };

  const rename = (e: FormEvent) => {
    e.preventDefault();
    if (!renaming) return;
    void run(async () => {
      await renameProfile(renaming.id, renaming.name);
      setRenaming(null);
      onChanged();
    });
  };

  return (
    <>
      <p>{t.profiles.help}</p>
      <ul className="profile-list">
        {list.profiles.map((p) => (
          <li key={p.id}>
            {renaming?.id === p.id ? (
              <form className="profile-rename" onSubmit={rename}>
                <input
                  aria-label={t.profiles.name}
                  dir="auto"
                  value={renaming.name}
                  onChange={(e) => setRenaming({ ...p, name: e.target.value })}
                />
                <Button type="submit" compact busy={busy} disabled={!renaming.name.trim()}>{t.profiles.save}</Button>
                <Button compact variant="quiet" onClick={() => setRenaming(null)}>{t.cancel}</Button>
              </form>
            ) : (
              <>
                <span className="profile-name" dir="auto">{shown(p)}</span>
                {p.id === list.active && <span className="tag">{t.profiles.current}</span>}
                <span className="profile-actions">
                  {p.id !== list.active && <Button compact onClick={() => onSwitch(p.id)}>{t.profiles.switch}</Button>}
                  <Button compact variant="quiet" onClick={() => setRenaming({ id: p.id, name: shown(p) })}>{t.profiles.rename}</Button>
                  {p.id !== DEFAULT_PROFILE && p.id !== list.active && (
                    <Button compact variant="quiet" onClick={() => { setTyped(""); setDeleting(p); }}>{t.profiles.delete}</Button>
                  )}
                </span>
              </>
            )}
          </li>
        ))}
      </ul>
      <p className="meta">{t.profiles.mainKept}</p>
      <form className="form panel" onSubmit={create}>
        <div className="field">
          <label htmlFor="new-profile">{t.profiles.name}</label>
          <input id="new-profile" dir="auto" maxLength={60} value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <Button type="submit" busy={busy} disabled={!name.trim()}>{t.profiles.create}</Button>
      </form>
      {deleting && (
        <Dialog labelledBy="delete-profile" describedBy="delete-profile-help" className="confirm" onClose={() => setDeleting(null)}>
          <h2 id="delete-profile">{t.profiles.deleteTitle} <bdi>{deleting.name}</bdi></h2>
          <p id="delete-profile-help">{t.profiles.deleteHelp}</p>
          <div className="field">
            <label htmlFor="delete-name">{t.profiles.typeName}</label>
            <input id="delete-name" dir="auto" value={typed} onChange={(e) => setTyped(e.target.value)} />
          </div>
          <div className="confirm-actions">
            <Button data-autofocus onClick={() => setDeleting(null)}>{t.cancel}</Button>
            <Button
              variant="destructive"
              busy={busy}
              disabled={typed !== deleting.name}
              onClick={() => run(async () => {
                await deleteProfile(deleting.id, typed);
                try {
                  localStorage.removeItem(`nolivo.autolock.${deleting.id}`);
                } catch {
                  // Nothing to remove.
                }
                setDeleting(null);
                onChanged();
              })}
            >
              {t.profiles.deleteForever}
            </Button>
          </div>
        </Dialog>
      )}
    </>
  );
}
