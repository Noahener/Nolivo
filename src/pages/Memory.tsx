import { History, RotateCcw } from "lucide-react";
import { useEffect } from "react";
import { memoryPage, memoryTopics, undoSuggestion } from "../api/items";
import Button from "../components/Button";
import { EmptyState, ErrorState, LoadingState } from "../components/states";
import SuggestionCard from "../components/SuggestionCard";
import { useApp } from "../context";
import { formatDate, heading } from "../lib/entry";
import { useLoad } from "../lib/useLoad";
import type { Memory as MemoryData, Topics } from "../types/item";

/** Entries worth another look, topics, and what was kept out of suggestions. */
export default function Memory({ onSearch }: { onSearch: (term: string) => void }) {
  const { t, lang, open, fail, stamp } = useApp();
  const memory = useLoad<MemoryData>(memoryPage, { forgotten: [], hidden: [] });
  // Topics read many entries, so they are counted once per visit.
  const topics = useLoad<Topics>(memoryTopics, { tags: [], words: [] });
  const reload = memory.reload;
  useEffect(() => { if (stamp) reload(); }, [stamp, reload]);

  const groups = [
    { title: t.memory.tags, list: topics.data.tags, mark: "#" },
    { title: t.memory.words, list: topics.data.words, mark: "" },
  ].filter((g) => g.list.length > 0);
  const { forgotten, hidden } = memory.data;

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <h1 className="display">{t.memory.title}</h1>
          <p className="tagline">{t.memory.intro}</p>
        </div>
      </header>

      {(memory.failed || topics.failed) && (
        <ErrorState onRetry={() => { memory.reload(); topics.reload(); }} />
      )}
      {!memory.loaded && !memory.failed && <LoadingState />}

      {memory.loaded && (
        <section className="section">
          <div className="section-header">
            <History size={16} aria-hidden />
            <h2>{t.memory.forgotten}</h2>
          </div>
          {forgotten.length === 0 && <EmptyState icon={History} title={t.memory.forgottenEmpty} />}
          {forgotten.map((s) => (
            <SuggestionCard key={s.item.id} suggestion={s} onHidden={memory.reload} reviewable />
          ))}
        </section>
      )}

      {topics.loaded && (
        <section className="section">
          <div className="section-header">
            <h2>{t.memory.topics}</h2>
          </div>
          <p className="muted small">{groups.length ? t.memory.topicsHint : t.memory.topicsEmpty}</p>
          {groups.map((group) => (
            <div key={group.title} className="topic-group">
              <h3>{group.title}</h3>
              <ul className="topic-list">
                {group.list.map((topic) => (
                  <li key={topic.name}>
                    <button type="button" className="tag" onClick={() => onSearch(topic.name)}>
                      <bdi>{group.mark}{topic.name}</bdi>
                      <span className="muted">{topic.count}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </section>
      )}

      {hidden.length > 0 && (
        <section className="section">
          <div className="section-header">
            <h2>{t.memory.hidden}</h2>
            <span className="count">{hidden.length}</span>
          </div>
          {hidden.map(({ item, until }) => (
            <div className="hidden-row" key={item.id}>
              <Button variant="quiet" compact onClick={() => open(item.id, item.item_type)}>
                <span className="entry-title" dir="auto">{heading(item, t)}</span>
              </Button>
              <span className="muted small">
                {until ? `${t.memory.until} ${formatDate(until, "day", lang)}` : t.memory.always}
              </span>
              <Button variant="quiet" compact icon={RotateCcw} onClick={() => undoSuggestion(item.id).then(reload, fail)}>
                {t.memory.allow}
              </Button>
            </div>
          ))}
        </section>
      )}
    </div>
  );
}
