// Pictures, sound, video and plain text, from bytes held in memory only.
import { useEffect, useState } from "react";
import { useApp } from "../../context";
import { errorText } from "../../i18n";
import type { LibraryEntry } from "../../types/library";
import { LoadingState } from "../states";
import { useBytes } from "./useBytes";

const MAX_TEXT_BYTES = 1024 * 1024;

export default function MediaViewer({ entry, id }: { entry: LibraryEntry; id: string }) {
  const { t } = useApp();
  const { data, error } = useBytes(id);
  const [url, setUrl] = useState<string | null>(null);
  const [unplayable, setUnplayable] = useState(false);
  const text = entry.format === "text";

  useEffect(() => {
    setUnplayable(false);
    if (!data || text) return;
    const made = URL.createObjectURL(new Blob([data], { type: entry.media_type }));
    setUrl(made);
    return () => {
      URL.revokeObjectURL(made);
      setUrl(null);
    };
  }, [data, text, entry.media_type]);

  if (error !== undefined) return <p className="notice warning" role="alert">{errorText(t, error)}</p>;
  if (!data) return <LoadingState />;
  if (unplayable) return <p className="notice warning" role="status">{t.library.cannotShow}</p>;
  if (text) {
    return (
      <>
        <pre className="text-view" dir="auto" tabIndex={0}>
          {new TextDecoder().decode(data.slice(0, MAX_TEXT_BYTES))}
        </pre>
        {data.byteLength > MAX_TEXT_BYTES && <p className="hint">{t.library.cut}</p>}
      </>
    );
  }
  if (!url) return <LoadingState />;
  const failed = () => setUnplayable(true);
  if (entry.format === "image") return <img className="media-view" src={url} alt={entry.name} onError={failed} />;
  if (entry.format === "audio") return <audio className="media-view" controls src={url} onError={failed} />;
  return <video className="media-view" controls src={url} onError={failed} />;
}
