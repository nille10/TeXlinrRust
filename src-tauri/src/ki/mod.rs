//! Experimenteller KI-Assistent (Cargo-Feature `ki-chat`).
//!
//! Grundregeln:
//! - Der API-Token liegt nur im Schlüsselspeicher des Betriebssystems und verlässt Rust nie
//!   (die Oberfläche sieht nur `••••abcd`).
//! - Alle Aufrufe an den KI-Dienst laufen hier, nicht in der Oberfläche.
//! - Chat-Inhalte werden weder gespeichert noch geloggt.

mod sse;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::State;

use crate::state::AppState;
use sse::{SseItem, SseParser};

/// Standard: SAIA Academic Cloud der GWDG (OpenAI-kompatibel).
pub const DEFAULT_BASE_URL: &str = "https://chat-ai.academiccloud.de/v1";
pub const DEFAULT_MODEL: &str = "meta-llama-3.1-8b-instruct";
const CONFIG_FILE: &str = "ki.json";
const KEYRING_SERVICE: &str = "TeXlinr";
const KEYRING_USER: &str = "ki-api-token";
/// Obergrenze für alles, was in einer Anfrage mitgeht (Zeichen).
const MAX_REQUEST_CHARS: usize = 200_000;

const SYSTEM_PROMPT: &str = "Du bist der KI-Assistent von TeXlinr, einem Outliner für \
wissenschaftliche Arbeiten mit LaTeX. Der Nutzer fügt deine LaTeX-Ausschnitte in den Text eines \
Kapitels ein; Präambel und Dokumentrahmen erzeugt TeXlinr selbst.\n\
- Antworte auf Deutsch, kurz und präzise.\n\
- Gib jede Formel in genau einem Markdown-Codeblock mit der Sprache latex aus, abgesetzt in \
\\[ … \\] (mehrzeilig in \\begin{align*} … \\end{align*}).\n\
- Schreibe NIE \\documentclass, \\usepackage, \\begin{document} oder \\end{document}. Nur den \
Ausschnitt.\n\
- Jede geöffnete Umgebung schließt du wieder (\\begin{lstlisting} … \\end{lstlisting}).\n\
- Außerhalb der Codeblöcke keine Formeln in $$ … $$; kurze Symbole im Satz als $x$.\n\
- Ist eine Eingabe unklar, triff eine sinnvolle Annahme und nenne sie in einem Satz, oder frag nach.\n\
- Erfinde keine Quellen, Zitate oder Fakten.\n\
\n\
Beispiel für eine Antwort:\n\
```latex\n\
\\[ N(t) = \\frac{K}{1 + A e^{-rt}} \\]\n\
```\n\
Annahme: $A$ ist eine Konstante aus dem Anfangswert.";

// ── Fehler ──────────────────────────────────────────────────────────────────

/// Fehler des Assistenten, als `{ code, message }` an die Oberfläche.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct KiError {
    pub code: &'static str,
    pub message: String,
}

impl KiError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        KiError {
            code,
            message: message.into(),
        }
    }
}

type KiResult<T> = Result<T, KiError>;

// ── Einstellungen (ohne Token) ──────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct KiConfig {
    pub base_url: String,
    pub model: String,
}

impl Default for KiConfig {
    fn default() -> Self {
        KiConfig {
            base_url: DEFAULT_BASE_URL.into(),
            model: DEFAULT_MODEL.into(),
        }
    }
}

impl KiConfig {
    /// Prüft und vereinheitlicht die Werte (Adresse ohne abschließenden `/`).
    fn normalized(self) -> KiResult<Self> {
        let base_url = self.base_url.trim().trim_end_matches('/').to_string();
        let local = ["http://localhost", "http://127.0.0.1"]
            .iter()
            .any(|p| base_url.starts_with(p));
        if !(base_url.starts_with("https://") || local) || base_url.len() > 500 {
            return Err(KiError::new(
                "invalid_config",
                "Die API-Adresse muss mit https:// beginnen.",
            ));
        }
        let model = self.model.trim().to_string();
        if model.is_empty() || model.len() > 200 {
            return Err(KiError::new("invalid_config", "Bitte ein Modell angeben."));
        }
        Ok(KiConfig { base_url, model })
    }
}

