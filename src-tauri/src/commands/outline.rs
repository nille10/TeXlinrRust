//! Gliederung, Spalten, Zwischenablage und Suche (Java: `OutlineController`, `EditController`,
//! `ColumnController`, `ContentSearch`).

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use texlinr_core::formats::clipboard;
use texlinr_core::latex::bibtex;
use texlinr_core::model::{ColumnId, ColumnType, ColumnValue, NodeId};
use texlinr_core::outline_ops::{top_level, History, Outcome};
use texlinr_core::search::{self, SearchResult};

use crate::commands::project::refresh_title;
use crate::error::{AppError, AppResult};
use crate::session::{OutlineUpdate, Session, Snapshot};
use crate::state::AppState;

/// Höchstlänge eines Titels oder Spaltenwerts aus der Oberfläche (Schutz vor Unsinn).
const MAX_TITLE: usize = 10_000;
/// Höchstlänge einer Notiz (10 MB).
const MAX_CONTENT: usize = 10 * 1024 * 1024;

fn check_len(text: &str, max: usize) -> AppResult<()> {
    if text.len() > max {
        return Err(AppError::Invalid("Der Text ist zu lang.".into()));
    }
    Ok(())
}

fn outline_command(
    app: &AppHandle,
    state: &AppState,
    f: impl FnOnce(&mut Session, bool) -> Outcome,
) -> AppResult<OutlineUpdate> {
    let select_after_delete = state.settings().select_after_delete;
    let update = state.with_session(|s| Ok(f(s, select_after_delete)).map(|o| s.apply(o)))?;
    refresh_title(app, state);
    Ok(update)
}

#[tauri::command]
pub fn outline_add_root(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.new_root_entry(&mut s.project, &selection)
    })
}

#[tauri::command]
pub fn outline_add_sibling(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.new_entry(&mut s.project, &selection)
    })
}

#[tauri::command]
pub fn outline_add_child(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.new_child_entry(&mut s.project, &selection)
    })
}

#[tauri::command]
pub fn outline_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, select_after| {
        s.history.delete(&mut s.project, &selection, select_after)
    })
}

#[tauri::command]
pub fn outline_promote(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.promote(&mut s.project, &selection)
    })
}

#[tauri::command]
pub fn outline_demote(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.demote(&mut s.project, &selection)
    })
}

/// Drag & Drop: `index` = Einfügeposition, `None` = auf den Eintrag (als letztes Kind).
#[tauri::command]
pub fn outline_move(
    app: AppHandle,
    state: State<'_, AppState>,
    nodes: Vec<NodeId>,
    target: NodeId,
    index: Option<usize>,
) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| {
        s.history.move_nodes(&mut s.project, &nodes, target, index)
    })
}

#[tauri::command]
pub fn history_undo(app: AppHandle, state: State<'_, AppState>) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| s.history.undo(&mut s.project))
}

#[tauri::command]
pub fn history_redo(app: AppHandle, state: State<'_, AppState>) -> AppResult<OutlineUpdate> {
    outline_command(&app, &state, |s, _| s.history.redo(&mut s.project))
}

/// Welche Befehle mit der aktuellen Auswahl möglich sind (Java: `canPromoteSelected` usw.).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abilities {
    pub promote: bool,
    pub demote: bool,
    pub add_child: bool,
}

