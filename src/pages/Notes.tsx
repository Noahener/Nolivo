import { NotebookPen, X } from "lucide-react";
import { useEffect, useState } from "react";
import { searchItems } from "../api/items";
import EntryList from "../components/EntryList";
import WritingDesk from "../components/WritingDesk";
import { useApp } from "../context";
import type { Item } from "../types/item";

/** Notes are organized by tag and found by words; dates do not order them. */
export default function Notes({ openId }: { openId: string | null }) {
  const { t, fail } = useApp();
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<string | null>(null);
  const [found, setFound] = useState<{ query: string; ids: string[] } | null>(null);

  useEffect(() => {
    let current = true;
    if (!query.trim()) return;
    const timer = setTimeout(() => {
      searchItems(query).then(
        (items) => current && setFound({ query, ids: items.map((i) => i.id) }),
        fail,
      );
    }, 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [query, fail]);

  const list = (notes: Item[]) => {
    const tags = [...new Set(notes.flatMap((i) => i.tags))].sort((a, b) => a.localeCompare(b));
    const chosen = tag && tags.includes(tag) ? tag : null;
    const matching = !query.trim()
      ? [...notes].sort((a, b) => b.modified_at - a.modified_at)
      : found?.query === query
        ? found.ids.flatMap((id) => notes.filter((n) => n.id === id))
        : [];
    const shown = chosen ? matching.filter((n) => n.tags.includes(chosen)) : matching;
    return (
      <>
        <input
          type="search"
          className="list-filter"
          dir="auto"
          aria-label={t.notes.filter}
          placeholder={t.notes.filter}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {tags.length > 0 && (
          <div className="tags filters" role="group" aria-label={t.notes.tagHelp}>
            {tags.map((name) => (
              <button type="button" key={name} className="tag" aria-pressed={chosen === name} onClick={() => setTag(chosen === name ? null : name)}>
                <bdi>#{name}</bdi>
                {chosen === name && <X size={12} aria-hidden />}
              </button>
            ))}
          </div>
        )}
        {shown.length === 0 && (!query.trim() || found?.query === query) && <p className="state small">{t.noResults}</p>}
        <EntryList key={`${query}|${chosen}`} items={shown} activeId={openId} />
      </>
    );
  };

  return (
    <WritingDesk
      kind="note"
      openId={openId}
      icon={NotebookPen}
      words={{
        title: t.nav.notes,
        newEntry: t.notes.new,
        empty: t.notes.empty,
        emptyHelp: t.notes.emptyHelp,
        choose: t.notes.choose,
        back: t.notes.back,
      }}
      list={list}
    />
  );
}
