// The frame Journal and Notes share: a list on one side, one open entry on the
// other, with its files and links. What is listed, and how, belongs to each.
import { ArrowLeft, type LucideIcon, Plus, Undo2 } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { deleteItem, listItems, restoreItem, recordOpen } from "../api/items";
import { useApp } from "../context";
import { useLoad } from "../lib/useLoad";
import type { Item, ItemKind } from "../types/item";
import Attachments from "./Attachments";
import Button from "./Button";
import Connections from "./Connections";
import Editor from "./Editor";
import { EmptyState, ErrorState, LoadingState } from "./states";

export interface DeskWords {
  title: string;
  /** Absent where entries are not started by writing. */
  newEntry?: string;
  empty: string;
  emptyHelp: string;
  choose: string;
  back: string;
}

interface Props {
  kind: ItemKind;
  openId: string | null;
  icon: LucideIcon;
  words: DeskWords;
  /** Draws this area's list of its own entries. */
  list: (items: Item[]) => ReactNode;
  /** Shown above the list, such as a way to add something. */
  header?: ReactNode;
  /** Replaces the text editor for kinds that are not written. */
  detail?: (item: Item, actions: { saved: (item: Item) => void; remove: (item: Item) => void }) => ReactNode;
  /** Changes when the page added or altered an entry itself. */
  refresh?: number;
}

export default function WritingDesk({ kind, openId, icon, words, list, header, detail, refresh }: Props) {
  const { t, open, fail, stamp } = useApp();
  const entries = useLoad<Item[]>(listItems, []);
  const mine = entries.data.filter((i) => i.item_type === kind);
  const [trashed, setTrashed] = useState<string | null>(null);
  const item = mine.find((i) => i.id === openId) ?? null;

  const reload = entries.reload;
  useEffect(() => {
    if (stamp || refresh) reload();
  }, [stamp, refresh, reload]);

  // What is on screen now, which may differ from when a save started.
  const onScreen = useRef<string | null>(openId);
  useEffect(() => {
    onScreen.current = openId;
    return () => {
      onScreen.current = null;
    };
  }, [openId]);

  // One editor per opened entry. The first save of a new one keeps its editor.
  const [slot, setSlot] = useState({ id: openId, key: 0 });
  if (slot.id !== openId) setSlot({ id: openId, key: slot.key + 1 });

  // A new entry is only in the list after the reload; keep it shown until then.
  const [lastOpened, setLastOpened] = useState<Item | null>(null);
  if (item && item !== lastOpened) setLastOpened(item);
  const shown = item ?? (lastOpened?.id === openId ? lastOpened : null);
  const writing = openId === "new" || shown !== null;

  // Kept locally for "not seen lately"; failing to keep it is not worth a message.
  const seenId = shown?.id;
  useEffect(() => {
    if (seenId) void recordOpen(seenId)?.catch(() => {});
  }, [seenId]);

  const saved = (result: Item) => {
    entries.reload();
    if (onScreen.current !== "new") return;
    setLastOpened(result);
    setSlot((s) => ({ id: result.id, key: s.key }));
    open(result.id, kind);
  };

  const remove = async (target: Item) => {
    try {
      await deleteItem(target.id);
      setTrashed(target.id);
      setLastOpened(null);
      open(null, kind);
      entries.reload();
    } catch (error) {
      fail(error);
    }
  };

  const undo = async (id: string) => {
    try {
      await restoreItem(id);
      setTrashed(null);
      entries.reload();
      open(id, kind);
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className={writing ? "journal has-entry" : "journal"}>
      <div className="list-pane">
        <div className="toolbar">
          <h1>{words.title}</h1>
          {words.newEntry && (
            <Button variant="primary" icon={Plus} onClick={() => open("new", kind)}>{words.newEntry}</Button>
          )}
        </div>
        <div className="list-scroll">
          {header}
          {trashed && (
            <p className="notice" role="status">
              {t.movedToTrash}
              <Button variant="quiet" compact className="accent" icon={Undo2} onClick={() => undo(trashed)}>{t.undo}</Button>
            </p>
          )}
          {entries.failed && <ErrorState onRetry={entries.reload} />}
          {!entries.loaded && !entries.failed && <LoadingState />}
          {entries.loaded && mine.length === 0 && (
            <EmptyState icon={icon} title={words.empty}>
              <p>{words.emptyHelp}</p>
            </EmptyState>
          )}
          {mine.length > 0 && list(mine)}
        </div>
      </div>

      <div className="detail">
        {writing ? (
          <div className="entry-layout">
            <div className="entry-main">
              <Button variant="quiet" compact className="back" icon={ArrowLeft} flipIcon onClick={() => open(null, kind)}>
                {words.back}
              </Button>
              {detail ? (
                shown && detail(shown, { saved, remove })
              ) : (
                <Editor key={slot.key} kind={kind} item={openId === "new" ? null : shown} onSaved={saved} onDelete={remove} />
              )}
            </div>
            {shown && (
              <div className="context">
                <Attachments key={`a-${shown.id}`} itemId={shown.id} />
                <Connections key={`c-${shown.id}`} id={shown.id} savedAt={shown.modified_at} />
              </div>
            )}
          </div>
        ) : (
          // With no entries the list already says so; don't ask to choose one.
          mine.length > 0 && <EmptyState icon={icon} title={words.choose} />
        )}
      </div>
    </div>
  );
}
