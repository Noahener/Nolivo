import {
  BookOpen, DatabaseBackup, Ellipsis, Globe, History, House, Languages, Library, Lock,
  NotebookPen, Search, Settings, Trash2, UserRound, Zap, type LucideIcon,
} from "lucide-react";
import { useState } from "react";
import { type View, useApp } from "../context";
import type { Profile } from "../types/profile";
import Button from "./Button";
import Dialog from "./Dialog";

const BAR: [View, LucideIcon][] = [
  ["home", House],
  ["journal", BookOpen],
  ["notes", NotebookPen],
  ["web", Globe],
  ["library", Library],
];
const MORE: [View, LucideIcon][] = [
  ["memory", History],
  ["explore", Search],
  ["trash", Trash2],
  ["backup", DatabaseBackup],
  ["settings", Settings],
];

interface Props {
  view: View;
  onView: (view: View) => void;
  onLanguage: () => void;
  onCapture: () => void;
  onLock?: () => void;
  profile?: Profile;
  onProfile: () => void;
}

/** The phone's navigation: the places used daily, and a sheet for the rest. */
export default function BottomNav({ view, onView, onLanguage, onCapture, onLock, profile, onProfile }: Props) {
  const { t } = useApp();
  const [more, setMore] = useState(false);
  const inMore = MORE.some(([name]) => name === view);
  const choose = (action: () => void) => () => {
    setMore(false);
    action();
  };
  const tab = (name: View, Icon: LucideIcon) => (
    <button
      key={name}
      type="button"
      className="tab"
      aria-current={view === name ? "page" : undefined}
      onClick={() => onView(name)}
    >
      <Icon aria-hidden />
      <span>{t.nav[name]}</span>
    </button>
  );
  const row = (label: string, Icon: LucideIcon, action: () => void, current = false) => (
    <li key={label}>
      <button type="button" className="sheet-row" aria-current={current ? "page" : undefined} onClick={choose(action)}>
        <Icon aria-hidden />
        <span dir="auto">{label}</span>
      </button>
    </li>
  );

  return (
    <>
      <button type="button" className="primary fab" aria-label={t.capture.open} onClick={onCapture}>
        <Zap aria-hidden />
      </button>
      <nav className="bottom-nav" aria-label="Nolivo">
        {BAR.map(([name, Icon]) => tab(name, Icon))}
        <button
          type="button"
          className="tab"
          aria-haspopup="dialog"
          aria-current={inMore ? "page" : undefined}
          onClick={() => setMore(true)}
        >
          <Ellipsis aria-hidden />
          <span>{t.nav.more}</span>
        </button>
      </nav>
      {more && (
        <Dialog role="dialog" className="sheet" labelledBy="more-title" onClose={() => setMore(false)}>
          <h2 id="more-title">{t.nav.more}</h2>
          <ul>
            {MORE.map(([name, Icon]) => row(t.nav[name], Icon, () => onView(name), view === name))}
            {profile && row(profile.name || t.profiles.main, UserRound, onProfile)}
            {onLock && row(t.security.lockNow, Lock, onLock)}
            {row(t.otherLanguage, Languages, onLanguage)}
          </ul>
          <div className="dialog-actions">
            <Button variant="quiet" onClick={() => setMore(false)}>{t.cancel}</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}