#[tauri::command]
pub fn outline_abilities(
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<Abilities> {
    state.with_session(|s| {
        Ok(Abilities {
            promote: History::can_promote(&s.project, &selection),
            demote: History::can_demote(&s.project, &selection),
            add_child: History::can_add_child(&s.project, &selection),
        })
    })
}

/// Titel eines Eintrags (Bearbeiten im Baum). Liefert, ob der Titel eine Warnung braucht.
#[tauri::command]
pub fn node_set_title(
    app: AppHandle,
    state: State<'_, AppState>,
    id: NodeId,
    title: String,
) -> AppResult<Snapshot> {
    check_len(&title, MAX_TITLE)?;
    let result = state.with_session(|s| {
        let node = s
            .project
            .root
            .find_mut(id)
            .ok_or_else(|| AppError::Invalid("Eintrag nicht gefunden.".into()))?;
        if node.title != title {
            node.title = title;
            s.dirty = true;
        }
        Ok(s.snapshot())
    });
    refresh_title(&app, &state);
    result
}

/// Titel des Dokuments (Kopf der Gliederung, ADR-005).
#[tauri::command]
pub fn document_set_title(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
) -> AppResult<Snapshot> {
    check_len(&title, MAX_TITLE)?;
    let result = state.with_session(|s| {
        if s.project.root.title != title {
            s.project.root.title = title;
            s.dirty = true;
        }
        Ok(s.snapshot())
    });
    refresh_title(&app, &state);
    result
}

/// Notiztext eines Eintrags. Wird von der Oberfläche entprellt gesendet; liefert nur den
/// Dirty-Status, damit nicht bei jedem Tastendruck die ganze Gliederung übertragen wird.
#[tauri::command]
pub fn node_set_content(
    app: AppHandle,
    state: State<'_, AppState>,
    id: NodeId,
    content: String,
) -> AppResult<bool> {
    check_len(&content, MAX_CONTENT)?;
    let result = state.with_session(|s| {
        let node = s
            .project
            .root
            .find_mut(id)
            .ok_or_else(|| AppError::Invalid("Eintrag nicht gefunden.".into()))?;
        if node.content != content {
            node.content = content;
            s.dirty = true;
        }
        Ok(s.dirty)
    });
    refresh_title(&app, &state);
    result
}

/// Neue Spalte (Java: `addColumn`: Titel getrimmt, leer wird zu „Spalte“).
#[tauri::command]
pub fn column_add(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    column_type: ColumnType,
) -> AppResult<Snapshot> {
    check_len(&title, MAX_TITLE)?;
    let result = state.with_session(|s| {
        let trimmed = texlinr_core::java::trim(&title);
        let title = if trimmed.is_empty() {
            "Spalte"
        } else {
            trimmed
        };
        s.project.add_column(title, column_type);
        s.dirty = true;
        Ok(s.snapshot())
    });
    refresh_title(&app, &state);
    result
}

#[tauri::command]
pub fn column_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    id: ColumnId,
    title: String,
) -> AppResult<Snapshot> {
    check_len(&title, MAX_TITLE)?;
    let result = state.with_session(|s| {
        let capped = texlinr_core::model::columns::cap_title(&title).to_string();
        let column = s
            .project
            .columns
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| AppError::Invalid("Spalte nicht gefunden.".into()))?;
        if column.title != capped {
            column.title = capped;
            s.dirty = true;
        }
        Ok(s.snapshot())
    });
    refresh_title(&app, &state);
    result
}

#[tauri::command]
pub fn column_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: ColumnId,
) -> AppResult<Snapshot> {
    let result = state.with_session(|s| {
        if s.project.remove_column(id).is_some() {
            s.dirty = true;
        }
        Ok(s.snapshot())
    });
    refresh_title(&app, &state);
    result
}

/// Wert einer Zelle. Der Typ muss zur Spalte passen.
#[tauri::command]
pub fn column_set_value(
    app: AppHandle,
    state: State<'_, AppState>,
    column: ColumnId,
    node: NodeId,
    value: ColumnValue,
) -> AppResult<bool> {
    if let ColumnValue::Text(t) = &value {
        check_len(t, MAX_TITLE)?;
    }
    let result = state.with_session(|s| {
        let col = s
            .project
            .column(column)
            .ok_or_else(|| AppError::Invalid("Spalte nicht gefunden.".into()))?;
        let fits = matches!(
            (col.column_type, &value),
            (ColumnType::Checkbox, ColumnValue::Bool(_))
                | (ColumnType::Textfield, ColumnValue::Text(_))
        );
        if !fits {
            return Err(AppError::Invalid("Wert passt nicht zur Spalte.".into()));
        }
        let n = s
            .project
            .root
            .find_mut(node)
            .ok_or_else(|| AppError::Invalid("Eintrag nicht gefunden.".into()))?;
        if n.values.get(&column) != Some(&value) {
            n.values.insert(column, value);
            s.dirty = true;
        }
        Ok(s.dirty)
    });
    refresh_title(&app, &state);
    result
}

