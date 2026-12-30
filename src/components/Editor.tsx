import { CalendarDays, Check, Save, Trash2, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { createItem, updateItem } from "../api/items";
import { useApp } from "../context";
import { locale } from "../i18n";
import { type Draft, draftFrom, loadDraft, storeDraft, toInput, whileSaving } from "../lib/draft";
import type { Item, ItemKind } from "../types/item";
import Button from "./Button";
import DateField from "./DateField";
import { MarkdownField, MarkdownView } from "./Markdown";

const AUTOSAVE_MS = 1500;

interface Props {
  kind: ItemKind;
  item: Item | null; // null while writing a new entry
  onSaved: (item: Item) => void;
  onDelete: (item: Item) => void;
}

const same = (a: Draft, b: Draft) => JSON.stringify(a) === JSON.stringify(b);

/** A new journal entry is about today until the writer says otherwise. */
const blank = (kind: ItemKind): Draft => {
  const draft = draftFrom(null);
  if (kind === "note") return draft;
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  const today = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
  return { ...draft, precision: "day", date: today };
};

/** Whether a draft is complete enough to be saved without being asked. */
const savable = (d: Draft) =>
  Boolean(d.title.trim() || d.body.trim()) &&
  !d.tagText.trim() &&
  (d.precision === null || /^[1-9]\d{3}-\d{2}-\d{2}$/.test(d.date));

/** Give it a `key` per entry: its state belongs to one entry. */
export default function Editor({ kind, item: given, onSaved, onDelete }: Props) {
  const { t, lang, fail } = useApp();
  // A new entry gets its identity from the first save, without a fresh editor.
  const [item, setItem] = useState(given);
  const draftId = item?.id ?? (kind === "note" ? "new-note" : "new");
  const [saved, setSaved] = useState(() => (item ? draftFrom(item) : blank(kind)));
  const [draft, setDraft] = useState<Draft>(() => loadDraft(draftId) ?? saved);
  const [reading, setReading] = useState(false);
  // Autosave starts once the writer types; a restored draft can still be discarded.
  const [touched, setTouched] = useState(false);
  const failed = useRef<Draft | null>(null);
  const [restored, setRestored] = useState(() => loadDraft(draftId) !== null);
  const [busy, setBusy] = useState(false);
  const bodyRef = useRef<HTMLTextAreaElement>(null);
  const dirty = !same(draft, saved);

  useEffect(() => storeDraft(draftId, dirty ? draft : null), [draftId, draft, dirty]);

  // Persist unsaved edits immediately when a phone backgrounds or suspends the app.
  const latestDraft = useRef({ draftId, draft, dirty });
  latestDraft.current = { draftId, draft, dirty };
  useEffect(() => {
    const flush = () => {
      const { draftId: id, draft: current, dirty: isDirty } = latestDraft.current;
      if (isDirty) storeDraft(id, current);
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") flush();
    };
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("pagehide", flush);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("pagehide", flush);
    };
  }, []);

  const change = (patch: Partial<Draft>) => {
    setTouched(true);
    setDraft((d) => ({ ...d, ...patch }));
  };

  const addTag = () => {
    const tag = draft.tagText.trim().replace(/^#+/, "");
    if (!tag) return change({ tagText: "" });
    change({ tags: draft.tags.includes(tag) ? draft.tags : [...draft.tags, tag], tagText: "" });
  };

  const saveDraft = async () => {
    if (busy || !dirty) return;
    setBusy(true);
    try {
      const input = toInput(draft);
      const result = item
        ? await updateItem(item.id, input)
        : await createItem({ ...input, item_type: kind });
      // Text typed while saving stays a draft of the saved entry.
      const latest = loadDraft(draftId);
      storeDraft(draftId, null);
      if (latest && !same(latest, draft)) storeDraft(result.id, latest);
      const next = draftFrom(result);
      setItem(result);
      setSaved(next);
      setDraft((current) => (same(current, draft) ? next : current));
      setRestored(false);
      onSaved(result);
    } catch (error) {
      failed.current = draft;
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const save = () => whileSaving(saveDraft());

  const latestSave = useRef(save);
  latestSave.current = save;
  useEffect(() => {
    if (!touched || !dirty || busy || !savable(draft) || draft === failed.current) return;
    const timer = setTimeout(() => void latestSave.current(), AUTOSAVE_MS);
    return () => clearTimeout(timer);
  }, [draft, dirty, busy, touched]);

  const onKeyDown = (e: KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.code === "KeyS") {
      e.preventDefault();
      void save();
    }
  };

  return (
    <form className="editor" onKeyDown={onKeyDown} onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <div className="editor-bar">
        <Button type="submit" variant="primary" icon={Save} disabled={!dirty || busy}>{t.save}</Button>
        <span className="status-ok" role="status">
          {busy ? t.saving : item && !dirty && (<><Check size={14} aria-hidden />{t.saved}</>)}
        </span>
        {item && (
          <Button variant="quiet" className="danger" icon={Trash2} onClick={() => onDelete(item)}>{t.delete}</Button>
        )}
      </div>
      {restored && dirty && (
        <p className="notice warning" role="status">
          {t.draftRestored}
          <Button variant="quiet" compact className="accent" onClick={() => { setDraft(saved); setRestored(false); }}>
            {t.discard}
          </Button>
        </p>
      )}
      <input
        className="editor-title"
        dir="auto"
        aria-label={t.title}
        placeholder={t.title}
        value={draft.title}
        onChange={(e) => change({ title: e.target.value })}
      />
      <div className="editor-meta">
        {kind === "journal" && (
          <>
            <CalendarDays size={14} aria-hidden />
            <DateField precision={draft.precision} date={draft.date} onChange={(precision, date) => change({ precision, date })} />
          </>
        )}
        {item && (
          <span className="meta">
            {t.added} {new Intl.DateTimeFormat(locale(lang), { dateStyle: "medium", timeStyle: "short" }).format(item.created_at)}
          </span>
        )}
      </div>
      <div className="tags" role="group" aria-label={t.tags}>
        {draft.tags.map((tag) => (
          <button
            type="button"
            key={tag}
            className="tag"
            aria-label={`${t.removeTag}: ${tag}`}
            title={t.removeTag}
            onClick={() => change({ tags: draft.tags.filter((x) => x !== tag) })}
          >
            <bdi>#{tag}</bdi>
            <X size={12} aria-hidden />
          </button>
        ))}
        <input
          dir="auto"
          aria-label={t.addTag}
          placeholder={t.addTag}
          value={draft.tagText}
          onChange={(e) => change({ tagText: e.target.value })}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "Enter" || e.key === "," || e.key === "،") {
              e.preventDefault();
              addTag();
            }
          }}
        />
      </div>
      <div className="md-mode" role="group" aria-label={t.markdown.mode}>
        {[false, true].map((mode) => (
          <button type="button" key={String(mode)} aria-pressed={reading === mode} onClick={() => setReading(mode)}>
            {mode ? t.markdown.read : t.markdown.write}
          </button>
        ))}
      </div>
      {reading ? (
        <MarkdownView text={draft.body} />
      ) : (
        <MarkdownField area={bodyRef} value={draft.body} autoFocus={!given} onChange={(body) => change({ body })} />
      )}
    </form>
  );
}
