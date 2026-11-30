#!/bin/bash
# Erzeugt die PDF-Referenzen mit dem Compiler der Java-Version:
#   reference/ref/<fall>/pdf.txt     – Text des PDFs (pdftotext -layout), Seiten durch \f getrennt
#   reference/ref/<fall>/pdf-result.txt – "OK" bzw. "FEHLER" und die gemeldeten Fehler
# Aufruf aus reference/: java-harness/pdf-ref.sh /pfad/zu/TeXlinr-1.0.0.jar
set -e
jar=$1
here=$(cd "$(dirname "$0")" && pwd)
ref=$(cd "$here/.." && pwd)
work=$(mktemp -d)
javac -cp "$jar" -d "$work/classes" "$here/PdfRef.java"
for dir in "$ref"/ref/*/; do
  case=$(basename "$dir")
  [ -f "$dir/build/main.tex" ] || continue
  d="$work/$case"; mkdir -p "$d/img"
  # Wie im Rust-Test: rohes & und % in Bildunterschriften so, wie ein Nutzer sie schreiben müsste,
  # und ein festes Datum statt \today, damit der Text vergleichbar bleibt.
  sed -e 's/Rust \& Tauri/Rust \\\& Tauri/' -e 's/mit 50%}/mit 50\\%}/' -e 's/\\today/1. Januar 2026/' "$dir/build/main.tex" > "$d/main.tex"
  [ -f "$dir/build/references.bib" ] && cp "$dir/build/references.bib" "$d/"
  find "$ref/img" -maxdepth 1 -type f ! -name figures.properties -exec cp {} "$d/img/" \;
  java -cp "$jar:$work/classes" PdfRef "$d/main.tex" > "$dir/pdf-result.txt"
  if [ -f "$d/main.pdf" ] && head -1 "$dir/pdf-result.txt" | grep -q OK; then
    pdftotext -layout "$d/main.pdf" "$dir/pdf.txt"
  else
    rm -f "$dir/pdf.txt"
  fi
  echo "$case: $(head -1 "$dir/pdf-result.txt")"
done
rm -rf "$work"
