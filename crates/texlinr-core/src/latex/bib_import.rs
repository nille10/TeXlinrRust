//! Import einer `.bib`-Datei in die Quellen des Projekts (Gegenstück zu [`super::bibtex`]).
//!
//! Der Import prüft zuerst die ganze Datei und ändert danach nur, was sicher passt:
//!
//! * Jeder Eintrag wird für sich gelesen. Ein Syntaxfehler (fehlendes Komma, fehlendes `=`,
//!   nicht geschlossene Klammer oder Anführungszeichen, unbekannte `@string`-Abkürzung, doppeltes
//!   Feld, ungültiger Zitierschlüssel) macht nur diesen Eintrag ungültig; die anderen werden
//!   weiter gelesen.
//! * Gültige Einträge werden **angehängt**. Ein Schlüssel, den das Projekt schon hat (Groß- und
//!   Kleinschreibung egal, wie überall in TeXlinr), wird übersprungen; vorhandene Quellen werden
//!   nie geändert. Kommt ein Schlüssel in der Datei mehrfach vor, gilt der erste.
//! * Alles, was übersprungen, verworfen oder angepasst wurde, steht im [`BibImport`]-Bericht.
//!
//! BibTeX-Schreibweisen werden in normalen Text übersetzt, weil TeXlinr die Felder beim Export
//! selbst wieder maskiert: `{\"o}` → ö, `{\L}` → Ł, `\ss` → ß, `\&` → &, `--` → –, `\url{…}` →
//! die Adresse. Klammern, die Groß-/Kleinschreibung schützen (`{CTAN}`, `{\TeX}`), bleiben
//! erhalten. Kommentare (`%` außerhalb von Feldwerten, `@comment`), `@string`-Abkürzungen,
//! Verkettung mit `#`, Monatsnamen und Werte über mehrere Zeilen werden verstanden.

use std::collections::HashMap;

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::java;
use crate::model::{SourceEntry, SourceField, SourceType};

/// Ein Hinweis zu einem Eintrag der Datei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportIssue {
    /// Zitierschlüssel, soweit er sich lesen ließ (sonst leer).
    pub key: String,
    /// Zeile in der Datei (ab 1).
    pub line: usize,
    pub message: String,
}

/// Ergebnis von [`import`]: was hinzukommt und was nicht.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibImport {
    /// Neue Quellen in der Reihenfolge der Datei.
    pub added: Vec<SourceEntry>,
    /// Gültige Einträge, deren Schlüssel es schon gibt.
    pub skipped: Vec<ImportIssue>,
    /// Einträge mit Fehlern; sie werden nicht übernommen.
    pub invalid: Vec<ImportIssue>,
    /// Hinweise zu übernommenen Einträgen (nicht übernommene Felder, fehlende Pflichtfelder …).
    pub notes: Vec<ImportIssue>,
    /// Hinweise zur ganzen Datei (z. B. Zeichenkodierung).
    pub file_notes: Vec<String>,
}

/// Die Datei ist gar keine (lesbare) `.bib`-Datei.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BibFileError(pub String);

/// Bytes einer Datei als Text: UTF-8 (mit oder ohne BOM), sonst Windows-1252/Latin-1.
/// Der zweite Wert ist ein Hinweis, wenn nicht UTF-8 gelesen wurde.
pub fn decode(bytes: &[u8]) -> Result<(String, Option<String>), BibFileError> {
    if bytes.contains(&0) {
        return Err(BibFileError(
            "Die Datei ist keine Textdatei und damit keine gültige .bib-Datei.".into(),
        ));
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok((s.to_string(), None)),
        Err(_) => Ok((
            bytes.iter().map(|&b| cp1252(b)).collect(),
            Some(
                "Die Datei ist nicht UTF-8-kodiert und wurde als Windows-1252 (Latin-1) gelesen. \
                 Bitte Umlaute in den übernommenen Quellen prüfen."
                    .into(),
            ),
        )),
    }
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// Liest `text` und bestimmt, welche Einträge zu `existing` hinzukommen. `existing` wird nicht
/// verändert; [`append`] hängt das Ergebnis an.
///
/// Fehler nur, wenn die Datei gar keine Literatureinträge enthält.
pub fn import(text: &str, existing: &[SourceEntry]) -> Result<BibImport, BibFileError> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let parsed = Parser::new(&text).parse();

    if parsed.entries.is_empty() && parsed.errors.is_empty() {
        return Err(BibFileError(
            "Die Datei enthält keine BibTeX-Einträge (Zeilen wie „@book{schluessel, …}“).".into(),
        ));
    }

    let mut report = BibImport {
        invalid: parsed.errors,
        ..Default::default()
    };
    let mut taken: HashMap<String, Taken> = existing
        .iter()
        .filter(|e| !e.key.is_empty())
        .map(|e| (e.key.to_lowercase(), Taken::Project))
        .collect();

    for raw in parsed.entries {
        let converted = match convert(&raw) {
            Ok(c) => c,
            Err(message) => {
                report.invalid.push(ImportIssue {
                    key: raw.key.clone(),
                    line: raw.line,
                    message,
                });
                continue;
            }
        };
        let lower = raw.key.to_lowercase();
        match taken.get(&lower) {
            Some(Taken::Project) => {
                report.skipped.push(ImportIssue {
                    key: raw.key.clone(),
                    line: raw.line,
                    message: "Schlüssel ist im Projekt schon vergeben; die vorhandene Quelle \
                              bleibt unverändert."
                        .into(),
                });
                continue;
            }
            Some(Taken::File(first)) => {
                report.skipped.push(ImportIssue {
                    key: raw.key.clone(),
                    line: raw.line,
                    message: format!(
                        "Schlüssel kommt in der Datei schon in Zeile {first} vor; nur der erste \
                         Eintrag wird übernommen."
                    ),
                });
                continue;
            }
            None => {}
        }
        taken.insert(lower, Taken::File(raw.line));
        for message in converted.notes {
            report.notes.push(ImportIssue {
                key: raw.key.clone(),
                line: raw.line,
                message,
            });
        }
        report.added.push(converted.entry);
    }

    // Auch wenn alle Einträge fehlerhaft sind: ein Bericht, damit der Nutzer die Fehler sieht.
    Ok(report)
}

