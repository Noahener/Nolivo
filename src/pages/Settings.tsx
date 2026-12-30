import { DatabaseBackup } from "lucide-react";
import { useEffect, useState } from "react";
import { storageUse } from "../api/library";
import About from "../components/settings/About";
import Appearance, { type AppearanceProps } from "../components/settings/Appearance";
import Profiles from "../components/settings/Profiles";
import Button from "../components/Button";
import { useApp } from "../context";
import { locale } from "../i18n";
import type { AutoLock } from "../lib/useAutoLock";
import type { ArchiveInfo, ProfileList } from "../types/profile";
import Security from "./Security";

export const SECTIONS = ["general", "appearance", "security", "profiles", "data", "about"] as const;
export type Section = (typeof SECTIONS)[number];

interface Props extends AppearanceProps {
  section: Section;
  onSection: (section: Section) => void;
  onLanguage: () => void;
  autoLock: AutoLock;
  onAutoLock: (value: AutoLock) => void;
  lockOnBackground: boolean;
  onLockOnBackground: (value: boolean) => void;
  onLock: () => void;
  info: ArchiveInfo;
  onEncryption: () => void;
  profiles: ProfileList;
  onProfiles: () => void;
  onSwitch: (id: string) => void;
  onBackup: () => void;
}

export default function Settings(props: Props) {
  const { t } = useApp();
  const { section } = props;
  const scope = section === "security" || section === "data" ? t.settings.perProfile
    : section === "general" || section === "appearance" ? t.settings.appWide : null;

  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.settings.title}</h1>
      </header>
      <nav className="tabs" aria-label={t.settings.title}>
        {SECTIONS.map((name) => (
          <button
            key={name}
            type="button"
            aria-current={section === name ? "page" : undefined}
            onClick={() => props.onSection(name)}
          >
            {t.settings.tabs[name]}
          </button>
        ))}
      </nav>
      {scope && <p className="meta">{scope}</p>}
      {section === "general" && (
        <div className="panel">
          <h2>{t.settings.language}</h2>
          <Button onClick={props.onLanguage}>{t.otherLanguage}</Button>
        </div>
      )}
      {section === "appearance" && <Appearance {...props} />}
      {section === "security" && (
        <Security
          autoLock={props.autoLock}
          onAutoLock={props.onAutoLock}
          lockOnBackground={props.lockOnBackground}
          onLockOnBackground={props.onLockOnBackground}
          onLock={props.onLock}
          encrypted={props.info.encrypted}
          onEncryption={props.onEncryption}
        />
      )}
      {section === "profiles" && (
        <Profiles list={props.profiles} onChanged={props.onProfiles} onSwitch={props.onSwitch} />
      )}
      {section === "data" && <Data folder={props.info.folder} onBackup={props.onBackup} />}
      {section === "about" && <About />}
    </div>
  );
}

function Data({ folder, onBackup }: { folder: string; onBackup: () => void }) {
  const { t, lang, fail } = useApp();
  const [bytes, setBytes] = useState<number | null>(null);
  useEffect(() => {
    void Promise.resolve(storageUse()).then((use) => setBytes(use?.database ?? null), fail);
  }, [fail]);
  return (
    <>
      <div className="panel">
        <h2>{t.settings.folder}</h2>
        <span className="path">{folder}</span>
        {bytes !== null && (
          <p className="meta">
            {new Intl.NumberFormat(locale(lang), { style: "unit", unit: "megabyte", maximumFractionDigits: 1 }).format(bytes / 1_000_000)}
          </p>
        )}
      </div>
      <Button icon={DatabaseBackup} onClick={onBackup}>{t.settings.openBackup}</Button>
    </>
  );
}
