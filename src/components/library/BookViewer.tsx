// An EPUB, a chapter at a time. Each arrives cleaned and is shown sandboxed.
import { ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useState } from "react";
import { bookChapter, openBook } from "../../api/library";
import { useApp } from "../../context";
import { errorText } from "../../i18n";
import type { Book } from "../../types/library";
import Button from "../Button";
import { LoadingState } from "../states";

export default function BookViewer({ id }: { id: string }) {
  const { t } = useApp();
  const [book, setBook] = useState<Book | null>(null);
  const [index, setIndex] = useState(0);
  const [html, setHtml] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);

  useEffect(() => {
    let current = true;
    setBook(null);
    setIndex(0);
    setError(null);
    openBook(id).then(
      (found) => current && setBook(found),
      (problem) => current && setError(problem),
    );
    return () => {
      current = false;
    };
  }, [id]);

  useEffect(() => {
    let current = true;
    setHtml(null);
    setError(null);
    bookChapter(id, index).then(
      (found) => current && setHtml(found),
      (problem) => current && setError(problem),
    );
    return () => {
      current = false;
    };
  }, [id, index]);

  if (!book) {
    return error !== null ? <p className="notice warning" role="alert">{errorText(t, error)}</p> : <LoadingState />;
  }
  const name = (n: number) => book.chapters[n] || `${t.library.chapter} ${n + 1}`;

  return (
    <div className="reader">
      <div className="saved-bar">
        <Button compact variant="quiet" icon={ChevronLeft} flipIcon label={t.library.previous} disabled={index === 0} onClick={() => setIndex(index - 1)} />
        <select aria-label={t.library.chapter} value={index} onChange={(e) => setIndex(Number(e.target.value))}>
          {book.chapters.map((_, n) => <option key={n} value={n}>{name(n)}</option>)}
        </select>
        <Button compact variant="quiet" icon={ChevronRight} flipIcon label={t.library.next} disabled={index >= book.chapters.length - 1} onClick={() => setIndex(index + 1)} />
      </div>
      {error !== null && <p className="notice warning" role="alert">{errorText(t, error)}</p>}
      {html === null && error === null && <LoadingState />}
      {html !== null && <iframe className="book-frame" sandbox="" referrerPolicy="no-referrer" title={name(index)} srcDoc={html} />}
    </div>
  );
}