/// Hängt die neuen Quellen an (Schlüssel wurden in [`import`] schon gegen `entries` geprüft).
/// Liefert den Index der ersten neuen Quelle.
pub fn append(entries: &mut Vec<SourceEntry>, import: BibImport) -> Option<usize> {
    let first = entries.len();
    let mut added = false;
    for entry in import.added {
        if crate::sources_ops::is_key_taken(entries, &entry.key, None) {
            continue; // Schutz, falls sich die Liste inzwischen geändert hat
        }
        entries.push(entry);
        added = true;
    }
    added.then_some(first)
}

enum Taken {
    Project,
    File(usize),
}

// ── Lesen der Syntax ────────────────────────────────────────────────────────

/// Ein syntaktisch gelesener Eintrag; Feldwerte noch in LaTeX-Schreibweise.
#[derive(Debug)]
struct RawEntry {
    kind: String,
    key: String,
    line: usize,
    /// Feldname (klein) → (Wert, Zeile).
    fields: Vec<(String, String, usize)>,
}

struct Parsed {
    entries: Vec<RawEntry>,
    errors: Vec<ImportIssue>,
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    newlines: Vec<usize>,
    strings: HashMap<String, String>,
}

struct SyntaxError {
    pos: usize,
    message: String,
}

impl Parser {
    fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let newlines = chars
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == '\n')
            .map(|(i, _)| i)
            .collect();
        let strings = MONTHS
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Parser {
            chars,
            pos: 0,
            newlines,
            strings,
        }
    }

    fn line(&self, pos: usize) -> usize {
        self.newlines.partition_point(|&n| n < pos) + 1
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn err<T>(&self, pos: usize, message: impl Into<String>) -> Result<T, SyntaxError> {
        Err(SyntaxError {
            pos,
            message: message.into(),
        })
    }

    fn parse(mut self) -> Parsed {
        let mut entries = Vec::new();
        let mut errors = Vec::new();
        while self.pos < self.chars.len() {
            match self.chars[self.pos] {
                '@' => {
                    let start = self.pos;
                    let mut key = String::new();
                    match self.item(&mut key) {
                        Ok(Some(entry)) => entries.push(entry),
                        Ok(None) => {}
                        Err(e) => {
                            errors.push(ImportIssue {
                                key: key.clone(),
                                line: self.line(e.pos),
                                message: e.message,
                            });
                            self.pos = self.next_item_after(start);
                        }
                    }
                }
                // Kommentarzeile außerhalb der Einträge (auch mit „@“ darin).
                '%' => self.skip_line(),
                _ => self.pos += 1,
            }
        }
        Parsed { entries, errors }
    }

    fn skip_line(&mut self) {
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == '\n' {
                break;
            }
        }
    }

    /// Anfang der nächsten Zeile nach `start`, die mit `@` beginnt (Wiederaufsetzen nach Fehler).
    fn next_item_after(&self, start: usize) -> usize {
        let mut i = start + 1;
        while i < self.chars.len() {
            if self.chars[i] == '\n' {
                if let Some(at) = self.item_start_at(i + 1) {
                    return at;
                }
            }
            i += 1;
        }
        self.chars.len()
    }

    /// Beginnt an `pos` (nach Leerraum) ein Eintrag `@art{` bzw. `@art(`? Liefert die Stelle des `@`.
    fn item_start_at(&self, mut pos: usize) -> Option<usize> {
        while pos < self.chars.len() && matches!(self.chars[pos], ' ' | '\t') {
            pos += 1;
        }
        if self.chars.get(pos) != Some(&'@') {
            return None;
        }
        let at = pos;
        pos += 1;
        let name_start = pos;
        while pos < self.chars.len() && self.chars[pos].is_ascii_alphabetic() {
            pos += 1;
        }
        if pos == name_start {
            return None;
        }
        while pos < self.chars.len() && matches!(self.chars[pos], ' ' | '\t') {
            pos += 1;
        }
        matches!(self.chars.get(pos), Some('{') | Some('(')).then_some(at)
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Leerraum und `%`-Kommentare zwischen Feldern.
    fn skip_space_and_comments(&mut self) {
        loop {
            self.skip_space();
            if self.peek() == Some('%') {
                self.skip_line();
            } else {
                break;
            }
        }
    }

    fn ident(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '+' | '/' | '\'') {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.chars[start..self.pos].iter().collect()
    }

    /// Ein `@…`-Element. `Ok(None)` für `@comment`, `@preamble` und `@string`.
    fn item(&mut self, key_out: &mut String) -> Result<Option<RawEntry>, SyntaxError> {
        let at = self.pos;
        self.pos += 1;
        self.skip_space();
        let kind_pos = self.pos;
        let kind = self.ident().to_lowercase();
        if kind.is_empty() {
            return self.err(
                kind_pos,
                "Nach „@“ fehlt die Art des Eintrags (z. B. @book).",
            );
        }
        self.skip_space();
        let close = match self.peek() {
            Some('{') => '}',
            Some('(') => ')',
            _ if kind == "comment" => return Ok(None), // „@comment“ ohne Klammern: nur das Wort
            other => {
                return self.err(
                    self.pos,
                    format!(
                        "Nach „@{kind}“ fehlt die öffnende Klammer „{{“{}.",
                        found(other)
                    ),
                )
            }
        };
        let open_pos = self.pos;
        self.pos += 1;

        match kind.as_str() {
            "comment" => {
                self.balanced(open_pos, close)?;
                Ok(None)
            }
            "preamble" => {
                self.balanced(open_pos, close)?;
                Ok(None)
            }
            "string" => {
                self.skip_space_and_comments();
                let name_pos = self.pos;
                let name = self.ident().to_lowercase();
                if name.is_empty() {
                    return self.err(name_pos, "@string ohne Namen.");
                }
                self.skip_space_and_comments();
                if self.peek() != Some('=') {
                    return self.err(self.pos, format!("Nach „@string{{{name}“ fehlt „=“."));
                }
                self.pos += 1;
                let value = self.value(&name)?;
                self.skip_space_and_comments();
                if self.peek() != Some(close) {
                    return self.err(
                        self.pos,
                        format!("@string „{name}“ ist nicht mit „{close}“ abgeschlossen."),
                    );
                }
                self.pos += 1;
                self.strings.insert(name, value);
                Ok(None)
            }
            _ => match self.entry(kind, at, close) {
                Ok(e) => Ok(Some(e)),
                Err((e, key)) => {
                    *key_out = key;
                    Err(e)
                }
            },
        }
    }

    fn entry(
        &mut self,
        kind: String,
        at: usize,
        close: char,
    ) -> Result<RawEntry, (SyntaxError, String)> {
        self.skip_space();
        let key_pos = self.pos;
        let key_start = self.pos;
        while let Some(c) = self.peek() {
            if c == ','
                || c == close
                || c.is_whitespace()
                || matches!(c, '{' | '}' | '(' | ')' | '"' | '=' | '#' | '%')
            {
                break;
            }
            self.pos += 1;
        }
        let key: String = self.chars[key_start..self.pos].iter().collect();
        let key_end = self.pos;
        let fail = |_: &Self, pos: usize, message: String, key: &str| {
            (SyntaxError { pos, message }, key.to_string())
        };
        if key.is_empty() {
            return Err(fail(
                self,
                key_pos,
                format!("@{kind}-Eintrag ohne Zitierschlüssel."),
                "",
            ));
        }
        self.skip_space_and_comments();
        match self.peek() {
            Some(',') => self.pos += 1,
            Some(c) if c == close => {}
            Some('=') => {
                return Err(fail(
                    self,
                    key_pos,
                    format!("@{kind}-Eintrag ohne Zitierschlüssel („{key}“ ist ein Feldname)."),
                    "",
                ))
            }
            Some(c @ ('{' | '}' | '(' | ')' | '"' | '#' | '%'))
                if self.pos == key_start + key.chars().count() =>
            {
                return Err(fail(
                    self,
                    self.pos,
                    format!(
                        "Zitierschlüssel „{key}…“ enthält „{c}“; Schlüssel dürfen keine Klammern, \
                         Anführungszeichen, # oder % enthalten."
                    ),
                    &key,
                ))
            }
            other => {
                return Err(fail(
                    self,
                    key_end,
                    format!(
                        "Nach dem Schlüssel „{key}“ fehlt ein Komma{}.",
                        found(other)
                    ),
                    &key,
                ))
            }
        }

        let mut fields: Vec<(String, String, usize)> = Vec::new();
        loop {
            self.skip_space_and_comments();
            match self.peek() {
                None => {
                    return Err(fail(
                        self,
                        at,
                        format!("Eintrag „{key}“ ist nicht mit „{close}“ abgeschlossen."),
                        &key,
                    ))
                }
                Some(c) if c == close => {
                    self.pos += 1;
                    break;
                }
                _ => {}
            }
            let name_pos = self.pos;
            let name = self.ident().to_lowercase();
            if name.is_empty() {
                let msg = if self.item_start_at(name_pos).is_some() {
                    format!(
                        "Eintrag „{key}“ ist nicht mit „{close}“ abgeschlossen, bevor der nächste \
                         Eintrag beginnt."
                    )
                } else {
                    format!("Feldname erwartet{}.", found(self.peek()))
                };
                return Err(fail(self, name_pos, msg, &key));
            }
            self.skip_space_and_comments();
            if self.peek() != Some('=') {
                return Err(fail(
                    self,
                    self.pos,
                    format!("Nach dem Feld „{name}“ fehlt „=“{}.", found(self.peek())),
                    &key,
                ));
            }
            self.pos += 1;
            let value = self.value(&name).map_err(|e| (e, key.clone()))?;
            let value_end = self.pos;
            if let Some((_, _, first)) = fields.iter().find(|(n, _, _)| *n == name) {
                return Err(fail(
                    self,
                    name_pos,
                    format!("Feld „{name}“ steht doppelt im Eintrag (zuerst in Zeile {first})."),
                    &key,
                ));
            }
            fields.push((name.clone(), value, self.line(name_pos)));
            self.skip_space_and_comments();
            match self.peek() {
                Some(',') => self.pos += 1,
                Some(c) if c == close => {}
                None => {
                    return Err(fail(
                        self,
                        at,
                        format!("Eintrag „{key}“ ist nicht mit „{close}“ abgeschlossen."),
                        &key,
                    ))
                }
                Some('@') if self.item_start_at(self.pos).is_some() => {
                    return Err(fail(
                        self,
                        name_pos,
                        format!(
                            "Eintrag „{key}“ ist nicht mit „{close}“ abgeschlossen, bevor der \
                             nächste Eintrag beginnt (Zeile {}). Vermutlich ist im Feld „{name}“ \
                             eine Klammer nicht geschlossen.",
                            self.line(self.pos)
                        ),
                        &key,
                    ))
                }
                other => {
                    return Err(fail(
                        self,
                        value_end,
                        format!("Nach dem Feld „{name}“ fehlt ein Komma{}.", found(other)),
                        &key,
                    ))
                }
            }
        }
        Ok(RawEntry {
            kind,
            key,
            line: self.line(at),
            fields,
        })
    }

    /// Überspringt bis zur passenden schließenden Klammer (für `@comment`, `@preamble`).
    fn balanced(&mut self, open_pos: usize, close: char) -> Result<(), SyntaxError> {
        let open = self.chars[open_pos];
        let mut depth = 1;
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == open || (close == '}' && c == '{') {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            } else if close == '}' && c == '}' {
                depth -= 1;
            }
        }
        self.err(
            open_pos,
            format!("Klammer „{open}“ wird nicht geschlossen."),
        )
    }

    /// Ein Feldwert: Teile in `{…}`, `"…"`, Zahlen oder Abkürzungen, verbunden mit `#`.
    fn value(&mut self, field: &str) -> Result<String, SyntaxError> {
        let mut out = String::new();
        loop {
            self.skip_space_and_comments();
            let start = self.pos;
            match self.peek() {
                Some('{') => {
                    self.pos += 1;
                    out.push_str(&self.delimited(start, field, None)?);
                }
                Some('"') => {
                    self.pos += 1;
                    out.push_str(&self.delimited(start, field, Some('"'))?);
                }
                Some(c) if c.is_ascii_digit() => {
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        self.pos += 1;
                    }
                    out.extend(&self.chars[start..self.pos]);
                }
                Some(c) if c.is_alphabetic() => {
                    let name = self.ident().to_lowercase();
                    match self.strings.get(&name) {
                        Some(v) => out.push_str(v),
                        None => {
                            return self.err(
                                start,
                                format!(
                                    "Feld „{field}“: „{name}“ ist keine bekannte Abkürzung \
                                     (@string). Fehlen Klammern um den Wert?"
                                ),
                            )
                        }
                    }
                }
                other => {
                    return self.err(
                        start,
                        format!("Feld „{field}“ hat keinen Wert{}.", found(other)),
                    )
                }
            }
            self.skip_space_and_comments();
            if self.peek() == Some('#') {
                self.pos += 1;
            } else {
                return Ok(out);
            }
        }
    }

    /// Inhalt bis zur passenden `}` bzw. bis zum `"` auf oberster Ebene.
    fn delimited(
        &mut self,
        start: usize,
        field: &str,
        quote: Option<char>,
    ) -> Result<String, SyntaxError> {
        let mut depth = 0usize;
        let content_start = self.pos;
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    // `\{`, `\}` und `\"` zählen nicht als Klammer bzw. Ende.
                    self.pos += 2;
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    if depth == 0 {
                        if quote.is_none() {
                            let s = self.chars[content_start..self.pos].iter().collect();
                            self.pos += 1;
                            return Ok(s);
                        }
                        return self.err(
                            self.pos,
                            format!("Feld „{field}“: „}}“ ohne passende „{{“."),
                        );
                    }
                    depth -= 1;
                }
                '"' if quote.is_some() && depth == 0 => {
                    let s = self.chars[content_start..self.pos].iter().collect();
                    self.pos += 1;
                    return Ok(s);
                }
                '\n' => {
                    if let Some(next) = self.item_start_at(self.pos + 1) {
                        let what = if quote.is_some() {
                            "Anführungszeichen"
                        } else {
                            "Klammer"
                        };
                        return self.err(
                            start,
                            format!(
                                "Feld „{field}“: {what} wird nicht geschlossen (der nächste \
                                 Eintrag beginnt in Zeile {}).",
                                self.line(next)
                            ),
                        );
                    }
                }
                _ => {}
            }
            self.pos += 1;
        }
        let what = if quote.is_some() {
            "Anführungszeichen"
        } else {
            "Klammer"
        };
        self.err(
            start,
            format!("Feld „{field}“: {what} wird nicht geschlossen."),
        )
    }
}