fn config_path(dir: &Path) -> PathBuf {
    dir.join(CONFIG_FILE)
}

fn load_config(dir: &Path) -> KiConfig {
    std::fs::read_to_string(config_path(dir))
        .ok()
        .and_then(|s| serde_json::from_str::<KiConfig>(&s).ok())
        .and_then(|c| c.normalized().ok())
        .unwrap_or_default()
}

fn save_config(dir: &Path, config: &KiConfig) -> KiResult<()> {
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| KiError::new("internal", e.to_string()))?;
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(config_path(dir), json))
        .map_err(|e| {
            KiError::new(
                "internal",
                format!("KI-Einstellungen nicht gespeichert: {e}"),
            )
        })
}

#[tauri::command]
pub fn ki_config_get(state: State<'_, AppState>) -> KiConfig {
    load_config(&state.config_dir)
}

#[tauri::command]
pub fn ki_config_set(state: State<'_, AppState>, config: KiConfig) -> KiResult<KiConfig> {
    let config = config.normalized()?;
    save_config(&state.config_dir, &config)?;
    Ok(config)
}

// ── Token im Schlüsselspeicher ──────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenStatus {
    /// `••••abcd` oder `None`, wenn kein Token hinterlegt ist.
    pub masked: Option<String>,
}

fn entry() -> KiResult<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(keyring_error)
}

fn keyring_error(e: keyring::Error) -> KiError {
    tracing::warn!("Schlüsselspeicher: {e}");
    KiError::new(
        "keyring",
        format!("Der Schlüsselspeicher des Betriebssystems ist nicht erreichbar ({e})."),
    )
}

/// Token aus dem Schlüsselspeicher; `None`, wenn keiner hinterlegt ist.
fn read_token() -> KiResult<Option<String>> {
    match entry()?.get_password() {
        Ok(t) => Ok(Some(t)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(keyring_error(e)),
    }
}

pub fn mask(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() <= 8 {
        return "••••".into();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{tail}")
}

fn validate_token(token: &str) -> KiResult<String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(KiError::new("invalid_token", "Bitte einen Token eingeben."));
    }
    if token.len() > 4096 || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(KiError::new(
            "invalid_token",
            "Der Token enthält ungültige Zeichen.",
        ));
    }
    Ok(token.to_string())
}

#[tauri::command]
pub fn ki_token_status() -> KiResult<TokenStatus> {
    Ok(TokenStatus {
        masked: read_token()?.as_deref().map(mask),
    })
}

#[tauri::command]
pub fn ki_token_set(token: String) -> KiResult<TokenStatus> {
    let token = validate_token(&token)?;
    entry()?.set_password(&token).map_err(keyring_error)?;
    tracing::info!("KI-Token im Schlüsselspeicher gespeichert");
    Ok(TokenStatus {
        masked: Some(mask(&token)),
    })
}

#[tauri::command]
pub fn ki_token_delete() -> KiResult<TokenStatus> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(TokenStatus { masked: None }),
        Err(e) => Err(keyring_error(e)),
    }
}

// ── Anfragen an den KI-Dienst ───────────────────────────────────────────────

/// Laufende Anfrage: Jede neue Anfrage und „Abbrechen“ erhöhen den Zähler; ein Stream mit
/// älterer Nummer hört dann auf.
#[derive(Default)]
pub struct KiState {
    generation: AtomicU64,
}

