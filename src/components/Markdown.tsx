// Plain Markdown is what gets stored; this only helps write it and read it.
import { Bold, Code, Heading2, Italic, List, ListChecks, Quote, Redo2, Undo2, type LucideIcon } from "lucide-react";
import { type KeyboardEvent, type RefObject, useLayoutEffect, useRef, useState } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { useApp } from "../context";
import Button from "./Button";

// Nothing in an entry can navigate, load from the network or run.
const components: Components = {
  a: ({ children, href }) => <span className="md-link" title={href}>{children}</span>,
  img: ({ alt }) => <span className="md-link">{alt}</span>,
  p: ({ children }) => <p dir="auto">{children}</p>,
  h1: ({ children }) => <h2 dir="auto">{children}</h2>,
  h2: ({ children }) => <h3 dir="auto">{children}</h3>,
  h3: ({ children }) => <h4 dir="auto">{children}</h4>,
  ul: ({ children, className }) => <ul dir="auto" className={className}>{children}</ul>,
  ol: ({ children, start }) => <ol dir="auto" start={start}>{children}</ol>,
  li: ({ children, className }) => <li dir="auto" className={className}>{children}</li>,
  blockquote: ({ children }) => <blockquote dir="auto">{children}</blockquote>,
  th: ({ children }) => <th dir="auto">{children}</th>,
  td: ({ children }) => <td dir="auto">{children}</td>,
  pre: ({ children }) => <pre dir="ltr">{children}</pre>,
};

export function MarkdownView({ text }: { text: string }) {
  const { t } = useApp();
  if (!text.trim()) return <p className="markdown muted">{t.markdown.nothing}</p>;
  return (
    <div className="markdown">
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>{text}</ReactMarkdown>
    </div>
  );
}

export interface Edit {
  text: string;
  start: number;
  end: number;
}

/** Wraps the selection, or removes the wrapping if it is already there. */
export function wrap({ text, start, end }: Edit, mark: string): Edit {
  const [before, inside, after] = [text.slice(0, start), text.slice(start, end), text.slice(end)];
  const n = mark.length;
  if (before.endsWith(mark) && after.startsWith(mark)) {
    return { text: before.slice(0, -n) + inside + after.slice(n), start: start - n, end: end - n };
  }
  return { text: before + mark + inside + mark + after, start: start + n, end: end + n };
}

/** Puts a marker at the start of every selected line. */
export function prefix({ text, start, end }: Edit, mark: string): Edit {
  const from = text.lastIndexOf("\n", start - 1) + 1;
  const lines = text.slice(from, end).split("\n").map((line) => mark + line).join("\n");
  return {
    text: text.slice(0, from) + lines + text.slice(end),
    start: start + mark.length,
    end: from + lines.length,
  };
}

const ITEM = /^(\s*)([-*+]|\d+\.)( \[[ xX]\])? (.*)$/;

/** Enter inside a list starts the next item; on an empty item it ends the list. */
export function continueList({ text, start, end }: Edit): Edit | null {
  if (start !== end) return null;
  const from = text.lastIndexOf("\n", start - 1) + 1;
  const match = ITEM.exec(text.slice(from, start));
  if (!match) return null;
  const [, indent, marker, task, content] = match;
  if (!content.trim()) {
    return { text: text.slice(0, from) + text.slice(start), start: from, end: from };
  }
  const next = /\d/.test(marker) ? `${parseInt(marker, 10) + 1}.` : marker;
  const added = `\n${indent}${next}${task ? " [ ]" : ""} `;
  const at = start + added.length;
  return { text: text.slice(0, start) + added + text.slice(start), start: at, end: at };
}

interface Props {
  value: string;
  onChange: (value: string) => void;
  area: RefObject<HTMLTextAreaElement | null>;
  autoFocus?: boolean;
}

const MAX_UNDO = 100;

export function MarkdownField({ value, onChange, area, autoFocus }: Props) {
  const { t } = useApp();
  const selection = useRef<[number, number] | null>(null);
  const [past, setPast] = useState<string[]>([]);
  const [future, setFuture] = useState<string[]>([]);

  const record = (next: string) => {
    if (next === value) return;
    setPast((history) => [...history.slice(-(MAX_UNDO - 1)), value]);
    setFuture([]);
    onChange(next);
  };

  const undo = () => {
    if (past.length === 0) return;
    const prev = past[past.length - 1];
    setPast((h) => h.slice(0, -1));
    setFuture((h) => [value, ...h.slice(0, MAX_UNDO - 1)]);
    onChange(prev);
    area.current?.focus();
  };

  const redo = () => {
    if (future.length === 0) return;
    const next = future[0];
    setFuture((h) => h.slice(1));
    setPast((h) => [...h.slice(-(MAX_UNDO - 1)), value]);
    onChange(next);
    area.current?.focus();
  };

  // Grow with the content, and keep the caret where an edit put it.
  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
    if (selection.current) {
      el.setSelectionRange(...selection.current);
      selection.current = null;
    }
  }, [value, area]);

  const apply = (change: (edit: Edit) => Edit | null): boolean => {
    const el = area.current;
    if (!el) return false;
    const next = change({ text: value, start: el.selectionStart, end: el.selectionEnd });
    if (!next) return false;
    selection.current = [next.start, next.end];
    record(next.text);
    el.focus();
    return true;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const command = e.ctrlKey || e.metaKey;
    if (command && e.code === "KeyB") apply((x) => wrap(x, "**"));
    else if (command && e.code === "KeyI") apply((x) => wrap(x, "_"));
    else if (command && e.code === "KeyZ" && e.shiftKey) redo();
    else if (command && e.code === "KeyZ") undo();
    else if (e.key === "Enter" && !command && !e.shiftKey) {
      if (!apply(continueList)) return;
    } else return;
    e.preventDefault();
  };

  const tools: [string, LucideIcon, (edit: Edit) => Edit][] = [
    [t.markdown.heading, Heading2, (x) => prefix(x, "## ")],
    [t.markdown.bold, Bold, (x) => wrap(x, "**")],
    [t.markdown.italic, Italic, (x) => wrap(x, "_")],
    [t.markdown.list, List, (x) => prefix(x, "- ")],
    [t.markdown.task, ListChecks, (x) => prefix(x, "- [ ] ")],
    [t.markdown.quote, Quote, (x) => prefix(x, "> ")],
    [t.markdown.code, Code, (x) => wrap(x, "`")],
  ];

  return (
    <>
      <div className="md-tools" role="group" aria-label={t.markdown.toolbar}>
        <Button variant="quiet" compact icon={Undo2} label={t.markdown.undo} disabled={past.length === 0} onClick={undo} />
        <Button variant="quiet" compact icon={Redo2} label={t.markdown.redo} disabled={future.length === 0} onClick={redo} />
        {tools.map(([label, Icon, change]) => (
          <Button key={label} variant="quiet" compact icon={Icon} label={label} onClick={() => apply(change)} />
        ))}
      </div>
      <textarea
        ref={area}
        className="editor-body"
        dir="auto"
        rows={8}
        autoFocus={autoFocus}
        aria-label={t.body}
        placeholder={t.body}
        value={value}
        onChange={(e) => record(e.target.value)}
        onKeyDown={onKeyDown}
      />
    </>
  );
}