fn found(c: Option<char>) -> String {
    match c {
        None => " (Dateiende)".into(),
        Some('\n') => " (Zeilenende)".into(),
        Some(c) => format!(", gefunden: „{c}“"),
    }
}

const MONTHS: [(&str, &str); 12] = [
    ("jan", "1"),
    ("feb", "2"),
    ("mar", "3"),
    ("apr", "4"),
    ("may", "5"),
    ("jun", "6"),
    ("jul", "7"),
    ("aug", "8"),
    ("sep", "9"),
    ("oct", "10"),
    ("nov", "11"),
    ("dec", "12"),
];

// ── Übernahme in TeXlinr-Quellen ────────────────────────────────────────────

struct Converted {
    entry: SourceEntry,
    notes: Vec<String>,
}

/// Felder, die TeXlinr nicht kennt und die typischerweise nur Verwaltungsangaben sind; sie
/// werden ohne Hinweis weggelassen.
const SILENT: [&str; 12] = [
    "abstract",
    "keywords",
    "file",
    "owner",
    "timestamp",
    "langid",
    "language",
    "groups",
    "ranking",
    "readstatus",
    "comment",
    "annote",
];

fn source_type(kind: &str) -> Option<SourceType> {
    Some(match kind {
        "book" | "mvbook" => SourceType::Book,
        "inbook" | "incollection" | "bookinbook" | "suppbook" => SourceType::Chapter,
        "article" | "periodical" | "suppperiodical" => SourceType::Article,
        "inproceedings" | "conference" => SourceType::Conference,
        "online" | "electronic" | "www" | "webpage" => SourceType::Website,
        "software" | "manual" => SourceType::Software,
        "phdthesis" | "mastersthesis" | "thesis" | "bachelorthesis" => SourceType::Thesis,
        "techreport" | "report" => SourceType::Report,
        "misc" | "booklet" | "unpublished" | "proceedings" | "collection" => SourceType::Misc,
        _ => return None,
    })
}

