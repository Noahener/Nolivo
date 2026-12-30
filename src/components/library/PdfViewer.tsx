// One page at a time, drawn by pdf.js. Scripts inside a document are never run.
import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import { GlobalWorkerOptions, type PDFDocumentProxy, getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";
import worker from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import { useEffect, useRef, useState } from "react";
import { useApp } from "../../context";
import { errorText } from "../../i18n";
import Button from "../Button";
import { LoadingState } from "../states";
import { useBytes } from "./useBytes";

GlobalWorkerOptions.workerSrc = worker;

const ZOOMS = [0.75, 1, 1.25, 1.5, 2, 3];

export default function PdfViewer({ id }: { id: string }) {
  const { t } = useApp();
  const { data, error } = useBytes(id);
  const [document, setDocument] = useState<PDFDocumentProxy | null>(null);
  const [broken, setBroken] = useState(false);
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState(1);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [sheet, setSheet] = useState<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);

  // The page is redrawn when the pane it sits in changes width.
  useEffect(() => {
    if (!sheet) return;
    const measure = () => setWidth(sheet.clientWidth);
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [sheet]);

  useEffect(() => {
    if (!data) return;
    setBroken(false);
    setPage(1);
    // pdf.js takes the buffer it is given, so it gets its own.
    const task = getDocument({ data: new Uint8Array(data.slice(0)) });
    let current = true;
    task.promise.then(
      (loaded) => current && setDocument(loaded),
      () => current && setBroken(true),
    );
    return () => {
      current = false;
      setDocument(null);
      void task.destroy();
    };
  }, [data]);

  useEffect(() => {
    if (!document || !width) return;
    let current = true;
    let drawing: { cancel: () => void } | undefined;
    void document.getPage(page).then((found) => {
      const element = canvas.current;
      if (!current || !element) return;
      // Fit the pane's width at 100%, and draw at the screen's density.
      const plain = found.getViewport({ scale: 1 });
      const viewport = found.getViewport({ scale: (width / plain.width) * zoom });
      const density = window.devicePixelRatio || 1;
      element.width = Math.floor(viewport.width * density);
      element.height = Math.floor(viewport.height * density);
      element.style.width = `${Math.floor(viewport.width)}px`;
      const task = found.render({ canvas: element, viewport, transform: [density, 0, 0, density, 0, 0] });
      drawing = task;
      task.promise.then(
        () => current && element.setAttribute("data-drawn", String(page)),
        // A cancelled drawing is replaced by the next one.
        (reason: Error) => current && reason.name !== "RenderingCancelledException" && setBroken(true),
      );
    }, () => current && setBroken(true));
    return () => {
      current = false;
      drawing?.cancel();
    };
  }, [document, page, zoom, width]);

  if (error !== undefined) return <p className="notice warning" role="alert">{errorText(t, error)}</p>;
  if (broken) return <p className="notice warning" role="alert">{t.library.cannotShow}</p>;
  if (!document) return <LoadingState />;
  const step = (by: number) => setZoom(ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.indexOf(zoom) + by))]);

  return (
    <div className="reader">
      <div className="saved-bar">
        <Button compact variant="quiet" icon={ChevronLeft} flipIcon label={t.library.previous} disabled={page <= 1} onClick={() => setPage(page - 1)} />
        <span className="page-count">
          {t.library.page}{" "}
          <input type="number" min={1} max={document.numPages} aria-label={t.library.page} value={page}
            onChange={(e) => {
              const next = Number(e.target.value);
              if (Number.isInteger(next) && next >= 1 && next <= document.numPages) setPage(next);
            }} />
          {" "}/ {document.numPages}
        </span>
        <Button compact variant="quiet" icon={ChevronRight} flipIcon label={t.library.next} disabled={page >= document.numPages} onClick={() => setPage(page + 1)} />
        <Button compact variant="quiet" icon={ZoomOut} label={t.library.zoomOut} disabled={zoom === ZOOMS[0]} onClick={() => step(-1)} />
        <Button compact variant="quiet" icon={ZoomIn} label={t.library.zoomIn} disabled={zoom === ZOOMS[ZOOMS.length - 1]} onClick={() => step(1)} />
      </div>
      {/* The document's own direction, whatever the interface language. */}
      <div className="pdf-sheet" dir="ltr" ref={setSheet}>
        <canvas ref={canvas} role="img" aria-label={`${t.library.page} ${page}`} />
      </div>
    </div>
  );
}
