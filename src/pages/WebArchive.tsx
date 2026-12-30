import { Download, Globe, RotateCw, Square, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { cancelTask, capturePage, listCaptures, onProgress, removeCapture, viewCapture } from "../api/web";
import Button from "../components/Button";
import EntryDetails from "../components/EntryDetails";
import EntryList from "../components/EntryList";
import { ErrorState, LoadingState } from "../components/states";
import WritingDesk from "../components/WritingDesk";
import { useApp } from "../context";
import { errorText } from "../i18n";
import { formatSize } from "../lib/entry";
import { useLoad } from "../lib/useLoad";
import type { Item } from "../types/item";
import type { CaptureInfo, CaptureView, TaskProgress } from "../types/web";

/** One capture at a time; its state outlives the page that started it. */
interface Running {
  url: string;
  progress: TaskProgress;
}

function useCapture(onDone: (item: Item) => void) {
  const [running, setRunning] = useState<Running | null>(null);
  const [problem, setProblem] = useState<unknown>(null);

  const start = async (url: string, itemId: string | null) => {
    if (running || !url.trim()) return false;
    setProblem(null);
    setRunning({ url, progress: { resources: 0, bytes: 0 } });
    let stop: (() => void) | undefined;
    try {
      stop = await onProgress((progress) => setRunning((r) => r && { ...r, progress }));
      onDone(await capturePage(url, itemId));
      return true;
    } catch (error) {
      if (error !== "cancelled") setProblem(error);
      return false;
    } finally {
      stop?.();
      setRunning(null);
    }
  };
  return { running, problem, start };
}

function Saved({ item, version, onRecapture, onRemoved, busy }: {
  item: Item;
  version: number;
  busy: boolean;
  onRecapture: (url: string) => void;
  onRemoved: () => void;
}) {
  const { t, lang, fail } = useApp();
  const versions = useLoad<CaptureInfo[]>(
    useCallback(() => listCaptures(item.id), [item.id]),
    [],
  );
  const reload = versions.reload;
  useEffect(() => {
    if (version) reload();
  }, [version, reload]);
  const [chosen, setChosen] = useState<string | null>(null);
  const [reading, setReading] = useState(false);
  const [view, setView] = useState<CaptureView | null>(null);
  const [failed, setFailed] = useState(false);
  const capture = versions.data.find((c) => c.id === chosen) ?? versions.data[0];
  const id = capture?.id;

  useEffect(() => {
    if (!id) return;
    let current = true;
    setView(null);
    setFailed(false);
    viewCapture(id, reading).then(
      (v) => current && setView(v),
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  }, [id, reading]);

  if (versions.failed) return <ErrorState onRetry={versions.reload} />;
  if (!capture) return <LoadingState />;
  const when = (ms: number) =>
    new Date(ms).toLocaleString(lang === "ar" ? "ar-EG" : "en-GB", { dateStyle: "medium", timeStyle: "short" });
  const newerIncomplete = versions.data.some((c) => c.status === "partial" && c.captured_at > capture.captured_at);
  const offlineReady = capture.status === "complete" && view !== null && view.missing.length === 0;
  const offlinePartial = capture.status === "partial" || (view !== null && view.missing.length > 0);

  const remove = async () => {
    try {
      await removeCapture(capture.id);
      setChosen(null);
      versions.reload();
      onRemoved();
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className="saved-page">
      <p className="saved-origin">
        <span className="badge">{t.web.saved}</span>
        {offlineReady && <span className="badge offline">{t.web.offlineReady}</span>}
        {offlinePartial && <span className="badge partial">{t.web.offlinePartial}</span>}
        <bdi dir="ltr" className="saved-url">{capture.final_url}</bdi>
      </p>
      <p className="hint">
        {when(capture.captured_at)}
        {capture.author && <> · <bdi>{capture.author}</bdi></>}
        {capture.publisher && <> · <bdi>{capture.publisher}</bdi></>}
        {" · "}{formatSize(capture.size, lang)}
      </p>
      <div className="saved-bar">
        {versions.data.length > 1 && (
          <select aria-label={t.web.version} value={capture.id} onChange={(e) => setChosen(e.target.value)}>
            {versions.data.map((c) => (
              <option key={c.id} value={c.id}>
                {when(c.captured_at)}{c.status === "partial" ? ` (${t.web.partial})` : ""}
              </option>
            ))}
          </select>
        )}
        <div className="md-mode" role="group" aria-label={t.web.viewAs}>
          {[false, true].map((mode) => (
            <button type="button" key={String(mode)} aria-pressed={reading === mode} onClick={() => setReading(mode)}>
              {mode ? t.web.reader : t.web.page}
            </button>
          ))}
        </div>
        <Button compact icon={RotateCw} disabled={busy} onClick={() => onRecapture(capture.url)}>{t.web.recapture}</Button>
        {versions.data.length > 1 && (
          <Button compact variant="quiet" icon={Trash2} onClick={remove}>{t.web.removeVersion}</Button>
        )}
      </div>

      {reading && <p className="notice" role="note">{t.web.readerNote}</p>}
      {capture.status === "partial" && (
        <p className="notice warning" role="status">
          {capture.note === "needs_scripts" ? t.web.needsScripts : t.web.partialNote}
        </p>
      )}
      {newerIncomplete && <p className="notice">{t.web.newerPartial}</p>}
      {view && view.missing.length > 0 && (
        <details className="missing">
          <summary>{t.web.missing}: {view.missing.length}</summary>
          <ul>
            {view.missing.map((m, i) => (
              <li key={i}><bdi dir="ltr">{m.url}</bdi> <span className="hint">{errorText(t, m.reason)}</span></li>
            ))}
          </ul>
        </details>
      )}
      {failed && <p className="notice warning" role="alert">{t.web.damaged}</p>}
      {!view && !failed && <LoadingState />}
      {/* No scripts, forms, popups or access to the app: see docs/security.md. */}
      {view && <iframe className="saved-frame" sandbox="" referrerPolicy="no-referrer" title={capture.title} srcDoc={view.html} />}
    </div>
  );
}

export default function WebArchive({ openId, initialUrl, onInitialUsed }: {
  openId: string | null;
  initialUrl?: string | null;
  onInitialUsed?: () => void;
}) {
  const { t, open } = useApp();
  const [url, setUrl] = useState("");
  const [version, setVersion] = useState(0);
  useEffect(() => {
    if (!initialUrl) return;
    setUrl(initialUrl);
    onInitialUsed?.();
  }, [initialUrl, onInitialUsed]);
  const task = useCapture((item) => {
    setVersion((n) => n + 1);
    if (item.id !== openId) open(item.id, "web");
  });

  const header = (
    <>
      <form
        className="capture-url"
        onSubmit={(e) => {
          e.preventDefault();
          void task.start(url, null).then((ok) => ok && setUrl(""));
        }}
      >
        <input type="text" dir="ltr" inputMode="url" autoCapitalize="off" spellCheck={false} aria-label={t.web.address} placeholder="https://" value={url} onChange={(e) => setUrl(e.target.value.trimStart())} />
        <Button type="submit" variant="primary" icon={Download} disabled={!url.trim() || task.running !== null}>{t.web.save}</Button>
      </form>
      {task.running && (
        <div className="notice task" role="status">
          <span>
            {t.web.saving} · {task.running.progress.resources} · {formatSize(task.running.progress.bytes, "en")}
          </span>
          <Button compact variant="quiet" icon={Square} onClick={() => void cancelTask()}>{t.cancel}</Button>
        </div>
      )}
      {task.problem !== null && <p className="notice warning" role="alert">{errorText(t, task.problem)}</p>}
    </>
  );

  return (
    <WritingDesk
      kind="web"
      openId={openId}
      icon={Globe}
      words={{
        title: t.nav.web,
        empty: t.web.empty,
        emptyHelp: t.web.emptyHelp,
        choose: t.web.choose,
        back: t.web.back,
      }}
      header={header}
      refresh={version}
      list={(items) => <EntryList items={items} activeId={openId} />}
      detail={(item, { saved, remove }) => (
        <>
          <EntryDetails key={item.id} item={item} onSaved={saved} onDelete={remove} />
          <Saved
            key={`v-${item.id}`}
            item={item}
            version={version}
            busy={task.running !== null}
            onRecapture={(address) => void task.start(address, item.id)}
            onRemoved={() => setVersion((n) => n + 1)}
          />
        </>
      )}
    />
  );
}
