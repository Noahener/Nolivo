import { RotateCcw, Trash2 } from "lucide-react";
import { useState } from "react";
import { listTrash, purgeItem, restoreItem } from "../api/items";
import Button from "../components/Button";
import Dialog from "../components/Dialog";
import { EmptyState, ErrorState, LoadingState } from "../components/states";
import { useApp } from "../context";
import { locale } from "../i18n";
import { storeDraft } from "../lib/draft";
import { excerpt, heading, itemDate } from "../lib/entry";
import { useLoad } from "../lib/useLoad";
import type { Item } from "../types/item";

export default function Trash() {
  const { t, lang, fail } = useApp();
  const trash = useLoad<Item[]>(listTrash, []);
  const [confirming, setConfirming] = useState<Item | null>(null);
  const [restored, setRestored] = useState(false);

  const restore = (id: string) =>
    restoreItem(id).then(() => {
      setRestored(true);
      trash.reload();
    }, fail);

  const purge = (id: string) => {
    setConfirming(null);
    setRestored(false);
    purgeItem(id).then(() => {
      storeDraft(id, null);
      trash.reload();
    }, fail);
  };

  const day = new Intl.DateTimeFormat(locale(lang), { dateStyle: "medium" });

  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.nav.trash}</h1>
      </header>
      {restored && <p className="notice success" role="status">{t.restored}</p>}
      {trash.failed && <ErrorState onRetry={trash.reload} />}
      {!trash.loaded && !trash.failed && <LoadingState />}
      {trash.loaded && trash.data.length === 0 && (
        <EmptyState icon={Trash2} title={t.emptyTrash}>
          <p>{t.emptyTrashHelp}</p>
        </EmptyState>
      )}
      {trash.data.map((item) => (
        <article className="trash-row" key={item.id}>
          <div className="entry">
            <span className="entry-title" dir="auto">{heading(item, t)}</span>
            <span className="meta">
              {itemDate(item, lang)}
              {item.deleted_at !== null && ` · ${t.movedOn} ${day.format(item.deleted_at)}`}
            </span>
            <span className="entry-excerpt" dir="auto">{excerpt(item)}</span>
          </div>
          <div className="row">
            <Button compact icon={RotateCcw} onClick={() => restore(item.id)}>{t.restore}</Button>
            <Button variant="quiet" compact className="danger" icon={Trash2} onClick={() => setConfirming(item)}>
              {t.deleteForever}
            </Button>
          </div>
        </article>
      ))}
      {confirming && (
        <Dialog labelledBy="purge-title" describedBy="purge-text" onClose={() => setConfirming(null)}>
          <h2 id="purge-title">{t.deleteTitle}</h2>
          <p className="entry-title" dir="auto">{heading(confirming, t)}</p>
          <p id="purge-text">{t.deleteBody}</p>
          <div className="dialog-actions">
            <Button data-autofocus onClick={() => setConfirming(null)}>{t.cancel}</Button>
            <Button variant="destructive" onClick={() => purge(confirming.id)}>{t.confirmForever}</Button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
