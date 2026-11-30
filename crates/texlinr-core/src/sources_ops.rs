//! Bearbeiten der Quellenliste (Java: Logik in `view.SourcePanel`).
//!
//! Der automatische Schlüssel folgt Autor/Jahr bzw. Titel, solange der Nutzer ihn nicht selbst
//! geändert hat. Schlüssel werden ohne Beachtung der Groß-/Kleinschreibung eindeutig gemacht.

use serde::{Deserialize, Serialize};

use crate::model::{SourceEntry, SourceField, SourceType};

/// Eine Änderung an einer Quelle.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum SourceEdit {
    SetType {
        #[serde(rename = "type")]
        source_type: SourceType,
    },
    SetKey {
        key: String,
    },
    SetField {
        field: SourceField,
        value: String,
    },
    SetCorporateAuthor {
        value: bool,
    },
    /// „Neu erzeugen“: Schlüssel neu aus Autor/Jahr bzw. Titel.
    RegenerateKey,
}

/// Hinweise zu einer Quelle, wie sie das Formular unter den Feldern zeigt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceIssues {
    pub missing: Vec<SourceField>,
    pub problems: Vec<String>,
}

/// Ist `key` schon bei einer anderen Quelle vergeben?
pub fn is_key_taken(entries: &[SourceEntry], key: &str, except: Option<usize>) -> bool {
    let key = key.to_lowercase();
    entries
        .iter()
        .enumerate()
        .any(|(i, e)| Some(i) != except && e.key.to_lowercase() == key)
}

/// `base`, `base2`, `base3` … – der erste freie Schlüssel.
pub fn unique_key(entries: &[SourceEntry], base: &str, except: Option<usize>) -> String {
    let taken: std::collections::HashSet<String> = entries
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != except)
        .map(|(_, e)| e.key.to_lowercase())
        .collect();
    let mut key = base.to_string();
    let mut n = 2;
    while taken.contains(&key.to_lowercase()) {
        key = format!("{base}{n}");
        n += 1;
    }
    key
}

/// Abrufdatum vorbelegen, wenn die Art es kennt und es leer ist. `today` im Format `TT.MM.JJJJ`.
pub fn fill_accessed_date(entry: &mut SourceEntry, today: &str) {
    if entry.source_type.has_field(SourceField::Accessed)
        && crate::java::is_blank(entry.get(SourceField::Accessed))
    {
        entry.set(SourceField::Accessed, today);
    }
}

fn apply_auto_key(entries: &mut [SourceEntry], index: usize) {
    let current = &entries[index];
    if crate::java::is_blank(&current.key) || current.key == current.auto_key {
        let suggestion = unique_key(entries, &current.suggest_key(), Some(index));
        let e = &mut entries[index];
        e.set_key(&suggestion);
        e.auto_key = suggestion;
    }
}

/// Neue Quelle anlegen (Art wie die gerade gewählte, sonst Buch). Liefert ihren Index.
pub fn add(entries: &mut Vec<SourceEntry>, current: Option<usize>, today: &str) -> usize {
    let source_type = current
        .and_then(|i| entries.get(i))
        .map(|e| e.source_type)
        .unwrap_or(SourceType::Book);
    let mut entry = SourceEntry::new(source_type);
    fill_accessed_date(&mut entry, today);
    let key = unique_key(entries, "Quelle", None);
    entry.set_key(&key);
    entry.auto_key = key;
    entries.push(entry);
    entries.len() - 1
}

/// Kopie ans Ende anhängen; der Schlüssel wird eindeutig gemacht und gilt als selbst gewählt.
pub fn duplicate(entries: &mut Vec<SourceEntry>, index: usize) -> Option<usize> {
    let mut copy = entries.get(index)?.clone();
    let base = if crate::java::is_blank(&copy.key) {
        "Quelle".to_string()
    } else {
        copy.key.clone()
    };
    let key = unique_key(entries, &base, None);
    copy.set_key(&key);
    copy.auto_key.clear();
    entries.push(copy);
    Some(entries.len() - 1)
}

/// Löschen; liefert die Quelle, die danach gewählt ist.
pub fn delete(entries: &mut Vec<SourceEntry>, index: usize) -> Option<usize> {
    if index >= entries.len() {
        return None;
    }
    entries.remove(index);
    if entries.is_empty() {
        None
    } else {
        Some(index.min(entries.len() - 1))
    }
}

