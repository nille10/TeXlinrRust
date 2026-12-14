//! Lesen der SyncTeX-Datei, die `pdflatex -synctex=1` neben das PDF schreibt.
//!
//! SyncTeX verbindet Stellen im PDF mit Zeilen der `.tex`-Dateien. Gebraucht werden nur zwei
//! Abfragen: welche Zeile steht an einem Punkt einer Seite ([`SyncTex::edit`]) und wo im PDF
//! steht eine Zeile ([`SyncTex::view`]). Das Format ist in `synctex_parser.c` (TeX Live)
//! beschrieben; gelesen wird es hier selbst, damit kein `synctex`-Programm nötig ist (MiKTeX und
//! TeX Live liefern es nicht überall mit).
//!
//! Koordinaten sind PDF-Punkte (bp), gemessen von der linken oberen Ecke der Seite, y nach unten.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use serde::Serialize;

use crate::error::{CoreError, CoreResult};

/// 1 bp in den Einheiten der Datei (scaled points: 65536 sp = 1 pt = 72/72.27 bp).
const SP_PER_BP: f64 = 65781.76;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// `(` oder `h`: waagerechte Box, etwa eine Textzeile.
    HBox,
    /// `[` oder `v`: senkrechte Box (Absätze, ganze Seite).
    VBox,
    /// `x`, `k`, `g`, `$`: ein Punkt in einer Zeile (Wortanfang, Leerraum, Formel).
    Point,
}

#[derive(Debug, Clone, Copy)]
struct Record {
    kind: Kind,
    page: u32,
    tag: u32,
    line: u32,
    /// Bei Boxen die linke Kante, sonst der Punkt.
    x: f64,
    width: f64,
    /// Ober- und Unterkante: bei Boxen die eigene, bei Punkten die der umgebenden Zeile.
    top: f64,
    bottom: f64,
    /// Index der innersten umgebenden waagerechten Box.
    parent: Option<usize>,
}

impl Record {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.top && y <= self.bottom
    }

    /// Abstand des Punktes zum Rechteck (0, wenn er drin liegt).
    fn distance(&self, x: f64, y: f64) -> f64 {
        let dx = if x < self.x {
            self.x - x
        } else if x > self.x + self.width {
            x - self.x - self.width
        } else {
            0.0
        };
        let dy = if y < self.top {
            self.top - y
        } else if y > self.bottom {
            y - self.bottom
        } else {
            0.0
        };
        dx.hypot(dy)
    }
}

/// Eine Stelle im PDF: Seite (ab 1) und ein Rechteck zum Hervorheben.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfLocation {
    pub page: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SyncTex {
    /// Nummer und Pfad jeder eingelesenen Datei.
    inputs: Vec<(u32, String)>,
    records: Vec<Record>,
}

impl SyncTex {
    /// Liest `<base>.synctex.gz` (oder ungepackt `<base>.synctex`) neben `pdf`.
    pub fn load_for(pdf: &Path) -> CoreResult<SyncTex> {
        let gz = pdf.with_extension("synctex.gz");
        let plain = pdf.with_extension("synctex");
        if let Ok(f) = File::open(&gz) {
            let reader = BufReader::new(flate2::read::MultiGzDecoder::new(f));
            return Self::parse(reader).map_err(|e| CoreError::io(&gz, e));
        }
        let f = File::open(&plain).map_err(|e| CoreError::io(&plain, e))?;
        Self::parse(BufReader::new(f)).map_err(|e| CoreError::io(&plain, e))
    }