fn convert(raw: &RawEntry) -> Result<Converted, String> {
    if !SourceEntry::is_valid_key(&raw.key) {
        return Err(format!(
            "Zitierschlüssel „{}“ ist in TeXlinr nicht erlaubt (nur Buchstaben A–Z, Ziffern und \
             _ : . -, beginnend mit Buchstabe oder Ziffer).",
            raw.key
        ));
    }
    let mut notes = Vec::new();
    let source_type = source_type(&raw.kind).unwrap_or_else(|| {
        notes.push(format!(
            "Unbekannte Art „@{}“, als „{}“ übernommen.",
            raw.kind,
            SourceType::Misc.label()
        ));
        SourceType::Misc
    });
    let mut entry = SourceEntry::new(source_type);
    entry.key = raw.key.clone();
    let mut dropped: Vec<String> = Vec::new();
    let mut unsupported: Vec<&'static str> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut math = false;

    // Zuerst die Werte sammeln (manche Felder ersetzen andere, z. B. date → year).
    let mut values: Vec<(SourceField, String)> = Vec::new();
    let set =
        |values: &mut Vec<(SourceField, String)>, f: SourceField, v: String, overwrite: bool| {
            if v.is_empty() {
                return;
            }
            if let Some(slot) = values.iter_mut().find(|(g, _)| *g == f) {
                if overwrite {
                    slot.1 = v;
                }
            } else {
                values.push((f, v));
            }
        };

    for (name, raw_value, _) in &raw.fields {
        let mut text = |s: &str| {
            let t = latex_to_text_full(s);
            commands.extend(t.unknown);
            math |= t.math;
            t.text
        };
        match name.as_str() {
            "author" | "editor" => {
                let field = if name == "author" {
                    SourceField::Author
                } else {
                    SourceField::Editor
                };
                let people: Vec<String> = split_names(raw_value)
                    .into_iter()
                    .map(|n| text(&n))
                    .filter(|n| !n.is_empty())
                    .collect();
                if field == SourceField::Author && people.len() == 1 && is_one_group(&people[0]) {
                    entry.corporate_author = true;
                    let p = &people[0];
                    set(
                        &mut values,
                        field,
                        p[1..p.len() - 1].trim().to_string(),
                        true,
                    );
                } else {
                    set(&mut values, field, people.join("\n"), true);
                }
            }
            "title" => set(&mut values, SourceField::Title, text(raw_value), true),
            "booktitle" => set(&mut values, SourceField::Booktitle, text(raw_value), true),
            "journal" | "journaltitle" => {
                set(&mut values, SourceField::Journal, text(raw_value), false)
            }
            "type" => set(&mut values, SourceField::ThesisKind, text(raw_value), true),
            "school" => set(&mut values, SourceField::School, text(raw_value), true),
            "institution" => {
                let v = text(raw_value);
                if source_type == SourceType::Thesis {
                    set(&mut values, SourceField::School, v, false);
                } else {
                    set(&mut values, SourceField::Institution, v, true);
                }
            }
            "organization" if source_type == SourceType::Report => set(
                &mut values,
                SourceField::Institution,
                text(raw_value),
                false,
            ),
            "edition" => set(&mut values, SourceField::Edition, text(raw_value), true),
            "publisher" => set(&mut values, SourceField::Publisher, text(raw_value), true),
            "address" | "location" => {
                set(&mut values, SourceField::Address, text(raw_value), false)
            }
            "volume" => set(&mut values, SourceField::Volume, text(raw_value), true),
            "number" | "issue" => set(&mut values, SourceField::Number, text(raw_value), false),
            "pages" => set(&mut values, SourceField::Pages, text(raw_value), true),
            "year" => set(&mut values, SourceField::Year, text(raw_value), true),
            "date" => {
                let d = text(raw_value);
                let year: String = d.chars().take_while(|c| c.is_ascii_digit()).collect();
                set(
                    &mut values,
                    SourceField::Year,
                    if year.len() == 4 { year } else { d },
                    false,
                );
            }
            "isbn" => set(&mut values, SourceField::Isbn, text(raw_value), true),
            "doi" => set(&mut values, SourceField::Doi, url_text(raw_value), true),
            "url" => set(&mut values, SourceField::Url, url_text(raw_value), true),
            "howpublished" => {
                let v = url_text(raw_value);
                if looks_like_url(&v) {
                    set(&mut values, SourceField::Url, v, false);
                } else {
                    set(&mut values, SourceField::Note, text(raw_value), false);
                }
            }
            "urldate" | "lastchecked" | "accessed" => set(
                &mut values,
                SourceField::Accessed,
                format_date(&text(raw_value)),
                true,
            ),
            "note" | "addendum" => {
                let v = text(raw_value);
                match accessed_from_note(&v) {
                    Some((date, rest)) => {
                        set(&mut values, SourceField::Accessed, date, false);
                        if !rest.is_empty() {
                            append_note(&mut values, rest);
                        }
                    }
                    None => append_note(&mut values, v),
                }
            }
            n if SILENT.contains(&n) => {}
            n => {
                if !java::is_blank(raw_value) {
                    dropped.push(n.to_string());
                }
            }
        }
    }

    // Doktorarbeit/Masterarbeit ohne „type“: Art aus dem Eintragstyp.
    if source_type == SourceType::Thesis
        && !values.iter().any(|(f, _)| *f == SourceField::ThesisKind)
    {
        let kind = match raw.kind.as_str() {
            "phdthesis" => Some("Dissertation"),
            "mastersthesis" => Some("Masterarbeit"),
            "bachelorthesis" => Some("Bachelorarbeit"),
            _ => None,
        };
        if let Some(k) = kind {
            values.push((SourceField::ThesisKind, k.into()));
        }
    }

    for (field, value) in values {
        if source_type.has_field(field) {
            entry.set(field, &value);
        } else if !(field == SourceField::ThesisKind && source_type != SourceType::Thesis) {
            unsupported.push(field.label());
        } else {
            // „type“ bei Berichten u. Ä. hat in TeXlinr kein Feld.
            dropped.push("type".into());
        }
    }

    if entry.values.is_empty() {
        return Err("Eintrag hat keine Felder, die TeXlinr übernehmen kann.".into());
    }
    if !dropped.is_empty() {
        notes.push(format!("Nicht übernommene Felder: {}.", dropped.join(", ")));
    }
    if !unsupported.is_empty() {
        notes.push(format!(
            "Die Art „{}“ hat in TeXlinr kein Feld für: {}; nicht übernommen.",
            source_type.label(),
            unsupported.join(", ")
        ));
    }
    let missing = entry.missing_required();
    if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|f| f.label()).collect();
        notes.push(format!(
            "Pflichtfelder fehlen: {} (bitte ergänzen).",
            names.join(", ")
        ));
    }
    commands.sort();
    commands.dedup();
    if !commands.is_empty() {
        notes.push(format!(
            "Unbekannte LaTeX-Befehle wurden als Text übernommen: {}.",
            commands.join(", ")
        ));
    }
    if math {
        notes.push("Enthält eine Formel ($…$); sie wird beim Export als Text maskiert.".into());
    }
    Ok(Converted { entry, notes })
}