/// Eine Änderung anwenden (Java: Listener im Formular).
pub fn edit(entries: &mut [SourceEntry], index: usize, change: SourceEdit, today: &str) {
    if index >= entries.len() {
        return;
    }
    match change {
        SourceEdit::SetType { source_type } => {
            entries[index].source_type = source_type;
            fill_accessed_date(&mut entries[index], today);
            apply_auto_key(entries, index);
        }
        SourceEdit::SetKey { key } => entries[index].set_key(&key),
        SourceEdit::SetField { field, value } => {
            entries[index].set(field, &value);
            apply_auto_key(entries, index);
        }
        SourceEdit::SetCorporateAuthor { value } => {
            entries[index].corporate_author = value;
            apply_auto_key(entries, index);
        }
        SourceEdit::RegenerateKey => {
            let suggestion = unique_key(entries, &entries[index].suggest_key(), Some(index));
            let e = &mut entries[index];
            e.set_key(&suggestion);
            e.auto_key = suggestion;
        }
    }
}

/// Hinweise zu einer Quelle (Java: `updateHints`).
pub fn issues(entries: &[SourceEntry], index: usize) -> SourceIssues {
    let entry = &entries[index];
    let missing = entry.missing_required();
    let mut problems = Vec::new();
    if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|f| f.label()).collect();
        problems.push(format!("Pflichtfelder fehlen: {}", names.join(", ")));
    }
    if entry.key.is_empty() {
        problems.push("Zitierschlüssel fehlt".into());
    } else if !SourceEntry::is_valid_key(&entry.key) {
        problems.push("Schlüssel nur mit Buchstaben, Ziffern und _ : . -".into());
    } else if is_key_taken(entries, &entry.key, Some(index)) {
        problems.push("Schlüssel ist schon vergeben".into());
    }
    SourceIssues { missing, problems }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_key_follows_author_and_year_until_edited() {
        let mut list = Vec::new();
        let i = add(&mut list, None, "01.02.2026");
        assert_eq!(list[i].key, "Quelle");
        assert_eq!(list[i].source_type, SourceType::Book);
        edit(
            &mut list,
            i,
            SourceEdit::SetField {
                field: SourceField::Author,
                value: "Knuth, Donald".into(),
            },
            "",
        );
        edit(
            &mut list,
            i,
            SourceEdit::SetField {
                field: SourceField::Year,
                value: "1984".into(),
            },
            "",
        );
        assert_eq!(list[i].key, "Knuth1984");

        edit(
            &mut list,
            i,
            SourceEdit::SetKey {
                key: " eigen ".into(),
            },
            "",
        );
        edit(
            &mut list,
            i,
            SourceEdit::SetField {
                field: SourceField::Year,
                value: "1986".into(),
            },
            "",
        );
        assert_eq!(list[i].key, "eigen");
        edit(&mut list, i, SourceEdit::RegenerateKey, "");
        assert_eq!(list[i].key, "Knuth1986");
    }

    #[test]
    fn keys_are_unique_ignoring_case() {
        let mut list = Vec::new();
        add(&mut list, None, "");
        let second = add(&mut list, Some(0), "");
        assert_eq!(list[second].key, "Quelle2");
        let copy = duplicate(&mut list, 0).unwrap();
        assert_eq!(list[copy].key, "Quelle3");
        assert!(list[copy].auto_key.is_empty());
        list[1].set_key("QUELLE");
        assert_eq!(
            issues(&list, 1).problems.last().unwrap(),
            "Schlüssel ist schon vergeben"
        );
        assert_eq!(delete(&mut list, 2), Some(1));
        assert_eq!(delete(&mut list, 0), Some(0));
        assert_eq!(delete(&mut list, 0), None);
    }

    #[test]
    fn online_sources_get_today_as_accessed_date() {
        let mut list = Vec::new();
        let i = add(&mut list, None, "03.04.2026");
        assert_eq!(list[i].get(SourceField::Accessed), "");
        edit(
            &mut list,
            i,
            SourceEdit::SetType {
                source_type: SourceType::Website,
            },
            "03.04.2026",
        );
        assert_eq!(list[i].get(SourceField::Accessed), "03.04.2026");
        let issues = issues(&list, i);
        assert!(issues.problems[0].starts_with("Pflichtfelder fehlen: "));
    }
}