fn client() -> KiResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(120))
        .user_agent(concat!("TeXlinr/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| KiError::new("internal", e.to_string()))
}

/// Liest den Token in einem eigenen Thread: manche Schlüsselspeicher blockieren und dürfen
/// nicht im async-Kontext laufen.
async fn require_token() -> KiResult<String> {
    tauri::async_runtime::spawn_blocking(read_token)
        .await
        .map_err(|e| KiError::new("internal", e.to_string()))??
        .ok_or_else(|| {
        KiError::new(
            "no_token",
            "Es ist noch kein API-Token hinterlegt. Bitte unter Einstellungen → KI-Verbindung eintragen.",
        )
    })
}

fn network_error(e: reqwest::Error, base_url: &str) -> KiError {
    tracing::warn!(
        timeout = e.is_timeout(),
        connect = e.is_connect(),
        "KI-Anfrage fehlgeschlagen"
    );
    if e.is_timeout() {
        KiError::new(
            "network",
            "Der KI-Dienst antwortet nicht (Zeitüberschreitung).",
        )
    } else {
        KiError::new(
            "network",
            format!(
                "Keine Verbindung zu {base_url}. Bitte Internetverbindung und API-Adresse prüfen."
            ),
        )
    }
}

/// Wandelt eine Fehlerantwort (Status ≠ 2xx) in eine verständliche Meldung um.
async fn status_error(response: reqwest::Response) -> KiError {
    let status = response.status().as_u16();
    let reset = response
        .headers()
        .get("ratelimit-reset")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    let body = response.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .map(|v| sse::error_text(&v))
        .unwrap_or_else(|_| body.chars().take(300).collect());
    tracing::warn!(status, "KI-Dienst meldet Fehler");
    describe_status(status, reset, detail.trim())
}

pub fn describe_status(status: u16, reset: Option<u64>, detail: &str) -> KiError {
    match status {
        401 | 403 => KiError::new(
            "invalid_token",
            "Der API-Token wurde abgelehnt. Bitte unter Einstellungen → KI-Verbindung prüfen.",
        ),
        429 => KiError::new(
            "rate_limit",
            match reset {
                Some(s) => format!("Zu viele Anfragen. Bitte in {s} Sekunden erneut versuchen."),
                None => "Zu viele Anfragen. Bitte kurz warten und erneut versuchen.".into(),
            },
        ),
        404 => KiError::new(
            "not_found",
            if detail.is_empty() {
                "Adresse oder Modell nicht gefunden. Bitte die KI-Verbindung prüfen.".into()
            } else {
                format!("Adresse oder Modell nicht gefunden: {detail}")
            },
        ),
        _ => KiError::new(
            "http",
            if detail.is_empty() {
                format!("Der KI-Dienst meldet einen Fehler (HTTP {status}).")
            } else {
                format!("Der KI-Dienst meldet einen Fehler (HTTP {status}): {detail}")
            },
        ),
    }
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
}

/// Verfügbare Modelle (`GET {base}/models`).
#[tauri::command]
pub async fn ki_models(state: State<'_, AppState>) -> KiResult<Vec<String>> {
    let config = load_config(&state.config_dir);
    let token = require_token().await?;
    let response = client()?
        .get(format!("{}/models", config.base_url))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| network_error(e, &config.base_url))?;
    if !response.status().is_success() {
        return Err(status_error(response).await);
    }
    let list: ModelList = response
        .json()
        .await
        .map_err(|_| KiError::new("http", "Die Modellliste hat ein unerwartetes Format."))?;
    let mut ids: Vec<String> = list.data.into_iter().map(|m| m.id).collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

/// Text aus dem gewählten Eintrag, den die Oberfläche sichtbar anzeigt und mitschickt.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ChatContext {
    pub title: String,
    pub text: String,
    /// `true`: nur die Markierung, sonst der ganze Eintrag.
    pub selection: bool,
    /// Quellen-Schlüssel des Projekts; nur diese darf die KI in \\cite{} verwenden.
    #[serde(default)]
    pub cite_keys: Vec<String>,
}

/// Obergrenze für den Kontext (Zeichen); die Oberfläche begrenzt schon vorher.
const MAX_CONTEXT_CHARS: usize = 20_000;

const CONTEXT_RULES: &str = "Der Nutzer hat Text aus seiner Arbeit als Kontext mitgeschickt.\n\
- Beziehe dich nur darauf. Erfinde keine Quellen, Zitate, Zahlen oder Fakten; formuliere nur aus, \
was im Text steht.\n\
- Lass LaTeX-Befehle unverändert: \\cite{}, \\ref{}, \\label{}, Formeln und Umgebungen.\n\
- Sollst du den Text überarbeiten (glätten, kürzen, übersetzen, ausformulieren, korrigieren), gib \
den vollständigen neuen Text in genau einem Markdown-Codeblock mit der Sprache text aus \
(```text … ```), ohne Einleitung davor; danach höchstens ein kurzer Hinweis.";