    pub fn parse(reader: impl Read) -> std::io::Result<SyncTex> {
        let mut parser = Parser::default();
        let mut reader = BufReader::new(reader);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if reader.read_until(b'\n', &mut buf)? == 0 {
                break;
            }
            let line = String::from_utf8_lossy(&buf);
            if !parser.line(line.trim_end_matches(['\n', '\r'])) {
                break;
            }
        }
        Ok(SyncTex {
            inputs: parser.inputs,
            records: parser.records,
        })
    }

    /// Nummern, unter denen die Datei mit diesem Namen (ohne Ordner, z. B. `main.tex`) geführt
    /// wird. Pfade schreibt TeX je nach System mit `/` oder `\`, oft mit `./` dazwischen.
    fn tags(&self, file_name: &str) -> Vec<u32> {
        self.inputs
            .iter()
            .filter(|(_, path)| {
                path.rsplit(['/', '\\'])
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case(file_name))
            })
            .map(|(tag, _)| *tag)
            .collect()
    }

    /// Zeile (ab 1) der Datei `file_name` an Punkt (`x`, `y`) der Seite `page` (ab 1).
    pub fn edit(&self, file_name: &str, page: u32, x: f64, y: f64) -> Option<u32> {
        let tags = self.tags(file_name);
        let ours = |r: &Record| tags.contains(&r.tag) && r.line > 0;
        let rows = || {
            self.records
                .iter()
                .enumerate()
                .filter(|(_, r)| r.page == page && r.kind == Kind::HBox)
        };
        // Innerste Zeile unter dem Mauszeiger (die kleinste Box, die den Punkt enthält) …
        let under = rows()
            .filter(|(_, r)| r.contains(x, y))
            .min_by(|(_, a), (_, b)| {
                (a.width * (a.bottom - a.top)).total_cmp(&(b.width * (b.bottom - b.top)))
            })
            .map(|(i, _)| i);
        if let Some(line) = under.and_then(|row| self.line_in_row(row, x, &ours)) {
            return Some(line);
        }
        // … sonst die nächstgelegene Zeile aus dieser Datei …
        let nearest = rows()
            .filter(|(_, r)| ours(r))
            .min_by(|(_, a), (_, b)| a.distance(x, y).total_cmp(&b.distance(x, y)))
            .map(|(i, _)| i);
        if let Some(line) = nearest.and_then(|row| self.line_in_row(row, x, &ours)) {
            return Some(line);
        }
        // … sonst irgendeine Stelle der Datei auf dieser Seite.
        self.records
            .iter()
            .filter(|r| r.page == page && ours(r))
            .min_by(|a, b| a.distance(x, y).total_cmp(&b.distance(x, y)))
            .map(|r| r.line)
    }

    /// Zeile der Datei an Stelle `x` in der PDF-Zeile `row`: der letzte Punkt links davon
    /// (Punkte stehen am Wortanfang), sonst der erste der Zeile, sonst die Zeile selbst.
    fn line_in_row(&self, row: usize, x: f64, ours: &impl Fn(&Record) -> bool) -> Option<u32> {
        let points: Vec<&Record> = self
            .records
            .iter()
            .filter(|r| r.kind == Kind::Point && ours(r) && self.inside(r, row))
            .collect();
        let left = points
            .iter()
            .filter(|r| r.x <= x)
            .max_by(|a, b| a.x.total_cmp(&b.x));
        let first = points.iter().min_by(|a, b| a.x.total_cmp(&b.x));
        match left.or(first) {
            Some(r) => Some(r.line),
            None => ours(&self.records[row]).then_some(self.records[row].line),
        }
    }

    /// Liegt `r` (auch über mehrere Ebenen) in der Box mit Index `row`?
    fn inside(&self, r: &Record, row: usize) -> bool {
        let mut p = r.parent;
        while let Some(i) = p {
            if i == row {
                return true;
            }
            p = self.records[i].parent;
        }
        false
    }

    /// Wo im PDF Zeile `line` (ab 1) der Datei `file_name` steht. Erzeugt die Zeile selbst
    /// nichts (Leerzeile, Kommentar), zählt die nächste Zeile danach, die etwas erzeugt.
    pub fn view(&self, file_name: &str, line: u32) -> Option<PdfLocation> {
        let tags = self.tags(file_name);
        let ours: Vec<&Record> = self
            .records
            .iter()
            .filter(|r| tags.contains(&r.tag) && r.line > 0 && r.kind != Kind::VBox)
            .collect();
        let target = ours
            .iter()
            .map(|r| r.line)
            .filter(|&l| l >= line)
            .min()
            .or_else(|| ours.iter().map(|r| r.line).filter(|&l| l < line).max())?;
        let hits: Vec<&&Record> = ours.iter().filter(|r| r.line == target).collect();
        let page = hits.iter().map(|r| r.page).min()?;
        let on_page: Vec<&&&Record> = hits.iter().filter(|r| r.page == page).collect();
        // Punkte sind genauer als Zeilen: die Zeile eines Absatzes trägt dessen letzte Zeile.
        let points: Vec<&Record> = on_page
            .iter()
            .filter(|r| r.kind == Kind::Point)
            .map(|r| ***r)
            .collect();
        let chosen: Vec<&Record> = if points.is_empty() {
            on_page.iter().map(|r| ***r).collect()
        } else {
            points
        };
        // Nur die erste Zeile im PDF hervorheben, auf der die Stelle steht.
        let first = chosen.iter().min_by(|a, b| a.top.total_cmp(&b.top))?;
        let row: Vec<&&Record> = chosen
            .iter()
            .filter(|r| r.top < first.bottom && r.bottom > first.top)
            .collect();
        let left = row.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
        let right = row
            .iter()
            .map(|r| {
                if r.kind == Kind::Point {
                    // Ein Punkt hat keine Breite; bis zur rechten Kante der Zeile hervorheben.
                    r.parent
                        .map(|p| self.records[p].x + self.records[p].width)
                        .unwrap_or(r.x)
                } else {
                    r.x + r.width
                }
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let top = row.iter().map(|r| r.top).fold(f64::INFINITY, f64::min);
        let bottom = row
            .iter()
            .map(|r| r.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        Some(PdfLocation {
            page,
            x: left,
            y: top,
            width: (right - left).max(0.0),
            height: (bottom - top).max(0.0),
        })
    }
}

#[derive(Default)]
struct Parser {
    inputs: Vec<(u32, String)>,
    records: Vec<Record>,
    in_content: bool,
    page: u32,
    unit: f64,
    x_offset: f64,
    y_offset: f64,
    magnification: f64,
    /// Offene Boxen (Index in `records`).
    stack: Vec<usize>,
    /// Letzte Werte je Feld; `=` in der Datei heißt „wie zuvor“.
    last: [i64; 5],
}

impl Parser {
    /// Verarbeitet eine Zeile; `false` beendet das Lesen (Nachspann erreicht).
    fn line(&mut self, line: &str) -> bool {
        if let Some(rest) = line.strip_prefix("Input:") {
            if let Some((tag, path)) = rest.split_once(':') {
                if let Ok(tag) = tag.parse() {
                    self.inputs.push((tag, path.to_string()));
                }
            }
            return true;
        }
        if !self.in_content {
            let number = |s: &str| s.trim().parse::<f64>().ok();
            if let Some(v) = line.strip_prefix("Unit:").and_then(number) {
                self.unit = v;
            } else if let Some(v) = line.strip_prefix("Magnification:").and_then(number) {
                self.magnification = v;
            } else if let Some(v) = line.strip_prefix("X Offset:").and_then(number) {
                self.x_offset = v;
            } else if let Some(v) = line.strip_prefix("Y Offset:").and_then(number) {
                self.y_offset = v;
            } else if line.starts_with("Content:") {
                self.in_content = true;
            }
            return true;
        }
        if line.starts_with("Postamble:") {
            return false;
        }
        let mut chars = line.chars();
        let Some(first) = chars.next() else {
            return true;
        };
        let rest = chars.as_str();
        match first {
            '{' => {
                self.page = rest.trim().parse().unwrap_or(self.page + 1);
                self.stack.clear();
            }
            '}' => self.stack.clear(),
            ']' | ')' => {
                self.stack.pop();
            }
            '[' | '(' => {
                if let Some(i) =
                    self.record(if first == '(' { Kind::HBox } else { Kind::VBox }, rest)
                {
                    self.stack.push(i);
                } else {
                    // Trotzdem schließt später ein `]`/`)` – Platzhalter auf den Stapel.
                    self.stack.push(usize::MAX);
                }
            }
            'h' => {
                self.record(Kind::HBox, rest);
            }
            'v' => {
                self.record(Kind::VBox, rest);
            }
            'x' | 'k' | 'g' | '$' => {
                self.record(Kind::Point, rest);
            }
            _ => {}
        }
        true
    }

    fn scale(&self) -> f64 {
        let unit = if self.unit > 0.0 { self.unit } else { 1.0 };
        let mag = if self.magnification > 0.0 {
            self.magnification
        } else {
            1000.0
        };
        unit / SP_PER_BP * mag / 1000.0
    }

    /// `tag,line[,column]:h,v[:W[,H,D]]`
    fn record(&mut self, kind: Kind, text: &str) -> Option<usize> {
        let mut parts = text.split(':');
        let mut link = parts.next()?.split(',');
        let tag: u32 = link.next()?.trim().parse().ok()?;
        let line: u32 = link.next()?.trim().parse().ok()?;
        let mut pos = parts.next()?.split(',');
        let h = self.value(0, pos.next()?)?;
        let v = self.value(1, pos.next()?)?;
        let (w, ht, d) = match (kind, parts.next()) {
            (Kind::Point, _) | (_, None) => (0, 0, 0),
            (_, Some(size)) => {
                let mut size = size.split(',');
                let w = size.next().and_then(|s| self.value(2, s)).unwrap_or(0);
                let ht = size.next().and_then(|s| self.value(3, s)).unwrap_or(0);
                let d = size.next().and_then(|s| self.value(4, s)).unwrap_or(0);
                (w, ht, d)
            }
        };
        let s = self.scale();
        let x = h as f64 * s + self.x_offset / SP_PER_BP;
        let y = v as f64 * s + self.y_offset / SP_PER_BP;
        let parent = self
            .stack
            .iter()
            .rev()
            .copied()
            .find(|&i| i != usize::MAX && self.records[i].kind == Kind::HBox);
        let (top, bottom) = match (kind, parent) {
            (Kind::Point, Some(p)) => (self.records[p].top, self.records[p].bottom),
            (Kind::Point, None) => (y - 10.0, y),
            _ => (y - ht as f64 * s, y + d as f64 * s),
        };
        // Breiten können negativ sein (Boxen, die nach links reichen).
        let (x, width) = if w < 0 {
            (x + w as f64 * s, -(w as f64) * s)
        } else {
            (x, w as f64 * s)
        };
        self.records.push(Record {
            kind,
            page: self.page,
            tag,
            line,
            x,
            width,
            top,
            bottom,
            parent,
        });
        Some(self.records.len() - 1)
    }

    fn value(&mut self, field: usize, s: &str) -> Option<i64> {
        let s = s.trim();
        if s == "=" {
            return Some(self.last[field]);
        }
        let v = s.parse().ok()?;
        self.last[field] = v;
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ausschnitt aus einer echten Datei von pdflatex (TeX Live 2023).
    const SAMPLE: &str = "SyncTeX Version:1
Input:1:/tmp/st/./main.tex
Input:2:/usr/share/texlive/texmf-dist/tex/latex/base/article.cls
Output:pdf
Magnification:1000
Unit:1
X Offset:0
Y Offset:0
Content:
!691
{1
[1,11:4736286,49431838:26083328,44695552,0
[1,11:8209694,47465758:22609920,39190528,0
(1,4:8209694,8930590:22609920,655359,183500
(1,4:8209694,8930590:1592523,608173,0
g1,4:8209694,8930590
x1,4:8740535,8930590
)
x1,4:14581422,8930590
k1,4:30819614,8930590:16238192
)
(1,7:8209694,10366009:22609920,455111,127431
x1,7:9717024,10366009
k1,5:9961101,10366009:244077
x1,5:11308231,10366009
k1,6:21953487,10366009:-18205
x1,6:23828546,10366009
)
(1,7:8209694,11152441:22609920,455111,127431
x1,7:9884508,11152441
g1,6:10102961,11152441
x1,6:10652735,11152441
)
(2,99:8209694,13000000:22609920,455111,127431
x2,99:9000000,13000000
)
]
]
}1
{2
[1,11:4736286,49431838:26083328,44695552,0
(1,10:8209694,8930590:22609920,455111,127431
x1,10:9000000,8930590
)
]
}2
Postamble:
Count:30
";

    fn bp(sp: f64) -> f64 {
        sp / SP_PER_BP
    }

    #[test]
    fn finds_line_under_point() {
        let s = SyncTex::parse(SAMPLE.as_bytes()).unwrap();
        // Überschrift (Zeile 4).
        assert_eq!(
            s.edit("main.tex", 1, bp(9_000_000.0), bp(8_800_000.0)),
            Some(4)
        );
        // Erste Zeile des Absatzes: links Wörter aus Zeile 5, rechts aus Zeile 6.
        let y = bp(10_300_000.0);
        assert_eq!(s.edit("main.tex", 1, bp(11_400_000.0), y), Some(5));
        assert_eq!(s.edit("main.tex", 1, bp(25_000_000.0), y), Some(6));
        // Ganz links vor dem ersten Punkt: der erste Punkt der Zeile.
        assert_eq!(s.edit("main.tex", 1, bp(8_300_000.0), y), Some(7));
        // Zeile einer anderen Datei: die nächste Zeile von main.tex.
        assert_eq!(
            s.edit("main.tex", 1, bp(9_100_000.0), bp(12_950_000.0)),
            Some(7)
        );
        assert_eq!(
            s.edit("main.tex", 1, bp(10_200_000.0), bp(12_950_000.0)),
            Some(6)
        );
        // Seite 2, irgendwo daneben.
        assert_eq!(s.edit("main.tex", 2, 500.0, 700.0), Some(10));
        assert_eq!(s.edit("andere.tex", 1, 100.0, 100.0), None);
    }

    #[test]
    fn finds_place_of_line() {
        let s = SyncTex::parse(SAMPLE.as_bytes()).unwrap();
        let at = s.view("main.tex", 5).unwrap();
        assert_eq!(at.page, 1);
        assert!((at.x - bp(9_961_101.0)).abs() < 1e-6);
        assert!((at.y - bp(10_366_009.0 - 455_111.0)).abs() < 1e-6);
        assert!((at.height - bp(455_111.0 + 127_431.0)).abs() < 1e-6);
        // Zeile 6 steht in zwei PDF-Zeilen; hervorgehoben wird die erste.
        let at = s.view("main.tex", 6).unwrap();
        assert!((at.y - bp(10_366_009.0 - 455_111.0)).abs() < 1e-6);
        // Zeile ohne Ausgabe: die nächste danach.
        assert_eq!(s.view("main.tex", 8).unwrap().page, 2);
        // Hinter allem: die letzte.
        assert_eq!(s.view("main.tex", 50).unwrap().page, 2);
        assert_eq!(s.view("fehlt.tex", 1), None);
    }

    #[test]
    fn accepts_windows_paths_and_repeated_values() {
        let text = "SyncTeX Version:1\nInput:1:C:\\Users\\x\\build\\.\\MAIN.TEX\nUnit:1\nContent:\n{1\n(1,3:100,200:300,50,10\nx1,4:150,=\n)\n}1\n";
        let s = SyncTex::parse(text.as_bytes()).unwrap();
        assert_eq!(s.tags("main.tex"), vec![1]);
        assert_eq!(s.edit("main.tex", 1, bp(160.0), bp(190.0)), Some(4));
        assert_eq!(s.view("main.tex", 4).unwrap().page, 1);
    }
}