fn append_note(values: &mut Vec<(SourceField, String)>, v: String) {
    if v.is_empty() {
        return;
    }
    if let Some(slot) = values.iter_mut().find(|(f, _)| *f == SourceField::Note) {
        slot.1 = format!("{}; {v}", slot.1);
    } else {
        values.push((SourceField::Note, v));
    }
}

/// „Abgerufen am 14.12.2026“, „Zugriff: …“, „Accessed: …“, „last accessed on …“ → Datum.
fn accessed_from_note(note: &str) -> Option<(String, String)> {
    let lower = note.to_lowercase();
    const PREFIXES: [&str; 8] = [
        "zuletzt abgerufen",
        "abgerufen",
        "zugegriffen",
        "zugriff",
        "last accessed",
        "accessed",
        "visited",
        "retrieved",
    ];
    let prefix = PREFIXES.iter().find(|p| lower.starts_with(*p))?;
    let mut rest = &note[prefix.len()..];
    for filler in [" am", " on", ":"] {
        rest = rest.trim_start();
        let l = rest.to_lowercase();
        if l.starts_with(filler.trim_start()) {
            rest = &rest[filler.trim_start().len()..];
        }
    }
    let rest = rest.trim_start_matches(':').trim();
    // Datum bis zum ersten „;“ – danach kann weiterer Notiztext folgen.
    let (date, more) = match rest.find(';') {
        Some(i) => (rest[..i].trim(), rest[i + 1..].trim()),
        None => (rest, ""),
    };
    if date.is_empty() || !date.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((format_date(date), more.to_string()))
}