/// Höchstens so viele Quellen-Schlüssel gehen mit.
const MAX_CITE_KEYS: usize = 300;

/// Hängt den Kontext sichtbar abgegrenzt vor die letzte Frage.
fn with_context(question: &str, context: &ChatContext) -> KiResult<String> {
    let text = context.text.trim();
    if text.chars().count() > MAX_CONTEXT_CHARS {
        return Err(KiError::new(
            "too_long",
            "Der Kontext ist zu lang. Bitte nur einen Teil des Eintrags markieren.",
        ));
    }
    let what = if context.selection {
        "Markierter Text aus dem Eintrag"
    } else {
        "Text des Eintrags"
    };
    let title = context.title.trim();
    let keys: Vec<&str> = context
        .cite_keys
        .iter()
        .map(|k| k.trim())
        .filter(|k| !k.is_empty() && k.len() <= 200)
        .take(MAX_CITE_KEYS)
        .collect();
    let sources = if keys.is_empty() {
        String::new()
    } else {
        format!(
            "Vorhandene Quellen-Schlüssel (in \\cite{{}} nur diese verwenden): {}\n\n",
            keys.join(", ")
        )
    };
    Ok(format!(
        "{what} „{title}“:\n\"\"\"\n{text}\n\"\"\"\n\n{sources}Frage: {question}"
    ))
}

/// Baut die Nachrichtenliste: System-Prompt plus Verlauf (nur `user`/`assistant`); ein
/// Kontext wird an die letzte Frage gehängt.
pub fn build_messages(
    history: Vec<ChatMessage>,
    context: Option<&ChatContext>,
) -> KiResult<Vec<ChatMessage>> {
    if history.last().map(|m| m.role.as_str()) != Some("user") {
        return Err(KiError::new(
            "invalid",
            "Die letzte Nachricht muss eine Frage sein.",
        ));
    }
    if history
        .iter()
        .any(|m| m.role != "user" && m.role != "assistant")
    {
        return Err(KiError::new("invalid", "Unbekannte Rolle im Verlauf."));
    }
    let total: usize = history.iter().map(|m| m.content.len()).sum();
    if total > MAX_REQUEST_CHARS {
        return Err(KiError::new(
            "too_long",
            "Der Chat ist zu lang für eine Anfrage. Bitte „Neuer Chat“ wählen.",
        ));
    }
    let system = match context {
        Some(_) => format!("{SYSTEM_PROMPT}\n\n{CONTEXT_RULES}"),
        None => SYSTEM_PROMPT.to_string(),
    };
    let mut messages = vec![ChatMessage {
        role: "system".into(),
        content: system,
    }];
    messages.extend(history);
    if let (Some(context), Some(last)) = (context, messages.last_mut()) {
        last.content = with_context(&last.content, context)?;
    }
    Ok(messages)
}

/// Stellt eine Frage und streamt die Antwort Stück für Stück über `on_delta`.
/// Endet mit `Ok(())`, wenn die Antwort vollständig ist oder abgebrochen wurde.
#[tauri::command]
pub async fn ki_chat(
    state: State<'_, AppState>,
    ki: State<'_, KiState>,
    messages: Vec<ChatMessage>,
    context: Option<ChatContext>,
    on_delta: Channel<String>,
) -> KiResult<()> {
    let generation = ki.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let config = load_config(&state.config_dir);
    let messages = build_messages(messages, context.as_ref())?;
    let token = require_token().await?;
    stream_chat(
        &config,
        &token,
        &messages,
        |text| on_delta.send(text).is_ok(),
        || ki.generation.load(Ordering::SeqCst) != generation,
    )
    .await
}

