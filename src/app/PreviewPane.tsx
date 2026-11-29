/**
 * PDF-Vorschau. Solange kein PDF gebaut wurde, zeigt sie wie die Java-Version ein leeres
 * A4-Blatt. Das Rendern mit pdf.js folgt mit der PDF-Migration in Phase D.
 */
export function PreviewPane() {
  return (
    <section aria-label="PDF-Vorschau" className="flex flex-1 items-start justify-center overflow-auto
      bg-bg p-6">
      <div
        aria-label="Leere Seite"
        className="aspect-[210/297] w-full max-w-[640px] rounded-[2px] bg-white shadow-panel
          ring-1 ring-black/5"
      />
    </section>
  );
}
