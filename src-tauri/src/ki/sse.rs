//! Zerlegt die Server-Sent-Events einer gestreamten `/chat/completions`-Antwort
//! (OpenAI-Format) in Textstücke.

use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
pub enum SseItem {
    /// Nächstes Stück der Antwort.
    Delta(String),
    /// `data: [DONE]`
    Done,
    /// Fehlermeldung des Servers mitten im Stream.
    Error(String),
}

/// Puffert Bytes, bis eine Zeile vollständig ist (Netzwerk-Chunks können mitten in einer Zeile
/// oder einem UTF-8-Zeichen enden).
#[derive(Default)]
pub struct SseParser {
    buf: Vec<u8>,
}

impl SseParser {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<SseItem> {
        self.buf.extend_from_slice(chunk);
        let mut items = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            if let Some(item) = parse_line(line.trim_end_matches(['\n', '\r'])) {
                items.push(item);
            }
        }
        items
    }

    /// Rest ohne abschließenden Zeilenumbruch.
    pub fn finish(&mut self) -> Option<SseItem> {
        let rest = std::mem::take(&mut self.buf);
        let line = String::from_utf8_lossy(&rest);
        parse_line(line.trim())
    }
}

fn parse_line(line: &str) -> Option<SseItem> {
    let data = line.strip_prefix("data:")?.trim();
    if data.is_empty() {
        return None;
    }
    if data == "[DONE]" {
        return Some(SseItem::Done);
    }
    let value: Value = serde_json::from_str(data).ok()?;
    if let Some(err) = value.get("error") {
        return Some(SseItem::Error(error_text(err)));
    }
    // Der letzte Chunk trägt nur Verbrauchsdaten und keine `choices`.
    let text = value
        .get("choices")?
        .get(0)?
        .get("delta")?
        .get("content")?
        .as_str()?;
    (!text.is_empty()).then(|| SseItem::Delta(text.to_string()))
}

/// Liest eine Fehlermeldung aus `{"error": {"message": …}}`, `{"error": "…"}`,
/// `{"message": …}` oder `{"detail": …}`.
pub fn error_text(value: &Value) -> String {
    if let Some(s) = value.as_str() {
        return s.to_string();
    }
    for key in ["message", "detail", "error"] {
        if let Some(inner) = value.get(key) {
            let text = error_text(inner);
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_deltas_und_done() {
        let mut p = SseParser::default();
        let items = p.push(
            b"data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n\
              data: {\"choices\":[{\"delta\":{\"content\":\"\\\\sum\"}}]}\n\n\
              data: {\"choices\":[],\"usage\":{\"total_tokens\":5}}\n\n\
              data: [DONE]\n\n",
        );
        assert_eq!(items, vec![SseItem::Delta("\\sum".into()), SseItem::Done]);
    }

    #[test]
    fn zeilen_und_utf8_ueber_chunk_grenzen() {
        let mut p = SseParser::default();
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"Grüße\"}}]}\r\n".as_bytes();
        let split = line.iter().position(|&b| b == 0xC3).unwrap() + 1; // mitten im „ü“
        assert!(p.push(&line[..split]).is_empty());
        assert_eq!(p.push(&line[split..]), vec![SseItem::Delta("Grüße".into())]);
    }

    #[test]
    fn fehler_im_stream() {
        let mut p = SseParser::default();
        let items = p.push(b"data: {\"error\":{\"message\":\"Modell nicht da\"}}\n");
        assert_eq!(items, vec![SseItem::Error("Modell nicht da".into())]);
    }

    #[test]
    fn rest_ohne_zeilenumbruch() {
        let mut p = SseParser::default();
        assert!(p.push(b": kommentar\ndata: [DONE]").is_empty());
        assert_eq!(p.finish(), Some(SseItem::Done));
    }
}
