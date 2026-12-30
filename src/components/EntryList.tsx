import { useState } from "react";
import { useApp } from "../context";
import { locale } from "../i18n";
import { excerpt, heading, itemDate, parseDate } from "../lib/entry";
import type { Item } from "../types/item";
import Button from "./Button";

const PAGE = 100;

interface Props {
  items: Item[];
  activeId?: string | null;
  /** Adds month headings. Only for lists already in time order. */
  grouped?: boolean;
  /** Marks notes, where the list mixes them with journal entries. */
  badge?: boolean;
}

/** Entries strung on a thread, in the order given. */
export default function EntryList({ items, activeId, grouped, badge }: Props) {
  const { t, lang, open } = useApp();
  // Thousands of entries are drawn a page at a time.
  const [count, setCount] = useState(PAGE);
  const month = new Intl.DateTimeFormat(locale(lang), { month: "long", year: "numeric" });
  // Year-precision entries have no month to group under.
  const group = (item: Item) =>
    item.event_precision === "year" ? item.timeline_date.slice(0, 4) : item.timeline_date.slice(0, 7);
  const label = (item: Item) =>
    item.event_precision === "year"
      ? new Intl.DateTimeFormat(locale(lang), { year: "numeric" }).format(parseDate(item.timeline_date))
      : month.format(parseDate(item.timeline_date));
  const shown = items.slice(0, count);

  return (
    <>
      <ol className="thread">
        {shown.map((item, index) => (
          <li key={item.id}>
            {grouped && (index === 0 || group(shown[index - 1]) !== group(item)) && (
              <span className="group-label">{label(item)}</span>
            )}
            <button
              type="button"
              className="entry"
              aria-current={item.id === activeId ? "true" : undefined}
              onClick={() => open(item.id, item.item_type)}
            >
              <span className="entry-title" dir="auto">{heading(item, t)}</span>
              {badge && item.item_type !== "journal" && <span className="badge kind">{t.itemKinds[item.item_type]}</span>}
              <time dateTime={item.timeline_date}>{itemDate(item, lang)}</time>
              {excerpt(item) && <span className="entry-excerpt" dir="auto">{excerpt(item)}</span>}
              {item.tags.length > 0 && (
                <span className="entry-tags" dir="auto">
                  {item.tags.map((tag) => `#${tag}`).join("  ")}
                </span>
              )}
            </button>
          </li>
        ))}
      </ol>
      {items.length > count && (
        <Button className="more" onClick={() => setCount(count + PAGE)}>{t.showMore}</Button>
      )}
    </>
  );
}
