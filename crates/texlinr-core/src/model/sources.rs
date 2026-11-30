//! Quellen für das Literaturverzeichnis (Java: `model.source`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::java;

/// Ein Feld einer Quelle. Die Reihenfolge entspricht der Java-Aufzählung und bestimmt die
/// Reihenfolge in `.bib`, XML und JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceField {
    Author,
    Editor,
    Title,
    Booktitle,
    Journal,
    ThesisKind,
    School,
    Institution,
    Edition,
    Publisher,
    Address,
    Volume,
    Number,
    Pages,
    Year,
    Isbn,
    Doi,
    Url,
    Accessed,
    Note,
}

impl SourceField {
    pub const ALL: [SourceField; 20] = [
        SourceField::Author,
        SourceField::Editor,
        SourceField::Title,
        SourceField::Booktitle,
        SourceField::Journal,
        SourceField::ThesisKind,
        SourceField::School,
        SourceField::Institution,
        SourceField::Edition,
        SourceField::Publisher,
        SourceField::Address,
        SourceField::Volume,
        SourceField::Number,
        SourceField::Pages,
        SourceField::Year,
        SourceField::Isbn,
        SourceField::Doi,
        SourceField::Url,
        SourceField::Accessed,
        SourceField::Note,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SourceField::Author => "AUTHOR",
            SourceField::Editor => "EDITOR",
            SourceField::Title => "TITLE",
            SourceField::Booktitle => "BOOKTITLE",
            SourceField::Journal => "JOURNAL",
            SourceField::ThesisKind => "THESIS_KIND",
            SourceField::School => "SCHOOL",
            SourceField::Institution => "INSTITUTION",
            SourceField::Edition => "EDITION",
            SourceField::Publisher => "PUBLISHER",
            SourceField::Address => "ADDRESS",
            SourceField::Volume => "VOLUME",
            SourceField::Number => "NUMBER",
            SourceField::Pages => "PAGES",
            SourceField::Year => "YEAR",
            SourceField::Isbn => "ISBN",
            SourceField::Doi => "DOI",
            SourceField::Url => "URL",
            SourceField::Accessed => "ACCESSED",
            SourceField::Note => "NOTE",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SourceField::Author => "Autor(en)",
            SourceField::Editor => "Herausgeber",
            SourceField::Title => "Titel",
            SourceField::Booktitle => "Buchtitel / Tagungsband",
            SourceField::Journal => "Zeitschrift",
            SourceField::ThesisKind => "Art der Arbeit",
            SourceField::School => "Hochschule",
            SourceField::Institution => "Institution",
            SourceField::Edition => "Auflage",
            SourceField::Publisher => "Verlag",
            SourceField::Address => "Ort",
            SourceField::Volume => "Band",
            SourceField::Number => "Nummer / Heft",
            SourceField::Pages => "Seiten",
            SourceField::Year => "Jahr",
            SourceField::Isbn => "ISBN",
            SourceField::Doi => "DOI",
            SourceField::Url => "Link (URL)",
            SourceField::Accessed => "Abgerufen am",
            SourceField::Note => "Notiz",
        }
    }

    pub fn bib_name(self) -> &'static str {
        match self {
            SourceField::Author => "author",
            SourceField::Editor => "editor",
            SourceField::Title => "title",
            SourceField::Booktitle => "booktitle",
            SourceField::Journal => "journal",
            SourceField::ThesisKind => "type",
            SourceField::School => "school",
            SourceField::Institution => "institution",
            SourceField::Edition => "edition",
            SourceField::Publisher => "publisher",
            SourceField::Address => "address",
            SourceField::Volume => "volume",
            SourceField::Number => "number",
            SourceField::Pages => "pages",
            SourceField::Year => "year",
            SourceField::Isbn => "isbn",
            SourceField::Doi => "doi",
            SourceField::Url => "url",
            SourceField::Accessed => "note",
            SourceField::Note => "note",
        }
    }

    /// Java: `SourceField.fromName` (trim, sonst `None`).
    pub fn from_name(name: &str) -> Option<Self> {
        let name = java::trim(name);
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceType {
    #[default]
    Book,
    Chapter,
    Article,
    Conference,
    Website,
    Software,
    Thesis,
    Report,
    Misc,
}

impl SourceType {
    pub const ALL: [SourceType; 9] = [
        SourceType::Book,
        SourceType::Chapter,
        SourceType::Article,
        SourceType::Conference,
        SourceType::Website,
        SourceType::Software,
        SourceType::Thesis,
        SourceType::Report,
        SourceType::Misc,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SourceType::Book => "BOOK",
            SourceType::Chapter => "CHAPTER",
            SourceType::Article => "ARTICLE",
            SourceType::Conference => "CONFERENCE",
            SourceType::Website => "WEBSITE",
            SourceType::Software => "SOFTWARE",
            SourceType::Thesis => "THESIS",
            SourceType::Report => "REPORT",
            SourceType::Misc => "MISC",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SourceType::Book => "Buch",
            SourceType::Chapter => "Buchkapitel",
            SourceType::Article => "Zeitschriftenartikel",
            SourceType::Conference => "Konferenzbeitrag",
            SourceType::Website => "Internetseite",
            SourceType::Software => "Software / Dokumentation",
            SourceType::Thesis => "Abschlussarbeit",
            SourceType::Report => "Bericht / Whitepaper",
            SourceType::Misc => "Sonstiges",
        }
    }

    pub fn bib_type(self) -> &'static str {
        match self {
            SourceType::Book => "book",
            SourceType::Chapter => "incollection",
            SourceType::Article => "article",
            SourceType::Conference => "inproceedings",
            SourceType::Website | SourceType::Software | SourceType::Misc => "misc",
            SourceType::Thesis => "mastersthesis",
            SourceType::Report => "techreport",
        }
    }

    /// Ob der Link als `howpublished = {\url{…}}` geschrieben wird.
    pub fn link_as_howpublished(self) -> bool {
        matches!(
            self,
            SourceType::Website | SourceType::Software | SourceType::Misc
        )
    }

    /// Die Felder dieser Art in der Reihenfolge der Java-Aufzählung.
    pub fn fields(self) -> &'static [SourceField] {
        use SourceField::*;
        match self {
            SourceType::Book => &[Author, Title, Edition, Publisher, Address, Year, Isbn, Url],
            SourceType::Chapter => &[
                Author, Editor, Title, Booktitle, Publisher, Address, Pages, Year, Url,
            ],
            SourceType::Article => &[
                Author, Title, Journal, Volume, Number, Pages, Year, Doi, Url,
            ],
            SourceType::Conference => &[
                Author, Title, Booktitle, Publisher, Address, Pages, Year, Doi, Url,
            ],
            SourceType::Website => &[Author, Title, Year, Url, Accessed],
            SourceType::Software => &[Author, Title, Year, Url, Accessed, Note],
            SourceType::Thesis => &[Author, Title, ThesisKind, School, Address, Year, Url],
            SourceType::Report => &[Author, Title, Institution, Address, Number, Year, Url],
            SourceType::Misc => &[Author, Title, Year, Url, Accessed, Note],
        }
    }

    pub fn required(self) -> &'static [SourceField] {
        use SourceField::*;
        match self {
            SourceType::Book => &[Author, Title, Publisher, Year],
            SourceType::Chapter => &[Author, Title, Booktitle, Publisher, Year],
            SourceType::Article => &[Author, Title, Journal, Year],
            SourceType::Conference => &[Author, Title, Booktitle, Year],
            SourceType::Website | SourceType::Software => &[Title, Url, Accessed],
            SourceType::Thesis => &[Author, Title, School, Year],
            SourceType::Report => &[Author, Title, Institution, Year],
            SourceType::Misc => &[Title],
        }
    }

    pub fn has_field(self, field: SourceField) -> bool {
        self.fields().contains(&field)
    }

    pub fn is_required(self, field: SourceField) -> bool {
        self.required().contains(&field)
    }

    pub fn from_name(name: Option<&str>, fallback: Self) -> Self {
        let Some(name) = name else { return fallback };
        let name = java::trim(name);
        Self::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .unwrap_or(fallback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SourceEntry {
    pub key: String,
    /// Der zuletzt automatisch vorgeschlagene Schlüssel (für „Neu erzeugen“).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auto_key: String,
    #[serde(rename = "type")]
    pub source_type: SourceType,
    #[serde(default)]
    pub corporate_author: bool,
    #[serde(default)]
    pub values: BTreeMap<SourceField, String>,
}

impl SourceEntry {
    pub fn new(source_type: SourceType) -> Self {
        SourceEntry {
            source_type,
            ..Default::default()
        }
    }

    /// Java: `setKey` entfernt Rand-Leerzeichen.
    pub fn set_key(&mut self, key: &str) {
        self.key = java::trim(key).to_string();
    }

    pub fn get(&self, field: SourceField) -> &str {
        self.values.get(&field).map(String::as_str).unwrap_or("")
    }

    /// Java: `set` entfernt das Feld bei leerem Wert.
    pub fn set(&mut self, field: SourceField, value: &str) {
        if value.is_empty() {
            self.values.remove(&field);
        } else {
            self.values.insert(field, value.to_string());
        }
    }

    pub fn missing_required(&self) -> Vec<SourceField> {
        SourceField::ALL
            .into_iter()
            .filter(|f| self.source_type.is_required(*f) && java::is_blank(self.get(*f)))
            .collect()
    }

    /// `[A-Za-z0-9][A-Za-z0-9_:.\-]*`
    pub fn is_valid_key(key: &str) -> bool {
        let mut chars = key.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphanumeric() => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
    }

    /// Schlüsselvorschlag (Java: `suggestKey`).
    pub fn suggest_key(&self) -> String {
        let year = self.first_year();
        let from_title = camel(self.get(SourceField::Title), 2);
        let from_author = self.first_author_token();
        let key = if self.source_type.link_as_howpublished() {
            if !from_title.is_empty() {
                from_title
            } else {
                format!("{from_author}{year}")
            }
        } else if !from_author.is_empty() {
            format!("{from_author}{year}")
        } else {
            format!("{from_title}{year}")
        };
        if key.is_empty() {
            "Quelle".into()
        } else {
            key
        }
    }

    fn first_year(&self) -> String {
        let chars: Vec<char> = self.get(SourceField::Year).chars().collect();
        for w in chars.windows(4) {
            if w.iter().all(|c| is_java_digit(*c)) {
                return w.iter().collect();
            }
        }
        String::new()
    }

    fn first_author_token(&self) -> String {
        let authors = java::strip(self.get(SourceField::Author));
        if authors.is_empty() {
            return String::new();
        }
        let first = java::lines(authors)
            .into_iter()
            .map(java::strip)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        if self.corporate_author {
            return camel(first, 2);
        }
        let surname = match first.find(',') {
            Some(comma) => &first[..comma],
            None => match first.rfind(' ') {
                Some(space) => &first[space + 1..],
                None => first,
            },
        };
        ascii(surname)
    }
}

/// `\d` in Java-Regex: nur ASCII-Ziffern.
fn is_java_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// Java: `camel(text, maxWords)`.
fn camel(text: &str, max_words: usize) -> String {
    let mut sb = String::new();
    let mut words = 0;
    for w in text.split(|c: char| !java::is_letter_or_number(c)) {
        let a = ascii(w);
        let mut chars = a.chars();
        let Some(first) = chars.next() else { continue };
        sb.push(first.to_ascii_uppercase());
        sb.push_str(chars.as_str());
        words += 1;
        if words >= max_words {
            break;
        }
    }
    sb
}

/// Java: `ascii(s)` (ß → ss, Akzente entfernen, nur A–Z, a–z, 0–9).
fn ascii(s: &str) -> String {
    let replaced = s.replace('ß', "ss");
    replaced
        .nfd()
        .filter(|c| !java::is_mark(*c))
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(t: SourceType, fields: &[(SourceField, &str)]) -> SourceEntry {
        let mut e = SourceEntry::new(t);
        for (f, v) in fields {
            e.set(*f, v);
        }
        e
    }

    #[test]
    fn suggests_keys_like_java() {
        use SourceField::*;
        assert_eq!(
            entry(
                SourceType::Book,
                &[(Author, "Lamport, Leslie"), (Year, "1994")]
            )
            .suggest_key(),
            "Lamport1994"
        );
        assert_eq!(
            entry(
                SourceType::Book,
                &[(Author, "Hans Müller\nX"), (Year, "ca. 2020/21")]
            )
            .suggest_key(),
            "Muller2020"
        );
        assert_eq!(
            entry(
                SourceType::Website,
                &[(Title, "über die straße"), (Year, "2020")]
            )
            .suggest_key(),
            "UberDie"
        );
        assert_eq!(entry(SourceType::Misc, &[]).suggest_key(), "Quelle");
        let mut corp = entry(
            SourceType::Report,
            &[(Author, "Deutsches Institut für Normung"), (Year, "2019")],
        );
        corp.corporate_author = true;
        assert_eq!(corp.suggest_key(), "DeutschesInstitut2019");
    }

    #[test]
    fn validates_keys() {
        assert!(SourceEntry::is_valid_key("Knuth1984"));
        assert!(SourceEntry::is_valid_key("a:b.c-d_e"));
        assert!(!SourceEntry::is_valid_key("_a"));
        assert!(!SourceEntry::is_valid_key("a b"));
        assert!(!SourceEntry::is_valid_key("Müller"));
        assert!(!SourceEntry::is_valid_key(""));
    }

    #[test]
    fn missing_required_fields() {
        let e = entry(
            SourceType::Website,
            &[(SourceField::Title, "x"), (SourceField::Url, "  ")],
        );
        assert_eq!(
            e.missing_required(),
            vec![SourceField::Url, SourceField::Accessed]
        );
    }
}
