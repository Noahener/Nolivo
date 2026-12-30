import { Feather, Globe, X } from "lucide-react";
import type { SharedItem } from "../api/share";
import { useApp } from "../context";
import Button from "./Button";

interface Props {
  item: SharedItem;
  onSaveWeb: (url: string) => void;
  onCapture: (text: string) => void;
  onDismiss: () => void;
}

/** Calm intake banner when another app shares a link or note into Nolivo. */
export default function ShareBanner({ item, onSaveWeb, onCapture, onDismiss }: Props) {
  const { t } = useApp();
  const preview = item.url ?? item.text;
  return (
    <div className="notice share-banner" role="region" aria-label={t.share.title}>
      <div className="share-body">
        <strong>{t.share.title}</strong>
        <span className="share-preview" dir="auto">{preview}</span>
      </div>
      <div className="row-actions">
        {item.url && (
          <Button compact variant="primary" icon={Globe} onClick={() => onSaveWeb(item.url!)}>
            {t.share.saveWeb}
          </Button>
        )}
        <Button
          compact
          variant={item.url ? undefined : "primary"}
          icon={Feather}
          onClick={() => onCapture(item.text)}
        >
          {t.share.capture}
        </Button>
        <Button compact variant="quiet" icon={X} label={t.cancel} onClick={onDismiss} />
      </div>
    </div>
  );
}