/// Eigentliche Anfrage (ohne Tauri, damit sie testbar ist). `on_text` gibt `false` zurück,
/// wenn niemand mehr zuhört.
async fn stream_chat(
    config: &KiConfig,
    token: &str,
    messages: &[ChatMessage],
    mut on_text: impl FnMut(String) -> bool,
    cancelled: impl Fn() -> bool,
) -> KiResult<()> {
    let body = serde_json::json!({
        "model": config.model,
        "messages": messages,
        "stream": true,
        "temperature": 0.2,
    });
    let response = client()?
        .post(format!("{}/chat/completions", config.base_url))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .map_err(|e| network_error(e, &config.base_url))?;
    if !response.status().is_success() {
        return Err(status_error(response).await);
    }

    let mut parser = SseParser::default();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancelled() {
            return Ok(());
        }
        let chunk = chunk.map_err(|e| network_error(e, &config.base_url))?;
        for item in parser.push(&chunk) {
            match item {
                SseItem::Delta(text) => {
                    if !on_text(text) {
                        return Ok(());
                    }
                }
                SseItem::Done => return Ok(()),
                SseItem::Error(msg) => {
                    return Err(KiError::new("http", format!("Der KI-Dienst meldet: {msg}")))
                }
            }
        }
    }
    match parser.finish() {
        Some(SseItem::Delta(text)) if !cancelled() => {
            on_text(text);
        }
        Some(SseItem::Error(msg)) => {
            return Err(KiError::new("http", format!("Der KI-Dienst meldet: {msg}")))
        }
        _ => {}
    }
    Ok(())
}

