import { RotateCcw } from "lucide-react";
import Button from "../components/Button";
import { useApp } from "../context";

/** The archive check did not answer. Offer only what cannot change anything. */
export default function StatusUnknown({ onRetry }: { onRetry: () => void }) {
  const { t } = useApp();
  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.backup.unknownTitle}</h1>
      </header>
      <p className="notice warning" role="alert">{t.backup.unknownText}</p>
      <Button variant="primary" icon={RotateCcw} onClick={onRetry}>{t.retry}</Button>
    </div>
  );
}
