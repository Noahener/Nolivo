import { useCallback, useEffect, useMemo, useState } from "react";
import { CircleAlert, Undo2, X } from "lucide-react";
import BottomNav from "./components/BottomNav";
import Button from "./components/Button";
import QuickCapture from "./components/QuickCapture";
import ShareBanner from "./components/ShareBanner";
import Sidebar from "./components/Sidebar";
import { AppContext, type View } from "./context";
import { type Lang, errorText, strings } from "./i18n";
import { type Theme, applyTheme, readPreference, storePreference } from "./lib/preferences";
import { undoSuggestion } from "./api/items";
import { type SharedItem, onSharedItem, takeSharedItem } from "./api/share";
import { setWindowTheme, toggleFullscreen } from "./api/window";
import { archiveInfo, listProfiles, switchProfile } from "./api/profiles";
import ProfilePicker from "./components/ProfilePicker";
import { type Appearance, applyAppearance, readAppearance, storeAppearance } from "./lib/accent";
import Onboarding from "./pages/Onboarding";
import Settings, { type Section } from "./pages/Settings";
import { type ArchiveInfo, DEFAULT_PROFILE, type ProfileList } from "./types/profile";
import { lockArchive } from "./api/vault";
import { onDraftFailure, savesDone } from "./lib/draft";
import { useArchiveStatus } from "./lib/useArchiveStatus";
import { AUTO_LOCK_MINUTES, type AutoLock, useAutoLock } from "./lib/useAutoLock";
import { useMobileLifecycle } from "./lib/useMobileLifecycle";
import { usePhone } from "./lib/usePhone";
import Backup from "./pages/Backup";
import Explore from "./pages/Explore";
import Recovery from "./pages/Recovery";
import StatusUnknown from "./pages/StatusUnknown";
import Setup from "./pages/Setup";
import Unlock from "./pages/Unlock";
import Home from "./pages/Home";
import Journal from "./pages/Journal";
import Library from "./pages/Library";
import Memory from "./pages/Memory";
import Notes from "./pages/Notes";
import WebArchive from "./pages/WebArchive";
import type { ItemKind } from "./types/item";
import Trash from "./pages/Trash";

const THEMES: Theme[] = ["system", "light", "dark"];
const ONE_PROFILE: ProfileList = { profiles: [{ id: DEFAULT_PROFILE, name: "" }], active: DEFAULT_PROFILE };
const UNKNOWN_INFO: ArchiveInfo = { encrypted: true, folder: "" };
/** Auto-lock is a security choice, so each profile has its own. */
const autoLockName = (profile: string) => (profile === DEFAULT_PROFILE ? "autolock" : `autolock.${profile}`);
const bgLockName = (profile: string) => (profile === DEFAULT_PROFILE ? "bglock" : `bglock.${profile}`);

const NOTHING_OPEN = { journal: null, note: null, web: null, library: null };
const VIEWS = { journal: "journal", note: "notes", web: "web", library: "library" } as const;

