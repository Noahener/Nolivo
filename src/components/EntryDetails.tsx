// Title, tags and description of an entry whose content is not typed here.
import { Save, Trash2 } from "lucide-react";
import { useState } from "react";
import { updateItem } from "../api/items";
import { useApp } from "../context";
import { whileSaving } from "../lib/draft";
import { useAction } from "../lib/useAction";
import type { Item } from "../types/item";
import Button from "./Button";

interface Props {
  item: Item;
  /** The text of a saved page is the page's own, so it is not offered. */
  description?: string;
  onSaved: (item: Item) => void;
  onDelete: (item: Item) => void;
}

const splitTags = (text: string) => text.split(/[,،]/).map((t) => t.trim()).filter(Boolean);

export default function EntryDetails({ item, description, onSaved, onDelete }: Props) {
  const { t } = useApp();
  const action = useAction();
  const [title, setTitle] = useState(item.title);
  const [tags, setTags] = useState(item.tags.join(", "));
  const [body, setBody] = useState(item.body);
  const changed =
    title !== item.title || tags !== item.tags.join(", ") || (description !== undefined && body !== item.body);

  const save = () =>
    whileSaving(
      action.run(async () => {
        const result = await updateItem(item.id, {
          title,
          body: description === undefined ? item.body : body,
          event_date: null,
          event_precision: null,
          tags: splitTags(tags),
        });
        setTags(result.tags.join(", "));
        onSaved(result);
      }),
    );

  return (
    <form className="details" onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <input className="editor-title" dir="auto" aria-label={t.title} placeholder={t.title} value={title} onChange={(e) => setTitle(e.target.value)} />
      <input dir="auto" aria-label={t.tags} placeholder={t.web.tagsHint} value={tags} onChange={(e) => setTags(e.target.value)} />
      {description !== undefined && (
        <textarea dir="auto" rows={4} aria-label={description} placeholder={description} value={body} onChange={(e) => setBody(e.target.value)} />
      )}
      <div className="details-actions">
        <Button type="submit" variant="primary" compact icon={Save} disabled={!changed} busy={action.busy}>{t.save}</Button>
        <Button compact variant="quiet" icon={Trash2} onClick={() => onDelete(item)}>{t.delete}</Button>
      </div>
    </form>
  );
}
