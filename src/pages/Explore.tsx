import { BookOpen, Hash, Search, SearchX, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { listItems, searchItems } from "../api/items";
import Button from "../components/Button";
import EntryList from "../components/EntryList";
import { EmptyState, ErrorState, LoadingState } from "../components/states";
import { useApp } from "../context";
import { locale } from "../i18n";
import { useLoad } from "../lib/useLoad";
import { isCoarsePointer } from "../lib/usePhone";
import type { Item } from "../types/item";

interface Props {
  query: string;
  onQuery: (query: string) => void;
}

export default function Explore({ query, onQuery }: Props) {
  const { t, lang, fail, stamp } = useApp();
  const entries = useLoad<Item[]>(listItems, []);
  const reloadEntries = entries.reload;
  useEffect(() => { if (stamp) reloadEntries(); }, [stamp, reloadEntries]);
  const [tag, setTag] = useState<string | null>(null);
  const [found, setFound] = useState<{ query: string; items: Item[] } | null>(null);

  const tags = useMemo(
    () => [...new Set(entries.data.flatMap((i) => i.tags))].sort((a, b) => a.localeCompare(b)),
    [entries.data],
  );

  useEffect(() => {
    let current = true;
    if (!query.trim()) return;
    const timer = setTimeout(() => {
      searchItems(query).then((items) => current && setFound({ query, items }), fail);
    }, 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [query, fail]);

  const searching = query.trim() !== "";
  // With no query and no tag, the whole archive can be browsed.
  const base = searching ? (found?.query === query ? found.items : []) : entries.data;
  const results = tag ? base.filter((i) => i.tags.includes(tag)) : base;
  const settled = searching ? found?.query === query : entries.loaded;
  const browsing = !searching && !tag;
  const title = browsing ? t.browse : t.results;

  return (
    <div className="page">
      <header className="page-header">
        <h1>{t.nav.explore}</h1>
      </header>
      <div className="search-field">
        <Search size={16} aria-hidden />
        <input
          type="search"
          dir="auto"
          autoFocus={!isCoarsePointer()}
          aria-label={t.search}
          placeholder={t.search}
          value={query}
          onChange={(e) => onQuery(e.target.value)}
        />
        {query && <Button variant="quiet" compact icon={X} label={t.clearSearch} onClick={() => onQuery("")} />}
      </div>
      {tags.length > 0 && (
        <div className="tags filters" role="group" aria-label={t.tags}>
          <Hash size={14} aria-hidden />
          {tags.map((name) => (
            <button
              type="button"
              key={name}
              className="tag"
              aria-pressed={tag === name}
              onClick={() => setTag(tag === name ? null : name)}
            >
              <bdi>{name}</bdi>
              {tag === name && <X size={12} aria-hidden />}
            </button>
          ))}
        </div>
      )}
      {entries.failed && <ErrorState onRetry={entries.reload} />}
      {searching && !settled && <LoadingState label={t.searching} />}
      {!searching && !entries.loaded && !entries.failed && <LoadingState />}
      {settled && (
        <section className="section" aria-live="polite">
          {entries.data.length === 0 ? (
            <EmptyState icon={BookOpen} title={t.emptyTimeline}>
              <p>{t.emptyTimelineHelp}</p>
            </EmptyState>
          ) : (
            <>
              <div className="section-header">
                <h2>{title}</h2>
                <span className="count">{new Intl.NumberFormat(locale(lang)).format(results.length)}</span>
              </div>
              {results.length === 0 ? (
                <EmptyState icon={SearchX} title={t.noResults}>
                  <p>{t.noResultsHelp}</p>
                </EmptyState>
              ) : (
                // Search results are ranked, so month headings would mislead.
                <EntryList key={`${query}|${tag}`} items={results} grouped={!searching} badge />
              )}
            </>
          )}
        </section>
      )}
    </div>
  );
}
