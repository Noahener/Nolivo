import { Link2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { itemRelations, linkItems, relatedItems, searchItems, unlinkItems } from "../api/items";
import { useApp } from "../context";
import { heading, itemDate } from "../lib/entry";
import { useLoad } from "../lib/useLoad";
import type { Item, Relation, RelationKind, Suggestion } from "../types/item";
import Button from "./Button";
import { ErrorState } from "./states";
import SuggestionCard from "./SuggestionCard";

const KINDS: RelationKind[] = ["related", "continues", "inspired_by", "mentions"];

/** Links of one saved entry, and past entries that could be linked. */
export default function Connections({ id, savedAt }: { id: string; savedAt: number }) {
  const { t, lang, open, fail, stamp } = useApp();
  const relations = useLoad<Relation[]>(useCallback(() => itemRelations(id), [id]), []);
  const related = useLoad<Suggestion[]>(useCallback(() => relatedItems(id), [id]), []);
  const [kind, setKind] = useState<RelationKind>("related");
  const [query, setQuery] = useState("");
  const [matches, setMatches] = useState<Item[]>([]);

  const reloadRelations = relations.reload;
  const reloadRelated = related.reload;
  const reload = useCallback(() => {
    reloadRelations();
    reloadRelated();
  }, [reloadRelations, reloadRelated]);

  // A save can change tags and words, so suggestions are computed again.
  useEffect(reload, [savedAt, stamp, reload]);

  useEffect(() => {
    let current = true;
    if (!query.trim()) {
      setMatches([]);
      return;
    }
    searchItems(query).then(
      (found) => current && setMatches(found.filter((i) => i.id !== id).slice(0, 6)),
      fail,
    );
    return () => {
      current = false;
    };
  }, [query, id, fail]);

  const link = (target: string, as: RelationKind) =>
    linkItems(id, target, as).then(() => {
      setQuery("");
      reload();
    }, fail);

  return (
    <aside className="connections" aria-label={t.connections}>
      <h2><Link2 size={16} aria-hidden />{t.connections}</h2>
      {relations.failed && <ErrorState onRetry={relations.reload} />}
      {relations.loaded && relations.data.length === 0 && <p className="muted small">{t.noConnections}</p>}
      <ul className="links">
        {relations.data.map((r) => (
          <li key={r.id}>
            <span className="meta">{r.outgoing ? t.kinds[r.kind] : t.backKinds[r.kind]}</span>
            <Button variant="quiet" className="link-title" dir="auto" onClick={() => open(r.other.id, r.other.item_type)}>
              {heading(r.other, t)}
            </Button>
            <Button
              variant="quiet"
              compact
              icon={X}
              label={`${t.unlink}: ${heading(r.other, t)}`}
              onClick={() => unlinkItems(r.id).then(reload, fail)}
            />
          </li>
        ))}
      </ul>

      <h3>{t.linkTo}</h3>
      <div className="row">
        <select aria-label={t.relationType} value={kind} onChange={(e) => setKind(e.target.value as RelationKind)}>
          {KINDS.map((k) => <option key={k} value={k}>{t.kinds[k]}</option>)}
        </select>
        <input
          type="search"
          dir="auto"
          aria-label={t.searchToLink}
          placeholder={t.searchToLink}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </div>
      {query.trim() && (
        <ul className="matches">
          {matches.map((item) => (
            <li key={item.id}>
              <Button variant="quiet" onClick={() => link(item.id, kind)}>
                <bdi>{heading(item, t)}</bdi> <span className="meta">{itemDate(item, lang)}</span>
              </Button>
            </li>
          ))}
          {matches.length === 0 && <li className="muted">{t.noResults}</li>}
        </ul>
      )}

      {related.data.length > 0 && (
        <>
          <h3>{t.suggested}</h3>
          {related.data.map((s) => (
            <SuggestionCard
              key={s.item.id}
              suggestion={s}
              onHidden={related.reload}
              onLink={() => link(s.item.id, "related")}
            />
          ))}
        </>
      )}
    </aside>
  );
}
