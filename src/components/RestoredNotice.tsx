import { useApp } from "../context";
import type { Restored } from "../types/backup";

export default function RestoredNotice({ result }: { result: Restored }) {
  const { t } = useApp();
  return (
    <div className="notice success" role="status">
      <p>{t.backup.restored}</p>
      {result.previous && (
        <p>{t.backup.previousKept}<span className="path">{result.previous}</span></p>
      )}
    </div>
  );
}
