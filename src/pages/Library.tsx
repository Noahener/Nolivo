import { Download, Library as LibraryIcon, Link, Plus, Square } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { addFiles, addLink, downloadFile, storageUse } from "../api/library";
import { cancelTask, onProgress } from "../api/web";
import Button from "../components/Button";
import EntryDetails from "../components/EntryDetails";
import EntryList from "../components/EntryList";
import LibraryFile from "../components/library/LibraryFile";
import WritingDesk from "../components/WritingDesk";
import { useApp } from "../context";
import { errorText } from "../i18n";
import { formatSize } from "../lib/entry";
import { useLoad } from "../lib/useLoad";
import type { StorageUse } from "../types/library";

interface Progress {
  resources: number;
  bytes: number;
  total?: number;
}

function Storage({ version }: { version: number }) {
  const { t, lang } = useApp();
  const use = useLoad<StorageUse | null>(useCallback(() => storageUse(), []), null);
  const reload = use.reload;
  useEffect(() => {
    if (version) reload();
  }, [version, reload]);
  if (!use.data) return null;
  const rows = (["library", "attachments", "web", "trash", "database", "free"] as const).map((key) => [
    t.library.storageRows[key],
    formatSize(use.data![key], lang),
  ]);
  return (
    <details className="storage">
      <summary>{t.library.storage}</summary>
      <dl>
        {rows.map(([name, value]) => (
          <div key={name}><dt>{name}</dt><dd>{value}</dd></div>
        ))}
      </dl>
    </details>
  );
}

export default function Library({ openId }: { openId: string | null }) {
  const { t, lang, open } = useApp();
  const [url, setUrl] = useState("");
  const [version, setVersion] = useState(0);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [problem, setProblem] = useState<unknown>(null);
  const [note, setNote] = useState<string | null>(null);

  /** One long operation at a time, with its progress shown. */
  const run = async (work: () => Promise<void>) => {
    if (progress) return;
    setProblem(null);
    setNote(null);
    setProgress({ resources: 0, bytes: 0 });
    let stop: (() => void) | undefined;
    try {
      stop = await onProgress((p) => setProgress(p));
      await work();
    } catch (error) {
      if (error !== "cancelled") setProblem(error);
    } finally {
      stop?.();
      setProgress(null);
      setVersion((n) => n + 1);
    }
  };

  const pick = () =>
    run(async () => {
      const done = await addFiles();
      if (!done) return;
      if (done.problem && done.problem !== "cancelled") setProblem(done.problem);
      if (done.duplicates) setNote(t.library.duplicates(done.duplicates));
      if (done.first) open(done.first, "library");
    });

  const fromAddress = (fetch: typeof addLink) =>
    run(async () => {
      const { item, duplicate } = await fetch(url);
      setUrl("");
      if (duplicate) setNote(t.library.duplicates(1));
      open(item.id, "library");
    });

  const busy = progress !== null;
  const header = (
    <>
      <div className="library-add">
        <Button variant="primary" icon={Plus} disabled={busy} onClick={() => void pick()}>{t.library.addFiles}</Button>
        <form className="capture-url" onSubmit={(e) => { e.preventDefault(); if (url.trim()) void fromAddress(addLink); }}>
          <input type="text" dir="ltr" inputMode="url" autoCapitalize="off" spellCheck={false} aria-label={t.library.address} placeholder="https://" value={url} onChange={(e) => setUrl(e.target.value.trimStart())} />
          <Button type="submit" compact icon={Link} disabled={busy || !url.trim()}>{t.library.saveLink}</Button>
          <Button compact icon={Download} disabled={busy || !url.trim()} onClick={() => void fromAddress(downloadFile)}>{t.library.download}</Button>
        </form>
      </div>
      {progress && (
        <div className="notice task" role="status">
          <span>
            {t.library.working}
            {progress.bytes > 0 && <> · {formatSize(progress.bytes, lang)}{progress.total ? ` / ${formatSize(progress.total, lang)}` : ""}</>}
          </span>
          <Button compact variant="quiet" icon={Square} onClick={() => void cancelTask()}>{t.cancel}</Button>
        </div>
      )}
      {note && <p className="notice" role="status">{note}</p>}
      {problem !== null && <p className="notice warning" role="alert">{errorText(t, problem)}</p>}
      <Storage version={version} />
    </>
  );

  return (
    <WritingDesk
      kind="library"
      openId={openId}
      icon={LibraryIcon}
      words={{
        title: t.nav.library,
        empty: t.library.empty,
        emptyHelp: t.library.emptyHelp,
        choose: t.library.choose,
        back: t.library.back,
      }}
      header={header}
      refresh={version}
      list={(items) => <EntryList items={items} activeId={openId} />}
      detail={(item, { saved, remove }) => (
        <>
          <EntryDetails key={item.id} item={item} description={t.library.description} onSaved={saved} onDelete={remove} />
          <LibraryFile key={`f-${item.id}`} item={item} />
        </>
      )}
    />
  );
}
