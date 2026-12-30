import { Check, Clock, EyeOff, Link2, X } from "lucide-react";
import { dismissSuggestion, hideSuggestion, markReviewed, snoozeSuggestion } from "../api/items";
import { useApp } from "../context";
import { excerpt, heading, itemDate, reasonText } from "../lib/entry";
import type { Suggestion } from "../types/item";
import Button from "./Button";

interface Props {
  suggestion: Suggestion;
  onHidden: () => void;
  onLink?: () => void;
  /** Offers to mark the entry as gone over. */
  reviewable?: boolean;
}

/** A resurfaced entry: always says why, and can always be hidden. */
export default function SuggestionCard({ suggestion, onHidden, onLink, reviewable }: Props) {
  const { t, lang, open, fail, hid } = useApp();
  const { item, reasons } = suggestion;
  const hide = (command: (id: string) => Promise<void>) =>
    command(item.id).then(() => {
      hid(item.id);
      onHidden();
    }, fail);

  return (
    <article className="suggestion">
      <button type="button" className="entry" onClick={() => open(item.id, item.item_type)}>
        <span className="entry-title" dir="auto">{heading(item, t)}</span>
        <time dateTime={item.timeline_date}>{itemDate(item, lang)}</time>
        {excerpt(item) && <span className="entry-excerpt" dir="auto">{excerpt(item)}</span>}
      </button>
      <ul className="reasons">
        {reasons.map((reason) => (
          <li key={reason.type} className="badge"><bdi>{reasonText(reason, t, lang)}</bdi></li>
        ))}
      </ul>
      <div className="suggestion-actions">
        {onLink && <Button variant="quiet" compact className="accent" icon={Link2} onClick={onLink}>{t.link}</Button>}
        {reviewable && (
          <Button variant="quiet" compact icon={Check} onClick={() => markReviewed(item.id).then(onHidden, fail)}>{t.memory.reviewed}</Button>
        )}
        <Button variant="quiet" compact icon={Clock} onClick={() => hide(snoozeSuggestion)}>{t.snooze}</Button>
        <Button variant="quiet" compact icon={X} title={t.memory.notNowHint} onClick={() => hide(dismissSuggestion)}>{t.memory.notNow}</Button>
        <Button variant="quiet" compact icon={EyeOff} onClick={() => hide(hideSuggestion)}>{t.never}</Button>
      </div>
    </article>
  );
}