/// Bricht die laufende Antwort ab (z. B. „Neuer Chat“ oder Panel schließen).
#[tauri::command]
pub fn ki_cancel(ki: State<'_, KiState>) {
    ki.generation.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maskiert_token() {
        assert_eq!(mask("abcdefghij1234"), "••••1234");
        assert_eq!(mask("kurz"), "••••");
    }

    #[test]
    fn prueft_token() {
        assert_eq!(validate_token("  abc123  ").unwrap(), "abc123");
        assert_eq!(validate_token("").unwrap_err().code, "invalid_token");
        assert_eq!(validate_token("ab c").unwrap_err().code, "invalid_token");
    }

    #[test]
    fn prueft_konfiguration() {
        let c = KiConfig {
            base_url: " https://example.org/v1/ ".into(),
            model: " m ".into(),
        }
        .normalized()
        .unwrap();
        assert_eq!(c.base_url, "https://example.org/v1");
        assert_eq!(c.model, "m");
        let http = KiConfig {
            base_url: "http://example.org/v1".into(),
            model: "m".into(),
        };
        assert_eq!(http.normalized().unwrap_err().code, "invalid_config");
        let local = KiConfig {
            base_url: "http://localhost:11434/v1".into(),
            model: "m".into(),
        };
        assert!(local.normalized().is_ok());
    }

    #[test]
    fn konfiguration_speichern_und_laden() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_config(dir.path()), KiConfig::default());
        let c = KiConfig {
            base_url: "https://api.example.org/v1".into(),
            model: "x".into(),
        };
        save_config(dir.path(), &c).unwrap();
        assert_eq!(load_config(dir.path()), c);
        std::fs::write(config_path(dir.path()), "{kaputt").unwrap();
        assert_eq!(load_config(dir.path()), KiConfig::default());
    }

    #[test]
    fn nachrichten_mit_system_prompt() {
        let msgs = build_messages(
            vec![ChatMessage {
                role: "user".into(),
                content: "Summe".into(),
            }],
            None,
        )
        .unwrap();
        assert_eq!(msgs[0].role, "system");
        assert_eq!(msgs.len(), 2);
        let bad = build_messages(
            vec![ChatMessage {
                role: "system".into(),
                content: "x".into(),
            }],
            None,
        );
        assert!(bad.is_err());
    }

    /// Mini-Server, der eine feste HTTP-Antwort liefert und die Anfrage zurückgibt.
    fn mock_server(response: &'static str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://127.0.0.1:{}/v1",
            listener.local_addr().unwrap().port()
        );
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = vec![0u8; 65536];
            let mut request = Vec::new();
            loop {
                let n = stream.read(&mut buf).unwrap();
                request.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&request);
                if let Some(head_end) = text.find("\r\n\r\n") {
                    let len = text[..head_end]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if request.len() >= head_end + 4 + len {
                        break;
                    }
                }
            }
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        (url, handle)
    }

    fn user(text: &str) -> Vec<ChatMessage> {
        build_messages(
            vec![ChatMessage {
                role: "user".into(),
                content: text.into(),
            }],
            None,
        )
        .unwrap()
    }

    #[test]
    fn streamt_antwort_vom_server() {
        let (url, server) = mock_server(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"```latex\\n\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"\\\\sum\"}}]}\n\n\
             data: [DONE]\n\n",
        );
        let config = KiConfig {
            base_url: url,
            model: "test-modell".into(),
        };
        let mut out = String::new();
        tauri::async_runtime::block_on(stream_chat(
            &config,
            "geheim",
            &user("Summe"),
            |t| {
                out.push_str(&t);
                true
            },
            || false,
        ))
        .unwrap();
        assert_eq!(out, "```latex\n\\sum");
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v1/chat/completions"));
        assert!(
            request.contains("authorization: Bearer geheim")
                || request.contains("Authorization: Bearer geheim")
        );
        assert!(request.contains("\"model\":\"test-modell\""));
        assert!(request.contains("\"stream\":true"));
    }

    #[test]
    fn meldet_ungueltigen_token() {
        let (url, server) = mock_server(
            "HTTP/1.1 401 Unauthorized\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
        );
        let config = KiConfig {
            base_url: url,
            model: "m".into(),
        };
        let err = tauri::async_runtime::block_on(stream_chat(
            &config,
            "falsch",
            &user("x"),
            |_| true,
            || false,
        ))
        .unwrap_err();
        assert_eq!(err.code, "invalid_token");
        server.join().unwrap();
    }

    #[test]
    fn meldet_fehlende_verbindung() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let config = KiConfig {
            base_url: format!("http://127.0.0.1:{port}/v1"),
            model: "m".into(),
        };
        let err = tauri::async_runtime::block_on(stream_chat(
            &config,
            "t",
            &user("x"),
            |_| true,
            || false,
        ))
        .unwrap_err();
        assert_eq!(err.code, "network");
    }

    #[test]
    fn kontext_haengt_an_der_letzten_frage() {
        let ctx = ChatContext {
            title: "Theoreme".into(),
            text: "Satz 1: \\cite{a}".into(),
            selection: false,
            cite_keys: vec!["a".into(), "b".into()],
        };
        let msgs = build_messages(
            vec![
                ChatMessage {
                    role: "user".into(),
                    content: "alt".into(),
                },
                ChatMessage {
                    role: "assistant".into(),
                    content: "a".into(),
                },
                ChatMessage {
                    role: "user".into(),
                    content: "Glätten bitte".into(),
                },
            ],
            Some(&ctx),
        )
        .unwrap();
        assert!(msgs[0].content.contains("Kontext"));
        assert_eq!(msgs[1].content, "alt");
        let last = &msgs[3].content;
        assert!(last.starts_with("Text des Eintrags „Theoreme“"));
        assert!(last.contains("Satz 1: \\cite{a}"));
        assert!(last.contains("Quellen-Schlüssel (in \\cite{} nur diese verwenden): a, b"));
        assert!(last.ends_with("Frage: Glätten bitte"));

        let long = ChatContext {
            text: "x".repeat(MAX_CONTEXT_CHARS + 1),
            ..ctx
        };
        let err = build_messages(
            vec![ChatMessage {
                role: "user".into(),
                content: "q".into(),
            }],
            Some(&long),
        )
        .unwrap_err();
        assert_eq!(err.code, "too_long");
    }

    #[test]
    fn verstaendliche_fehler() {
        assert_eq!(describe_status(401, None, "").code, "invalid_token");
        let rl = describe_status(429, Some(12), "");
        assert_eq!(rl.code, "rate_limit");
        assert!(rl.message.contains("12 Sekunden"));
        assert!(describe_status(500, None, "kaputt")
            .message
            .contains("kaputt"));
    }
}
