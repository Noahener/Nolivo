import {
  BookOpen, DatabaseBackup, History, House, Languages, Lock, Settings as SettingsIcon, type LucideIcon, UserRound, Monitor, Moon,
  Globe, Library, NotebookPen, PanelLeftClose, PanelLeftOpen, Search, Zap, Sun, Trash2,
} from "lucide-react";
import { type View, useApp } from "../context";
import type { Theme } from "../lib/preferences";
import type { Profile } from "../types/profile";

const PRIMARY: [View, LucideIcon][] = [
  ["home", House],
  ["journal", BookOpen],
  ["notes", NotebookPen],
  ["web", Globe],
  ["library", Library],
  ["memory", History],
  ["explore", Search],
  ["trash", Trash2],
];
const THEMES: [Theme, LucideIcon][] = [
  ["system", Monitor],
  ["light", Sun],
  ["dark", Moon],
];

interface Props {
  view: View;
  onView: (view: View) => void;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  onLanguage: () => void;
  collapsed: boolean;
  onCollapse: () => void;
  /** Absent when the archive is not encrypted: there is nothing to lock. */
  onLock?: () => void;
  /** Shown once there is more than one profile. */
  profile?: Profile;
  onProfile: () => void;
  onCapture: () => void;
}

export default function Sidebar({ view, onView, theme, onTheme, onLanguage, collapsed, onCollapse, onLock, profile, onProfile, onCapture }: Props) {
  const { t } = useApp();
  const themeIndex = THEMES.findIndex(([name]) => name === theme);
  const [nextTheme] = THEMES[(themeIndex + 1) % THEMES.length];
  const ThemeIcon = THEMES[themeIndex][1];
  const collapseLabel = collapsed ? t.expandSidebar : t.collapseSidebar;
  const CollapseIcon = collapsed ? PanelLeftOpen : PanelLeftClose;

  const item = (name: View, Icon: LucideIcon) => (
    <button
      key={name}
      type="button"
      className="nav-item"
      aria-current={view === name ? "page" : undefined}
      title={t.nav[name]}
      onClick={() => onView(name)}
    >
      <Icon size={16} aria-hidden />
      <span className="label">{t.nav[name]}</span>
    </button>
  );

  return (
    <nav className="sidebar" aria-label="Nolivo">
      <div className="brand">
        <img src="/nolivo.svg" alt="" width={28} height={28} />
        <span className="label">Nolivo</span>
      </div>
      {profile && (
        <button type="button" className="nav-item" title={t.profiles.switcher} onClick={onProfile}>
          <UserRound size={16} aria-hidden />
          <span className="label" dir="auto">{profile.name || t.profiles.main}</span>
        </button>
      )}
      <button type="button" className="nav-item capture" title={`${t.capture.open} (Ctrl/⌘ + Shift + N)`} onClick={onCapture}>
        <Zap size={16} aria-hidden />
        <span className="label">{t.capture.open}</span>
      </button>
      <ul>
        {PRIMARY.map(([name, Icon]) => <li key={name}>{item(name, Icon)}</li>)}
      </ul>
      <div className="spacer" />
      <div className="sidebar-foot">
        {item("backup", DatabaseBackup)}
        {item("settings", SettingsIcon)}
        {onLock && (
          <button type="button" className="nav-item" title={t.security.lockNow} onClick={onLock}>
            <Lock size={16} aria-hidden />
            <span className="label">{t.security.lockNow}</span>
          </button>
        )}
        <button type="button" className="nav-item" title={t.otherLanguage} onClick={onLanguage}>
          <Languages size={16} aria-hidden />
          <span className="label">{t.otherLanguage}</span>
        </button>
        <button
          type="button"
          className="nav-item collapse"
          title={collapseLabel}
          aria-expanded={!collapsed}
          onClick={onCollapse}
        >
          <CollapseIcon size={16} className="flip-rtl" aria-hidden />
          <span className="label">{collapseLabel}</span>
        </button>
        <div className="theme-seg" role="group" aria-label={t.theme}>
          {THEMES.map(([name, Icon]) => (
            <button
              key={name}
              type="button"
              aria-pressed={theme === name}
              aria-label={t.themes[name]}
              title={t.themes[name]}
              onClick={() => onTheme(name)}
            >
              <Icon size={14} aria-hidden />
            </button>
          ))}
        </div>
        <button
          type="button"
          className="nav-item theme-cycle"
          title={`${t.theme}: ${t.themes[theme]}`}
          aria-label={`${t.theme}: ${t.themes[theme]}`}
          onClick={() => onTheme(nextTheme)}
        >
          <ThemeIcon size={16} aria-hidden />
        </button>
      </div>
    </nav>
  );
}
