import { BookOpen } from "lucide-react";
import { useState } from "react";
import EntryList from "../components/EntryList";
import WritingDesk from "../components/WritingDesk";
import { useApp } from "../context";
import type { Item } from "../types/item";

const year = (item: Item) => item.timeline_date.slice(0, 4);

/** Dated entries on a timeline. */
export default function Journal({ openId }: { openId: string | null }) {
  const { t } = useApp();
  const [only, setOnly] = useState("");

  const list = (items: Item[]) => {
    const years = [...new Set(items.map(year))];
    const chosen = years.includes(only) ? only : "";
    return (
      <>
        {years.length > 1 && (
          <select className="list-filter" aria-label={t.precision.year} value={chosen} onChange={(e) => setOnly(e.target.value)}>
            <option value="">{t.year_all}</option>
            {years.map((y) => <option key={y} value={y}>{y}</option>)}
          </select>
        )}
        <EntryList key={chosen} items={chosen ? items.filter((i) => year(i) === chosen) : items} activeId={openId} grouped />
      </>
    );
  };

  return (
    <WritingDesk
      kind="journal"
      openId={openId}
      icon={BookOpen}
      words={{
        title: t.nav.journal,
        newEntry: t.newEntry,
        empty: t.emptyTimeline,
        emptyHelp: t.emptyTimelineHelp,
        choose: t.chooseEntry,
        back: t.back,
      }}
      list={list}
    />
  );
}