/// `2026-12-14` → `14.12.2026` (wie TeXlinr das Abrufdatum vorbelegt); sonst unverändert.
fn format_date(d: &str) -> String {
    let parts: Vec<&str> = d.trim().split('-').collect();
    if parts.len() == 3
        && parts[0].len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return format!("{:0>2}.{:0>2}.{}", parts[2], parts[1], parts[0]);
    }
    d.trim().to_string()
}

fn looks_like_url(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    !v.contains(char::is_whitespace)
        && (l.starts_with("http://")
            || l.starts_with("https://")
            || l.starts_with("ftp://")
            || l.starts_with("www."))
}

/// Adressen: `\url{…}`/`\href{…}{…}` auspacken, Leerraum entfernen; sonst nichts übersetzen
/// (`%`, `_` und `~` gehören zur Adresse).
fn url_text(raw: &str) -> String {
    let mut s = raw.trim();
    for cmd in ["\\url", "\\href", "\\doi", "\\path"] {
        if let Some(rest) = s.strip_prefix(cmd) {
            let rest = rest.trim_start();
            if let Some(inner) = rest.strip_prefix('{') {
                if let Some(end) = group_end(inner) {
                    s = &inner[..end];
                }
            }
            break;
        }
    }
    let s = s.trim_start_matches('{').trim_end_matches('}');
    s.replace("\\%", "%")
        .replace("\\_", "_")
        .replace("\\#", "#")
        .replace("\\&", "&")
        .replace("\\~", "~")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Ende der Gruppe in `s` (nach der öffnenden Klammer), als Byte-Index der passenden `}`.
fn group_end(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' if depth == 0 => return Some(i),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Trennt Namen an „and“ außerhalb von Klammern (Groß-/Kleinschreibung egal).
fn split_names(raw: &str) -> Vec<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut names = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '\\' => i += 1,
            c if depth == 0 && c.is_whitespace() => {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j + 3 < chars.len()
                    && chars[j..j + 3]
                        .iter()
                        .collect::<String>()
                        .eq_ignore_ascii_case("and")
                    && chars[j + 3].is_whitespace()
                {
                    names.push(chars[start..i].iter().collect());
                    let mut k = j + 3;
                    while k < chars.len() && chars[k].is_whitespace() {
                        k += 1;
                    }
                    start = k;
                    i = k;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    names.push(chars[start..].iter().collect());
    names
}

/// Ist `s` genau eine Gruppe `{…}`?
fn is_one_group(s: &str) -> bool {
    s.starts_with('{') && group_end(&s[1..]).is_some_and(|end| end + 2 == s.len())
}

// ── LaTeX → Text ────────────────────────────────────────────────────────────

struct Text {
    text: String,
    unknown: Vec<String>,
    math: bool,
}

/// Übersetzt BibTeX-Schreibweise in Text (Leerraum wird zu einem Leerzeichen).
pub fn latex_to_text(raw: &str) -> String {
    latex_to_text_full(raw).text
}

fn latex_to_text_full(raw: &str) -> Text {
    let chars: Vec<char> = raw.chars().collect();
    let mut c = Conv {
        chars,
        pos: 0,
        unknown: Vec::new(),
        math: false,
    };
    let s = c.run(false);
    Text {
        text: collapse(&s),
        unknown: c.unknown,
        math: c.math,
    }
}

fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for ch in s.chars() {
        if ch.is_whitespace() && ch != '\u{a0}' {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(ch);
        }
    }
    out.nfc().collect()
}

struct Conv {
    chars: Vec<char>,
    pos: usize,
    unknown: Vec<String>,
    math: bool,
}

impl Conv {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// Bis zum Ende oder (in einer Gruppe) bis zur schließenden Klammer.
    fn run(&mut self, in_group: bool) -> String {
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            match ch {
                '}' if in_group => {
                    self.pos += 1;
                    return out;
                }
                '}' => {
                    self.pos += 1;
                    out.push('}');
                }
                '{' => {
                    self.pos += 1;
                    let starts_with_command = self.peek() == Some('\\');
                    let inner = self.run(true);
                    let trimmed = inner.trim();
                    if trimmed.is_empty() {
                        // `{}` trennt nur
                    } else if trimmed.chars().count() == 1
                        && (starts_with_command || !trimmed.chars().all(char::is_alphanumeric))
                    {
                        // Sonderzeichen wie {\"o}, {\L} oder {"}
                        out.push_str(trimmed);
                    } else {
                        out.push('{');
                        out.push_str(&inner);
                        out.push('}');
                    }
                }
                '\\' => {
                    self.pos += 1;
                    let s = self.command();
                    out.push_str(&s);
                }
                '~' => {
                    self.pos += 1;
                    out.push(' ');
                }
                '-' => {
                    let mut n = 0;
                    while self.peek() == Some('-') {
                        self.pos += 1;
                        n += 1;
                    }
                    out.push_str(match n {
                        1 => "-",
                        2 => "–",
                        3 => "—",
                        _ => "—",
                    });
                }
                '`' if self.chars.get(self.pos + 1) == Some(&'`') => {
                    self.pos += 2;
                    out.push('“');
                }
                '\'' if self.chars.get(self.pos + 1) == Some(&'\'') => {
                    self.pos += 2;
                    out.push('”');
                }
                '$' => {
                    self.math = true;
                    self.pos += 1;
                    out.push('$');
                }
                _ => {
                    self.pos += 1;
                    out.push(ch);
                }
            }
        }
        out
    }

    /// Argument eines Befehls: `{…}` (übersetzt) oder ein einzelnes Zeichen/`\i`.
    fn argument(&mut self) -> String {
        while self.peek().is_some_and(|c| c == ' ') {
            self.pos += 1;
        }
        match self.peek() {
            Some('{') => {
                self.pos += 1;
                let inner = self.run(true);
                inner.trim_matches(|c| c == '{' || c == '}').to_string()
            }
            Some('\\') => {
                self.pos += 1;
                self.command()
            }
            Some(c) => {
                self.pos += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }

    fn skip_after_word(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
        if self.peek() == Some('{') && self.chars.get(self.pos + 1) == Some(&'}') {
            self.pos += 2;
        }
    }

    /// Nach `\`: übersetzter Befehl.
    fn command(&mut self) -> String {
        let Some(first) = self.peek() else {
            return "\\".into();
        };
        if !first.is_ascii_alphabetic() {
            self.pos += 1;
            if let Some(mark) = symbol_accent(first) {
                return accent(&self.argument(), mark);
            }
            return match first {
                '&' | '%' | '$' | '#' | '_' | '{' | '}' => first.to_string(),
                ' ' | '\n' | ',' | ';' | ':' | '!' => " ".into(),
                '\\' => " ".into(),
                '-' | '@' | '/' => String::new(),
                c => format!("\\{c}"),
            };
        }
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect();

        if let Some(mark) = letter_accent(&name) {
            return accent(&self.argument(), mark);
        }
        if let Some(s) = symbol(&name) {
            self.skip_after_word();
            return s.to_string();
        }
        match name.as_str() {
            "url" | "path" | "doi" | "nolinkurl" => {
                self.skip_space();
                return self.raw_group();
            }
            "href" => {
                self.skip_space();
                let _url = self.raw_group();
                return self.argument();
            }
            "textit" | "textbf" | "emph" | "textsc" | "texttt" | "textrm" | "textsf" | "textup"
            | "textsl" | "textmd" | "textnormal" | "mbox" | "hbox" | "text" | "enquote" => {
                let a = self.argument();
                return if name == "enquote" {
                    format!("„{a}“")
                } else {
                    a
                };
            }
            "noopsort" | "sortnoop" => {
                let _ = self.argument();
                return String::new();
            }
            "em" | "bf" | "it" | "sc" | "rm" | "tt" | "sf" | "sl" | "relax" | "protect"
            | "normalfont" | "upshape" | "itshape" | "bfseries" | "scshape" => {
                self.skip_after_word();
                return String::new();
            }
            _ => {}
        }
        let s = format!("\\{name}");
        self.unknown.push(s.clone());
        s
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    /// `{…}` unverändert (für Adressen).
    fn raw_group(&mut self) -> String {
        if self.peek() != Some('{') {
            return String::new();
        }
        self.pos += 1;
        let start = self.pos;
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        let s: String = self.chars[start..self.pos].iter().collect();
        self.pos = (self.pos + 1).min(self.chars.len());
        s.split_whitespace().collect()
    }
}

fn symbol_accent(c: char) -> Option<char> {
    Some(match c {
        '"' => '\u{308}',
        '\'' => '\u{301}',
        '`' => '\u{300}',
        '^' => '\u{302}',
        '~' => '\u{303}',
        '=' => '\u{304}',
        '.' => '\u{307}',
        _ => return None,
    })
}

fn letter_accent(name: &str) -> Option<char> {
    Some(match name {
        "u" => '\u{306}',
        "v" => '\u{30C}',
        "H" => '\u{30B}',
        "c" => '\u{327}',
        "k" => '\u{328}',
        "r" => '\u{30A}',
        "d" => '\u{323}',
        "b" => '\u{331}',
        "t" => '\u{361}',
        _ => return None,
    })
}

fn accent(base: &str, mark: char) -> String {
    let base = match base {
        "\u{131}" => "i", // \i
        "\u{237}" => "j", // \j
        other => other,
    };
    let mut chars = base.chars();
    let Some(first) = chars.next() else {
        return mark.to_string();
    };
    let mut s = String::new();
    s.push(first);
    s.push(mark);
    s.extend(chars);
    s.nfc().collect()
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "ss" => "ß",
        "SS" => "SS",
        "o" => "ø",
        "O" => "Ø",
        "aa" => "å",
        "AA" => "Å",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "l" => "ł",
        "L" => "Ł",
        "i" => "\u{131}",
        "j" => "\u{237}",
        "dh" => "ð",
        "DH" => "Ð",
        "th" => "þ",
        "TH" => "Þ",
        "ng" => "ŋ",
        "NG" => "Ŋ",
        "dj" => "đ",
        "DJ" => "Đ",
        "TeX" => "TeX",
        "LaTeX" => "LaTeX",
        "LaTeXe" => "LaTeX2e",
        "BibTeX" => "BibTeX",
        "XeTeX" => "XeTeX",
        "XeLaTeX" => "XeLaTeX",
        "LuaTeX" => "LuaTeX",
        "LuaLaTeX" => "LuaLaTeX",
        "pdfTeX" => "pdfTeX",
        "pdfLaTeX" => "pdfLaTeX",
        "ConTeXt" => "ConTeXt",
        "AmS" => "AMS",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteright" => "’",
        "textquoteleft" => "‘",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "quotedblbase" | "glqq" => "„",
        "grqq" => "“",
        "glq" => "‚",
        "grq" => "‘",
        "guillemotleft" | "guillemetleft" => "«",
        "guillemotright" | "guillemetright" => "»",
        "textbackslash" => "\\",
        "textasciitilde" => "~",
        "textasciicircum" => "^",
        "textunderscore" => "_",
        "textbar" => "|",
        "textless" => "<",
        "textgreater" => ">",
        "textregistered" => "®",
        "texttrademark" => "™",
        "copyright" | "textcopyright" => "©",
        "S" | "textsection" => "§",
        "P" | "textparagraph" => "¶",
        "dag" | "textdagger" => "†",
        "ddag" | "textdaggerdbl" => "‡",
        "ldots" | "dots" | "textellipsis" => "…",
        "euro" | "texteuro" => "€",
        "pounds" | "textsterling" => "£",
        "textdegree" => "°",
        "textperiodcentered" => "·",
        "textbullet" => "•",
        "textexclamdown" => "¡",
        "textquestiondown" => "¿",
        "and" => "and",
        "slash" => "/",
        "space" | "quad" | "qquad" | "enspace" | "thinspace" | "nobreakspace" => " ",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bibtex_spelling() {
        let t = |s| latex_to_text(s);
        assert_eq!(t(r#"K{\"o}rper"#), "Körper");
        assert_eq!(t(r#"K\"orper"#), "Körper");
        assert_eq!(t(r#"Universit{\"a}t f\"{u}r"#), "Universität für");
        assert_eq!(t(r"{\L}ukasz"), "Łukasz");
        assert_eq!(t(r"Stra{\ss}e"), "Straße");
        assert_eq!(
            t(r"\v{C}apek and Erd\H{o}s, Fran\c{c}ois"),
            "Čapek and Erdős, François"
        );
        assert_eq!(t(r#"na\"{\i}ve"#), "naïve");
        assert_eq!(t(r"The {\TeX}book"), "The {TeX}book");
        assert_eq!(t(r"{\LaTeX}: A Document"), "{LaTeX}: A Document");
        assert_eq!(
            t("On the\n             {Entscheidungsproblem}"),
            "On the {Entscheidungsproblem}"
        );
        assert_eq!(t(r"Tom \& Jerry, 50\,\%"), "Tom & Jerry, 50 %");
        assert_eq!(t("891--921"), "891–921");
        assert_eq!(t(r"\emph{Wichtig}~heute"), "Wichtig heute");
        assert_eq!(t(r"\url{https://ctan.org/a_b}"), "https://ctan.org/a_b");
    }

    #[test]
    fn keeps_unknown_commands_and_reports_them() {
        let t = latex_to_text_full(r"Mit \foo{x}");
        assert_eq!(t.text, "Mit \\foo{x}");
        assert_eq!(t.unknown, vec!["\\foo".to_string()]);
    }

    #[test]
    fn splits_names_outside_braces() {
        assert_eq!(
            split_names("A and {B and C} AND\n D"),
            vec!["A", "{B and C}", "D"]
        );
        assert_eq!(split_names("Anderson, Brandon"), vec!["Anderson, Brandon"]);
    }

    #[test]
    fn reads_accessed_date_from_note() {
        assert_eq!(
            accessed_from_note("Abgerufen am 14.12.2026"),
            Some(("14.12.2026".into(), String::new()))
        );
        assert_eq!(
            accessed_from_note("Accessed: 2026-01-05; Version 2"),
            Some(("05.01.2026".into(), "Version 2".into()))
        );
        assert_eq!(accessed_from_note("Abgerufen wurde nichts"), None);
        assert_eq!(accessed_from_note("Siehe Kapitel 3"), None);
    }

    #[test]
    fn decodes_latin1_and_rejects_binary() {
        let (s, note) = decode(b"@book{a, title={M\xfcller}}").unwrap();
        assert!(s.contains("Müller"));
        assert!(note.is_some());
        assert!(decode(b"\x89PNG\0\0").is_err());
        let (s, note) = decode("\u{feff}@book{x}".as_bytes()).unwrap();
        assert_eq!(s, "@book{x}");
        assert!(note.is_none());
    }
}
