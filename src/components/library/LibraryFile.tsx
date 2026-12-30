// What is known about one library entry, what can be done with its file, and the
// viewer that suits it.
import { Download, ExternalLink, ShieldCheck } from "lucide-react";
import { Suspense, lazy, useCallback, useState } from "react";
import { describe, listLibrary, openExternally, verifyFile } from "../../api/library";
import { saveAttachment } from "../../api/transfer";
import { useApp } from "../../context";
import { locale } from "../../i18n";
import { formatSize } from "../../lib/entry";
import { useAction } from "../../lib/useAction";
import { useLoad } from "../../lib/useLoad";
import type { Item } from "../../types/item";
import type { LibraryEntry } from "../../types/library";
import Button from "../Button";
import Dialog from "../Dialog";
import { ErrorState, LoadingState } from "../states";
import BookViewer from "./BookViewer";
import MediaViewer from "./MediaViewer";

// The PDF renderer is large; it is loaded when a document is first opened.
const PdfViewer = lazy(() => import("./PdfViewer"));

/** The same limit the app's own reading command enforces. */
const MAX_VIEW_BYTES = 200 * 1024 * 1024;

function Details({ item, entry, onChanged }: { item: Item; entry: LibraryEntry; onChanged: () => void }) {
  const { t, lang, fail } = useApp();
  const [author, setAuthor] = useState(entry.author);
  const [source, setSource] = useState(entry.source_url);
  const changed = author !== entry.author || source !== entry.source_url;
  return (
    <details className="library-meta">
      <summary>
        {t.library.formats[entry.format]}
        {entry.attachment_id && <> · {formatSize(entry.size, lang)}</>}
        {entry.author && <> · <bdi>{entry.author}</bdi></>}
      </summary>
      <form className="details" onSubmit={(e) => {
        e.preventDefault();
        describe(item.id, author, source).then(onChanged, fail);
      }}>
        {entry.name && <p className="hint">{t.library.fileName}: <bdi>{entry.name}</bdi></p>}
        <p className="hint">{t.library.added}: {new Date(item.created_at).toLocaleDateString(locale(lang), { dateStyle: "medium" })}</p>
        <input dir="auto" aria-label={t.library.author} placeholder={t.library.author} value={author} onChange={(e) => setAuthor(e.target.value)} />
        <input dir="ltr" aria-label={t.library.source} placeholder={t.library.source} value={source} onChange={(e) => setSource(e.target.value)} />
        <div className="details-actions">
          <Button type="submit" compact disabled={!changed}>{t.save}</Button>
        </div>
      </form>
    </details>
  );
}

function FileActions({ id }: { id: string }) {
  const { t } = useApp();
  const action = useAction();
  const [asking, setAsking] = useState(false);
  const [savedTo, setSavedTo] = useState<string | null>(null);
  const [intact, setIntact] = useState<boolean | null>(null);
  return (
    <>
      <div className="saved-bar">
        <Button compact icon={ExternalLink} onClick={() => setAsking(true)}>{t.library.openOutside}</Button>
        <Button compact variant="quiet" icon={Download} onClick={() => action.run(async () => setSavedTo(await saveAttachment(id)))}>{t.files.save}</Button>
        <Button compact variant="quiet" icon={ShieldCheck} busy={action.busy} onClick={() => action.run(async () => setIntact(await verifyFile(id)))}>{t.library.check}</Button>
      </div>
      {intact === true && <p className="notice success" role="status">{t.library.intact}</p>}
      {intact === false && <p className="notice warning" role="alert">{t.errors.attachment_damaged}</p>}
      {savedTo && <p className="notice warning" role="status">{t.files.saved}<span className="path">{savedTo}</span></p>}
      {asking && (
        <Dialog className="confirm" labelledBy="open-outside" describedBy="open-outside-text" onClose={() => setAsking(false)}>
          <h2 id="open-outside">{t.library.openOutside}</h2>
          <p id="open-outside-text">{t.library.openWarning}</p>
          <div className="dialog-actions">
            <Button data-autofocus onClick={() => setAsking(false)}>{t.cancel}</Button>
            <Button variant="primary" onClick={() => {
              setAsking(false);
              void action.run(() => openExternally(id));
            }}>{t.library.open}</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

function Viewer({ entry, id }: { entry: LibraryEntry; id: string }) {
  const { t } = useApp();
  // A book is read in place; everything else is loaded to be shown.
  if (entry.format === "epub") return <BookViewer id={id} />;
  if (entry.format === "other") return <p className="notice">{t.library.noPreview}</p>;
  if (entry.size > MAX_VIEW_BYTES) return <p className="notice">{t.errors.too_large_to_view}</p>;
  if (entry.format === "pdf") {
    return (
      <Suspense fallback={<LoadingState />}>
        <PdfViewer id={id} />
      </Suspense>
    );
  }
  return <MediaViewer entry={entry} id={id} />;
}

export default function LibraryFile({ item }: { item: Item }) {
  const { t } = useApp();
  const entries = useLoad<LibraryEntry[]>(useCallback(() => listLibrary(), []), []);
  const entry = entries.data.find((e) => e.item_id === item.id);
  if (entries.failed) return <ErrorState onRetry={entries.reload} />;
  if (!entry) return <LoadingState />;
  return (
    <div className="saved-page">
      <Details item={item} entry={entry} onChanged={entries.reload} />
      {entry.format === "link" ? (
        <>
          <p className="saved-origin">
            <span className="badge">{t.library.linkOnly}</span>
            <bdi dir="ltr" className="saved-url">{entry.source_url}</bdi>
          </p>
          <p className="hint">{t.library.linkHelp}</p>
        </>
      ) : entry.attachment_id === null ? (
        <p className="notice warning" role="alert">{t.library.missing}</p>
      ) : (
        <>
          <FileActions key={`a-${entry.attachment_id}`} id={entry.attachment_id} />
          <Viewer key={`v-${entry.attachment_id}`} entry={entry} id={entry.attachment_id} />
        </>
      )}
    </div>
  );
}
