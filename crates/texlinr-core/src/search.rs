//! Suche im Inhalt aller Notizen (Java: `model.ContentSearch`). Positionen sind
//! UTF-16-Einheiten, damit sie direkt im Editor der Oberfläche verwendet werden können.

use serde::Serialize;

use crate::model::{NodeId, OutlineNode};

pub const MAX_HITS: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub node: NodeId,
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    pub truncated: bool,
    /// Knoten in Vorordnung, für „nächster Treffer ab hier“.
    pub order: Vec<NodeId>,
}

/// Findet alle Vorkommen von `query` ohne Beachtung der Groß-/Kleinschreibung in den
/// Notizen aller Knoten außer der Wurzel. Treffer überlappen nicht.
pub fn search(root: &OutlineNode, query: &str) -> SearchResult {
    let q: Vec<u16> = query.encode_utf16().collect();
    let mut result = SearchResult::default();
    for node in root.preorder() {
        result.order.push(node.id);
        if node.id == root.id || q.is_empty() || result.truncated {
            continue;
        }
        let content: Vec<u16> = node.content.encode_utf16().collect();
        if content.len() < q.len() {
            continue;
        }
        let last = content.len() - q.len();
        let mut i = 0;
        while i <= last {
            if region_matches_ignore_case(&content[i..i + q.len()], &q) {
                if result.hits.len() >= MAX_HITS {
                    result.truncated = true;
                    break;
                }
                result.hits.push(Hit {
                    node: node.id,
                    start: i,
                    length: q.len(),
                });
                i += q.len();
            } else {
                i += 1;
            }
        }
    }
    result
}

fn region_matches_ignore_case(a: &[u16], b: &[u16]) -> bool {
    a.iter().zip(b).all(|(x, y)| {
        if x == y {
            return true;
        }
        let up = |u: u16| -> u32 {
            let c = char::from_u32(u as u32).unwrap_or('\u{FFFD}');
            let mut it = c.to_uppercase();
            match (it.next(), it.next()) {
                (Some(u), None) => u as u32,
                _ => c as u32,
            }
        };
        let low = |v: u32| -> u32 {
            let c = char::from_u32(v).unwrap_or('\u{FFFD}');
            let mut it = c.to_lowercase();
            match (it.next(), it.next()) {
                (Some(l), None) => l as u32,
                _ => v,
            }
        };
        let (ux, uy) = (up(*x), up(*y));
        ux == uy || low(ux) == low(uy)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_case_insensitive_non_overlapping() {
        let mut root = OutlineNode::new(0, "R");
        root.content = "aaa in der Wurzel wird nicht gesucht".into();
        let mut a = OutlineNode::new(1, "A");
        a.content = "Äpfel und äpfel, aaaa".into();
        root.children.push(a);
        let r = search(&root, "äPFEL");
        assert_eq!(
            r.hits,
            vec![
                Hit {
                    node: 1,
                    start: 0,
                    length: 5
                },
                Hit {
                    node: 1,
                    start: 10,
                    length: 5
                }
            ]
        );
        assert_eq!(search(&root, "aa").hits.len(), 2);
        assert!(search(&root, "").hits.is_empty());
    }
}
