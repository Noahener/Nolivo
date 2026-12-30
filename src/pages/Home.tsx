import { ArrowRight, CalendarHeart, Check, Feather, History, PenLine } from "lucide-react";
import { useEffect, useState } from "react";
import { createItem, homeCards, recentItems } from "../api/items";
import Button from "../components/Button";
import EntryList from "../components/EntryList";
import { EmptyState, ErrorState, LoadingState } from "../components/states";
import SuggestionCard from "../components/SuggestionCard";
import { type View, useApp } from "../context";
import { locale } from "../i18n";
import { readQuick, whileSaving, writeQuick } from "../lib/draft";
import { useLoad } from "../lib/useLoad";
import type { HomeCards, Item } from "../types/item";

const loadRecent = () => recentItems(4);

export default function Home({ onView }: { onView: (view: View) => void }) {
  const { t, lang, fail, stamp } = useApp();
  const cards = useLoad<HomeCards>(homeCards, { on_this_day: [], related_from_past: [] });
  const entries = useLoad<Item[]>(loadRecent, []);
  const [text, setText] = useState(readQuick);
  const [busy, setBusy] = useState(false);
  const [kept, setKept] = useState(false);
  const reloadRecent = entries.reload;
  const reloadCards = cards.reload;
  useEffect(() => {
    if (!stamp) return;
    reloadRecent();
    reloadCards();
  }, [stamp, reloadRecent, reloadCards]);

  const write = (value: string) => {
    setText(value);
    setKept(false);
    writeQuick(value);
  };

  const keepText = async () => {
    if (busy || !text.trim()) return;
    setBusy(true);
    try {
      await createItem({ title: "", body: text, event_date: null, event_precision: null, tags: [] });
      // Only clear what was saved, not text typed in the meantime.
      if (readQuick() === text) write("");
      setKept(true);
      cards.reload();
      entries.reload();
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const keep = () => whileSaving(keepText());

  const now = new Date();
  const hour = now.getHours();
  const greeting = t.greeting[hour < 12 ? "morning" : hour < 18 ? "afternoon" : "evening"];
  const sections = [
    { title: t.onThisDay, icon: CalendarHeart, list: cards.data.on_this_day },
    { title: t.fromThePast, icon: History, list: cards.data.related_from_past },
  ].filter((s) => s.list.length > 0);

  return (
    <div className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">
            {new Intl.DateTimeFormat(locale(lang), { weekday: "long", day: "numeric", month: "long" }).format(now)}
          </p>
          <h1 className="display">{greeting}</h1>
          <p className="tagline">{t.tagline}</p>
        </div>
      </header>

      <form className="quick" onSubmit={(e) => { e.preventDefault(); void keep(); }}>
        <textarea
          dir="auto"
          rows={3}
          aria-label={t.quickPrompt}
          placeholder={t.quickPrompt}
          value={text}
          onChange={(e) => write(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
              e.preventDefault();
              void keep();
            }
          }}
        />
        <div className="quick-foot">
          <span className="hint" dir="ltr">{t.captureHint}</span>
          <span className="status-ok" role="status">
            {kept && (<><Check size={14} aria-hidden />{t.saved}</>)}
          </span>
          <Button type="submit" variant="primary" icon={Feather} busy={busy} disabled={!text.trim()}>{t.keep}</Button>
        </div>
      </form>

      {(cards.failed || entries.failed) && (
        <ErrorState onRetry={() => { cards.reload(); entries.reload(); }} />
      )}
      {!cards.loaded && !cards.failed && <LoadingState />}

      {sections.map(({ title, icon: Icon, list }) => (
        <section className="section" key={title}>
          <div className="section-header">
            <Icon size={16} aria-hidden />
            <h2>{title}</h2>
          </div>
          {list.map((s) => (
            <SuggestionCard key={s.item.id} suggestion={s} onHidden={cards.reload} />
          ))}
        </section>
      ))}

      {entries.data.length > 0 && (
        <section className="section">
          <div className="section-header">
            <PenLine size={16} aria-hidden />
            <h2>{t.recent}</h2>
            <Button variant="quiet" compact className="end accent" onClick={() => onView("journal")}>
              {t.viewJournal}
              <ArrowRight size={14} className="flip-rtl" aria-hidden />
            </Button>
          </div>
          <EntryList items={entries.data} badge />
        </section>
      )}

      {cards.loaded && entries.loaded && sections.length === 0 && (
        entries.data.length === 0 ? (
          <EmptyState icon={Feather} title={t.firstRun} />
        ) : (
          <p className="state small">{t.noCards}</p>
        )
      )}
    </div>
  );
}