export default function App() {
  const [lang, setLang] = useState<Lang>(() =>
    readPreference("lang", ["en", "ar"], navigator.language.startsWith("ar") ? "ar" : "en"),
  );
  const [theme, setTheme] = useState<Theme>(() => readPreference("theme", THEMES, "system"));
  const [collapsed, setCollapsed] = useState(
    () => readPreference("sidebar", ["open", "collapsed"], "open") === "collapsed",
  );
  const [view, setView] = useState<View>("home");
  // Journal and Notes each remember their own open entry.
  const [openIds, setOpenIds] = useState<Record<ItemKind, string | null>>(NOTHING_OPEN);
  const [query, setQuery] = useState("");
  const [capturing, setCapturing] = useState(false);
  const [captured, setCaptured] = useState<ItemKind | null>(null);
  const [stamp, setStamp] = useState(0);
  const [error, setError] = useState<unknown>(null);
  const [hiddenId, setHiddenId] = useState<string | null>(null);
  const [autoLock, setAutoLock] = useState<AutoLock>(() =>
    readPreference("autolock", [...AUTO_LOCK_MINUTES], "15"),
  );
  const [lockOnBackground, setLockOnBackground] = useState<boolean>(() =>
    readPreference("bglock", ["yes", "no"], "no") === "yes",
  );
  const [shared, setShared] = useState<SharedItem | null>(null);
  const [sharedWebUrl, setSharedWebUrl] = useState<string | null>(null);
  const [captureSeed, setCaptureSeed] = useState<string | null>(null);
  const [appearance, setAppearance] = useState<Appearance>(readAppearance);
  const [profiles, setProfiles] = useState<ProfileList>(ONE_PROFILE);
  const [info, setInfo] = useState<ArchiveInfo>(UNKNOWN_INFO);
  const [section, setSection] = useState<Section>("general");
  const [onboarding, setOnboarding] = useState(false);
  const t = strings[lang];
  const phone = usePhone();
  const draftsFailed = useCallback(() => setError("draft_not_saved"), []);
  const { state: archive, check: checkArchive } = useArchiveStatus(draftsFailed);
  const ready = archive.kind === "ready";

  useEffect(() => onDraftFailure(draftsFailed), [draftsFailed]);
  const chooseAutoLock = useCallback((value: AutoLock) => {
    setAutoLock(value);
    storePreference(autoLockName(profiles.active), value);
  }, [profiles.active]);

  const chooseLockOnBackground = useCallback((value: boolean) => {
    setLockOnBackground(value);
    storePreference(bgLockName(profiles.active), value ? "yes" : "no");
  }, [profiles.active]);

  const loadProfiles = useCallback(() => {
    void Promise.resolve()
      .then(listProfiles)
      .then((list) => {
        if (!list?.profiles) return;
        setProfiles(list);
        setAutoLock(readPreference(autoLockName(list.active), [...AUTO_LOCK_MINUTES], "15"));
        setLockOnBackground(readPreference(bgLockName(list.active), ["yes", "no"], "no") === "yes");
      })
      .catch(() => {});
  }, []);
  useEffect(loadProfiles, [loadProfiles]);

  const loadInfo = useCallback(() => {
    void Promise.resolve()
      .then(archiveInfo)
      .then((next) => next && setInfo(next))
      .catch(() => {});
  }, []);
  useEffect(() => { if (ready) loadInfo(); }, [ready, loadInfo]);

  // Only a first run sees it. An existing archive never does.
  useEffect(() => {
    if (archive.kind === "checking") return;
    if (readPreference("onboarded", ["yes", "no"], "no") === "yes") return;
    if (archive.kind === "gate" && archive.gate === "new") setOnboarding(true);
    else if (!onboarding) storePreference("onboarded", "yes");
  }, [archive, onboarding]);

  const switchTo = useCallback((id: string) => {
    void savesDone()
      .then(() => switchProfile(id))
      // A fresh page: nothing of the other archive survives in memory.
      .then(() => window.location.reload(), setError);
  }, []);

  const lock = useCallback(() => {
    setError(null);
    void savesDone().then(() => lockArchive()).then(() => {
      // Nothing from the open archive stays on screen or in the app's state.
      setOpenIds(NOTHING_OPEN);
      setQuery("");
      setView("home");
      setCapturing(false);
      setCaptureSeed(null);
      setCaptured(null);
      setHiddenId(null);
      setShared(null);
      setSharedWebUrl(null);
      checkArchive();
    }, setError);
  }, [checkArchive]);
  const encrypted = info.encrypted;
  useAutoLock(autoLock, ready && encrypted && !onboarding, lock);

  // Pull any link/text shared into Nolivo via the OS Share Sheet.
  useEffect(() => {
    if (!ready) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void Promise.resolve()
      .then(() => takeSharedItem())
      .then((item) => {
        if (active && item) setShared(item);
      })
      .catch(() => {});
    void Promise.resolve()
      .then(() => onSharedItem((item) => {
        if (active) setShared(item);
      }))
      .then((stop) => {
        if (active) unlisten = stop;
        else stop?.();
      })
      .catch(() => {});
    return () => {
      active = false;
      unlisten?.();
    };
  }, [ready]);

  const handleBack = useCallback(() => {
    if (!ready) return false;
    if (capturing) {
      setCapturing(false);
      setCaptureSeed(null);
      return true;
    }
    const openDialog = document.querySelector("dialog[open]") as HTMLDialogElement | null;
    if (openDialog) {
      openDialog.close();
      return true;
    }
    const kindByView: Partial<Record<View, ItemKind>> = {
      journal: "journal",
      notes: "note",
      web: "web",
      library: "library",
    };
    const kind = kindByView[view];
    if (kind && openIds[kind] !== null) {
      setOpenIds((all) => ({ ...all, [kind]: null }));
      return true;
    }
    if (view !== "home") {
      setView("home");
      return true;
    }
    return false;
  }, [ready, capturing, view, openIds]);

  useMobileLifecycle({
    lockable: ready && encrypted && !onboarding,
    lockOnBackground,
    onLock: lock,
    onBack: phone ? handleBack : undefined,
  });

  // Pages load their data when shown, so only remembered selections need clearing.
  const onRestored = useCallback(() => {
    setOpenIds(NOTHING_OPEN);
    setQuery("");
  }, []);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
    storePreference("lang", lang);
  }, [lang]);

  useEffect(() => storePreference("sidebar", collapsed ? "collapsed" : "open"), [collapsed]);

  useEffect(() => {
    applyAppearance(appearance);
    storeAppearance(appearance);
  }, [appearance]);

  useEffect(() => {
    applyTheme(theme);
    storePreference("theme", theme);
    // The title bar belongs to the system: ask it to match.
    void Promise.resolve().then(() => setWindowTheme(theme)).catch(() => {});
  }, [theme]);

  const go = useCallback((next: View) => {
    setError(null);
    setView(next);
  }, []);

  const open = useCallback((id: string | null, kind: ItemKind = "journal") => {
    setError(null);
    setOpenIds((all) => ({ ...all, [kind]: id }));
    setView(VIEWS[kind]);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code === "F11") {
        e.preventDefault();
        if (!e.repeat) void Promise.resolve().then(toggleFullscreen).catch(() => {});
        return;
      }
      if (!e.ctrlKey && !e.metaKey) return;
      // Locking works even while a confirmation is open.
      if (e.code === "KeyL" && ready && encrypted) {
        e.preventDefault();
        lock();
        return;
      }
      // A confirmation must be answered before anything else happens.
      if (!ready || document.querySelector("dialog[open]")) return;
      // `code` is the physical key, so shortcuts also work on an Arabic layout.
      if (e.code === "KeyN" && e.shiftKey) setCapturing(true);
      else if (e.code === "KeyN") open("new", view === "notes" ? "note" : "journal");
      else if (e.code === "KeyK") go("explore");
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, go, lock, ready, encrypted, view]);

  const undoHide = () => {
    if (!hiddenId) return;
    undoSuggestion(hiddenId).then(() => {
      setHiddenId(null);
      setStamp((n) => n + 1);
    }, setError);
  };

  useEffect(() => {
    if (!captured) return;
    const timer = setTimeout(() => setCaptured(null), 4000);
    return () => clearTimeout(timer);
  }, [captured]);

  const onCaptured = (kind: ItemKind) => {
    setCapturing(false);
    setCaptured(kind);
    setStamp((n) => n + 1);
  };

  const context = useMemo(
    () => ({ lang, t, open, fail: setError, stamp, hid: setHiddenId }),
    [lang, t, open, stamp],
  );

  const toggleLanguage = () => setLang(lang === "ar" ? "en" : "ar");

  if (archive.kind === "checking") return null;

  const errorBar = error !== null && (
    <div className="error" role="alert">
      <CircleAlert size={16} aria-hidden />
      <span>{errorText(t, error)}</span>
      <Button variant="quiet" compact icon={X} label="✕" onClick={() => setError(null)} />
    </div>
  );

  if (onboarding) {
    return (
      <AppContext.Provider value={context}>
        <main className="alone">
          {errorBar}
          <Onboarding
            profiles={profiles}
            theme={theme}
            onTheme={setTheme}
            appearance={appearance}
            onAppearance={setAppearance}
            autoLock={autoLock}
            onAutoLock={chooseAutoLock}
            onDone={() => {
              storePreference("onboarded", "yes");
              setOnboarding(false);
              checkArchive();
            }}
          />
          <button type="button" className="quiet" onClick={toggleLanguage}>
            {t.otherLanguage}
          </button>
        </main>
      </AppContext.Provider>
    );
  }

  if (archive.kind !== "ready") {
    return (
      <AppContext.Provider value={context}>
        <main className="alone">
          {errorBar}
          <ProfilePicker list={profiles} onSwitch={switchTo} />
          {archive.kind === "gate" ? (
            archive.gate === "locked" ? (
              <Unlock onDone={checkArchive} />
            ) : (
              <Setup key={archive.gate} upgrade={archive.gate === "plaintext"} onDone={checkArchive} />
            )
          ) : archive.kind === "broken" ? (
            <Recovery problem={archive.problem} onOpen={checkArchive} onRestoreFailed={checkArchive} />
          ) : (
            <StatusUnknown onRetry={checkArchive} />
          )}
          <button type="button" className="quiet" onClick={toggleLanguage}>
            {t.otherLanguage}
          </button>
        </main>
      </AppContext.Provider>
    );
  }

  const activeProfile = profiles.profiles.length > 1 ? profiles.profiles.find((p) => p.id === profiles.active) : undefined;
  const showProfiles = () => { setSection("profiles"); go("settings"); };

  return (
    <AppContext.Provider value={context}>
      <div className={phone ? "shell phone" : collapsed ? "shell collapsed" : "shell"}>
        {!phone && (
          <Sidebar
            view={view}
            onView={go}
            theme={theme}
            onTheme={setTheme}
            onLanguage={toggleLanguage}
            collapsed={collapsed}
            onCollapse={() => setCollapsed((c) => !c)}
            onLock={encrypted ? lock : undefined}
            profile={activeProfile}
            onProfile={showProfiles}
            onCapture={() => setCapturing(true)}
          />
        )}
        <main>
          {errorBar}
          {shared && (
            <ShareBanner
              item={shared}
              onSaveWeb={(url) => {
                setShared(null);
                setSharedWebUrl(url);
                go("web");
              }}
              onCapture={(text) => {
                setShared(null);
                setCaptureSeed(text);
                setCapturing(true);
              }}
              onDismiss={() => setShared(null)}
            />
          )}
          {hiddenId && (
            <div className="notice" role="status">
              <span>{t.memory.hiddenNotice}</span>
              <Button variant="quiet" compact icon={Undo2} onClick={undoHide}>{t.memory.undo}</Button>
              <Button variant="quiet" compact icon={X} label={t.cancel} onClick={() => setHiddenId(null)} />
            </div>
          )}
          {view === "home" && <Home onView={go} />}
          {captured && (
            <p className="notice success" role="status">
              {captured === "note" ? t.capture.savedNote : t.capture.savedJournal}
            </p>
          )}
          {view === "journal" && <Journal openId={openIds.journal} />}
          {view === "notes" && <Notes openId={openIds.note} />}
          {view === "web" && (
            <WebArchive
              openId={openIds.web}
              initialUrl={sharedWebUrl}
              onInitialUsed={() => setSharedWebUrl(null)}
            />
          )}
          {view === "library" && <Library openId={openIds.library} />}
          {view === "memory" && (
            <Memory onSearch={(term) => { setQuery(term); go("explore"); }} />
          )}
          {view === "explore" && <Explore query={query} onQuery={setQuery} />}
          {view === "backup" && <Backup onRestored={onRestored} onRestoreFailed={checkArchive} />}
          {view === "settings" && (
            <Settings
              section={section}
              onSection={setSection}
              onLanguage={toggleLanguage}
              theme={theme}
              onTheme={setTheme}
              appearance={appearance}
              onAppearance={setAppearance}
              autoLock={autoLock}
              onAutoLock={chooseAutoLock}
              lockOnBackground={lockOnBackground}
              onLockOnBackground={chooseLockOnBackground}
              onLock={lock}
              info={info}
              onEncryption={() => { loadInfo(); checkArchive(); }}
              profiles={profiles}
              onProfiles={loadProfiles}
              onSwitch={switchTo}
              onBackup={() => go("backup")}
            />
          )}
          {view === "trash" && <Trash />}
        </main>
        {phone && (
          <BottomNav
            view={view}
            onView={go}
            onLanguage={toggleLanguage}
            onCapture={() => setCapturing(true)}
            onLock={encrypted ? lock : undefined}
            profile={activeProfile}
            onProfile={showProfiles}
          />
        )}
        {capturing && (
          <QuickCapture
            initialText={captureSeed}
            onClose={() => { setCapturing(false); setCaptureSeed(null); }}
            onSaved={(kind) => { setCaptureSeed(null); onCaptured(kind); }}
          />
        )}
      </div>
    </AppContext.Provider>
  );
}