fn copy_selection(app: &AppHandle, s: &Session, selection: &[NodeId]) -> AppResult<bool> {
    let ids = top_level(&s.project.root, selection);
    let nodes: Vec<_> = ids
        .iter()
        .filter_map(|id| s.project.root.find(*id))
        .collect();
    if nodes.is_empty() {
        return Ok(false);
    }
    let xml = clipboard::serialize(&nodes, &s.project);
    app.clipboard()
        .write_text(xml)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(true)
}

/// Kopiert die gewählten Einträge (ohne Nachfahren gewählter Einträge doppelt).
#[tauri::command]
pub fn outline_copy(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<bool> {
    state.with_session(|s| copy_selection(&app, s, &selection))
}

/// Ausschneiden = Kopieren + Löschen (Java: `EditController.cut`).
#[tauri::command]
pub fn outline_cut(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<Option<OutlineUpdate>> {
    let copied = state.with_session(|s| copy_selection(&app, s, &selection))?;
    if !copied {
        return Ok(None);
    }
    let mut update = outline_command(&app, &state, |s, select_after| {
        s.history.delete(&mut s.project, &selection, select_after)
    })?;
    // Java leert nach dem Ausschneiden die Auswahl.
    update.outcome.selection = Some(Vec::new());
    Ok(Some(update))
}

/// Einfügen aus der Zwischenablage. Fremder Text wird ignoriert.
#[tauri::command]
pub fn outline_paste(
    app: AppHandle,
    state: State<'_, AppState>,
    selection: Vec<NodeId>,
) -> AppResult<Option<OutlineUpdate>> {
    let Ok(text) = app.clipboard().read_text() else {
        return Ok(None);
    };
    let update = state.with_session(|s| {
        let pasted = clipboard::deserialize(&text, &s.project);
        if pasted.nodes.is_empty() {
            return Ok(None);
        }
        let added_columns = !pasted.new_columns.is_empty();
        s.project.columns.extend(pasted.new_columns);
        let outcome = s.history.paste(&mut s.project, pasted.nodes, &selection);
        if added_columns {
            s.dirty = true;
        }
        Ok(Some(s.apply(outcome)))
    })?;
    refresh_title(&app, &state);
    Ok(update)
}

#[tauri::command]
pub fn outline_search(state: State<'_, AppState>, query: String) -> AppResult<SearchResult> {
    check_len(&query, MAX_TITLE)?;
    state.with_session(|s| Ok(search::search(&s.project.root, &query)))
}

#[derive(Serialize)]
pub struct CompletionItem {
    pub insert: String,
    pub detail: String,
}

#[derive(Serialize)]
pub struct CompletionItems {
    pub figures: Vec<CompletionItem>,
    pub citations: Vec<CompletionItem>,
}

/// Vorschläge für `\fig:` und `\cite:` (Java: `MainWindow`, `setCompletionSources`).
#[tauri::command]
pub fn completion_items(state: State<'_, AppState>) -> AppResult<CompletionItems> {
    state.with_session(|s| {
        let figures = s
            .images
            .iter()
            .filter(|e| e.meta.label.contains(':'))
            .map(|e| CompletionItem {
                insert: e.meta.label.clone(),
                detail: if texlinr_core::java::is_blank(&e.meta.caption) {
                    e.meta.file_name.clone()
                } else {
                    e.meta.caption.clone()
                },
            })
            .collect();
        let citations = bibtex::usable(&s.project.sources)
            .into_iter()
            .map(|src| {
                use texlinr_core::model::SourceField;
                let title =
                    texlinr_core::java::strip(src.get(SourceField::Title)).replace('\n', " ");
                let year = texlinr_core::java::strip(src.get(SourceField::Year));
                CompletionItem {
                    insert: src.key.clone(),
                    detail: if year.is_empty() {
                        title
                    } else {
                        format!("{title} ({year})")
                    },
                }
            })
            .collect();
        Ok(CompletionItems { figures, citations })
    })
}
