// Write first, decide where it belongs, stay where you were. This is inside the
// app only; capturing from other applications is not implemented.
import { Feather, X } from "lucide-react";
import { useState } from "react";
import { createItem } from "../api/items";
import { useApp } from "../context";
import { errorText } from "../i18n";
import { readCapture, whileSaving, writeCapture } from "../lib/draft";
import { readPreference, storePreference } from "../lib/preferences";
import type { ItemKind } from "../types/item";
import Button from "./Button";
import Dialog from "./Dialog";

const KINDS: ItemKind[] = ["journal", "note"];

interface Props {
  initialText?: string | null;
  onClose: () => void;
  onSaved: (kind: ItemKind) => void;
}

export default function QuickCapture({ initialText, onClose, onSaved }: Props) {
  const { t } = useApp();
  const [text, setText] = useState(() => (initialText?.trim() ? initialText : readCapture()));
  const [kind, setKind] = useState<ItemKind>(() => readPreference("capture", KINDS, "journal"));
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<unknown>(null);

  const write = (value: string) => {
    setText(value);
    writeCapture(value);
  };

  const keep = async () => {
    if (busy || !text.trim()) return;
    setBusy(true);
    setProblem(null);
    try {
      await createItem({ title: "", body: text, event_date: null, event_precision: null, tags: [], item_type: kind });
      writeCapture("");
      storePreference("capture", kind);
      onSaved(kind);
    } catch (error) {
      setProblem(error);
      setBusy(false);
    }
  };

  return (
    <Dialog role="dialog" className="capture-dialog" labelledBy="capture-title" describedBy="capture-hint" onClose={onClose}>
      <form onSubmit={(e) => { e.preventDefault(); void whileSaving(keep()); }}>
        <h2 id="capture-title">{t.capture.open}</h2>
        <textarea
          data-autofocus
          dir="auto"
          rows={5}
          aria-label={t.capture.prompt}
          placeholder={t.capture.prompt}
          value={text}
          onChange={(e) => write(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
              e.preventDefault();
              void whileSaving(keep());
            }
          }}
        />
        <fieldset className="capture-kind">
          <legend>{t.capture.destination}</legend>
          {KINDS.map((k) => (
            <label key={k}>
              <input type="radio" name="capture-kind" checked={kind === k} onChange={() => setKind(k)} />
              {k === "note" ? t.nav.notes : t.nav.journal}
            </label>
          ))}
        </fieldset>
        {problem !== null && <p className="notice warning" role="alert">{errorText(t, problem)}</p>}
        <p className="hint" id="capture-hint">{t.capture.hint}</p>
        <div className="dialog-actions">
          <Button icon={X} onClick={onClose}>{t.cancel}</Button>
          <Button type="submit" variant="primary" icon={Feather} busy={busy} disabled={!text.trim()}>{t.capture.save}</Button>
        </div>
      </form>
    </Dialog>
  );
}
