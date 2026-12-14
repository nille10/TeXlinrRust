//! Zuordnung der Zeilen von `main.tex` zu den Einträgen der Gliederung (für SyncTeX).
//!
//! SyncTeX kennt nur Zeilen der `.tex`-Datei. Beim Erzeugen merkt sich der Generator, welche
//! Zeilen ein Eintrag belegt: die Zeile mit `\section{…}` und ab welcher Zeile jede Zeile der
//! Notiz steht (eine `\fig:`-Abbildung wird mehrzeilig, deshalb nicht einfach fortlaufend).

use serde::Serialize;

use crate::model::NodeId;

/// Die Zeilen eines Eintrags. Zeilen beginnen hier bei 0 und zählen ab dem Hauptteil, bis
/// [`SourceMap::new`] sie in Zeilen der Datei (ab 1, wie SyncTeX) umrechnet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSpan {
    pub node: NodeId,
    /// Zeile mit `\section{…}` (bzw. `\subsection`, `\subsubsection`).
    pub heading: u32,
    /// Erste Zeile nach der Notiz (die Leerzeile vor dem nächsten Eintrag).
    pub end: u32,
    /// Je Zeile der Notiz die Zeile, in der sie beginnt; leer ohne Notiz.
    pub content: Vec<u32>,
}

impl SourceSpan {
    pub(crate) fn new(node: NodeId, heading: u32, end: u32, content: Vec<u32>) -> Self {
        // `content` zählt ab der Zeile nach der Überschrift.
        let content = content.into_iter().map(|l| heading + 1 + l).collect();
        SourceSpan {
            node,
            heading,
            end,
            content,
        }
    }

    fn shifted(mut self, by: u32) -> Self {
        self.heading += by;
        self.end += by;
        for l in &mut self.content {
            *l += by;
        }
        self
    }
}

/// Eine Stelle in einem Eintrag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePosition {
    pub node: NodeId,
    /// Zeile der Notiz (ab 0); `None` steht für die Überschrift.
    pub line: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceMap {
    /// Nach `heading` aufsteigend (Reihenfolge im Dokument).
    spans: Vec<SourceSpan>,
}

impl SourceMap {
    /// `body_line`: Zeile der Datei (ab 0), in der der Hauptteil beginnt.
    pub(crate) fn new(spans: Vec<SourceSpan>, body_line: u32) -> Self {
        SourceMap {
            spans: spans
                .into_iter()
                .map(|s| s.shifted(body_line + 1))
                .collect(),
        }
    }

    pub fn spans(&self) -> &[SourceSpan] {
        &self.spans
    }

    /// Eintrag und Notizzeile zu Zeile `tex_line` (ab 1) von `main.tex`; `None` für Vorspann,
    /// Titelseite und Literaturverzeichnis.
    pub fn locate(&self, tex_line: u32) -> Option<SourcePosition> {
        let i = self.spans.partition_point(|s| s.heading <= tex_line);
        let span = self.spans.get(i.checked_sub(1)?)?;
        if tex_line > span.end {
            return None;
        }
        let line = match span.content.partition_point(|&l| l <= tex_line) {
            0 => None,
            n => Some(n as u32 - 1),
        };
        Some(SourcePosition {
            node: span.node,
            line,
        })
    }

    /// Zeile von `main.tex` (ab 1) zu Notizzeile `line` des Eintrags `node`; ohne Zeile, ohne
    /// Notiz oder nach ihrem Ende die Überschrift bzw. die letzte Zeile.
    pub fn tex_line(&self, node: NodeId, line: Option<u32>) -> Option<u32> {
        let span = self.spans.iter().find(|s| s.node == node)?;
        Some(match line {
            None => span.heading,
            Some(l) => match span.content.get(l as usize) {
                Some(&t) => t,
                None => span.content.last().copied().unwrap_or(span.heading),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::generate;
    use crate::model::{ImageMeta, OutlineNode, Project};

    fn line_of(tex: &str, needle: &str) -> u32 {
        tex.lines().position(|l| l.contains(needle)).unwrap() as u32 + 1
    }

    #[test]
    fn maps_headings_and_content_lines_both_ways() {
        let mut p = Project::new("Arbeit");
        let mut a = OutlineNode::new(1, "Einleitung");
        a.content = "Erste Zeile\nZweite \\fig:bild hier\nDritte Zeile".into();
        let mut b = OutlineNode::new(2, "Unterpunkt");
        b.content = "Text B".into();
        a.children.push(b);
        let c = OutlineNode::new(3, "Leer");
        p.root.children.push(a);
        p.root.children.push(c);
        let mut img = ImageMeta::new("bild.png");
        img.label = "fig:bild".into();
        let doc = generate(&p, &[img]);
        let tex = &doc.tex;
        let map = &doc.map;
        let ids: Vec<NodeId> = map.spans().iter().map(|s| s.node).collect();
        let (a, b, c) = (ids[0], ids[1], ids[2]);

        let heading = line_of(tex, "\\section{Einleitung}");
        assert_eq!(
            map.locate(heading),
            Some(SourcePosition {
                node: a,
                line: None
            })
        );
        assert_eq!(map.tex_line(a, None), Some(heading));
        assert_eq!(
            map.locate(line_of(tex, "Erste Zeile")).unwrap().line,
            Some(0)
        );
        // Die Abbildung belegt mehrere Zeilen, alle gehören zur zweiten Notizzeile.
        let include = line_of(tex, "\\includegraphics");
        assert!(include > heading + 2);
        assert_eq!(map.locate(include).unwrap().line, Some(1));
        let third = line_of(tex, "Dritte Zeile");
        assert_eq!(
            map.locate(third),
            Some(SourcePosition {
                node: a,
                line: Some(2)
            })
        );
        assert_eq!(map.tex_line(a, Some(2)), Some(third));
        assert_eq!(map.tex_line(a, Some(9)), Some(third));
        // Leerzeile nach der Notiz gehört noch zum Eintrag.
        assert_eq!(map.locate(third + 1).unwrap().node, a);

        let sub = line_of(tex, "\\subsection{Unterpunkt}");
        assert_eq!(map.locate(sub).unwrap().node, b);
        assert_eq!(map.locate(line_of(tex, "Text B")).unwrap().line, Some(0));
        assert_eq!(
            map.tex_line(c, Some(0)),
            Some(line_of(tex, "\\section{Leer}"))
        );

        assert_eq!(map.locate(1), None);
        assert_eq!(map.locate(line_of(tex, "\\end{document}")), None);
        assert_eq!(map.tex_line(999, None), None);
    }
}
