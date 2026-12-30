import { Download, File, Paperclip, Plus, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import {
  addAttachments, listAttachments, previewAttachment, removeAttachment, saveAttachment,
} from "../api/transfer";
import { useApp } from "../context";
import { locale } from "../i18n";
import { useAction } from "../lib/useAction";
import { useLoad } from "../lib/useLoad";
import type { Attachment } from "../types/transfer";
import Button from "./Button";
import Dialog from "./Dialog";
import { ErrorState } from "./states";

function Preview({ file }: { file: Attachment }) {
  const [url, setUrl] = useState<string | null>(null);
  const { fail } = useApp();
  useEffect(() => {
    if (!file.media_type.startsWith("image/")) return;
    let current = true;
    void Promise.resolve(previewAttachment(file.id)).then((u) => current && setUrl(u ?? null), fail);
    return () => { current = false; };
  }, [file.id, file.media_type, fail]);
  return url ? <img className="preview" src={url} alt="" /> : <File size={16} aria-hidden />;
}

/** Files of one saved entry. */
export default function Attachments({ itemId }: { itemId: string }) {
  const { t, lang } = useApp();
  const files = useLoad<Attachment[]>(useCallback(() => listAttachments(itemId), [itemId]), []);
  const [removing, setRemoving] = useState<Attachment | null>(null);
  const [savedTo, setSavedTo] = useState<string | null>(null);
  const { busy, run } = useAction();
  const size = (bytes: number) => {
    const [value, unit] =
      bytes >= 1_048_576 ? [bytes / 1_048_576, "megabyte"] : [Math.max(1, bytes / 1024), "kilobyte"];
    return new Intl.NumberFormat(locale(lang), {
      style: "unit", unit, unitDisplay: "short", maximumFractionDigits: 1,
    }).format(value);
  };

  return (
    <section className="connections attachments">
      <h2><Paperclip size={16} aria-hidden />{t.files.title}</h2>
      {files.failed && <ErrorState onRetry={files.reload} />}
      {files.data.length > 0 && (
        <ul className="links">
          {files.data.map((file) => (
            <li key={file.id} className="file">
              <Preview file={file} />
              <span className="file-name"><bdi>{file.name}</bdi><span className="meta">{size(file.size)}</span></span>
              <Button variant="quiet" compact icon={Download} label={`${t.files.save}: ${file.name}`}
                onClick={() => run(async () => setSavedTo(await saveAttachment(file.id)))} />
              <Button variant="quiet" compact icon={X} label={`${t.files.remove}: ${file.name}`} onClick={() => setRemoving(file)} />
            </li>
          ))}
        </ul>
      )}
      <Button compact icon={Plus} busy={busy}
        onClick={() => run(async () => { await addAttachments(itemId).finally(files.reload); })}>
        {t.files.add}
      </Button>
      {savedTo && (
        <p className="notice warning" role="status">{t.files.saved}<span className="path">{savedTo}</span></p>
      )}
      {removing && (
        <Dialog className="confirm" labelledBy="remove-file" describedBy="remove-file-text" onClose={() => setRemoving(null)}>
          <h2 id="remove-file">{t.files.removeTitle}</h2>
          <p id="remove-file-text"><bdi>{removing.name}</bdi> — {t.files.removeText}</p>
          <div className="dialog-actions">
            <Button data-autofocus onClick={() => setRemoving(null)}>{t.cancel}</Button>
            <Button variant="destructive" onClick={() => {
              const { id } = removing;
              setRemoving(null);
              void run(async () => { await removeAttachment(id); files.reload(); });
            }}>{t.files.remove}</Button>
          </div>
        </Dialog>
      )}
    </section>
  );
}
