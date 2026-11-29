//! Natives Menü (ersetzt `view.Menubar`).
//!
//! Einträge, deren Funktion erst in Phase D migriert wird, sind angelegt, aber deaktiviert.
//! So ist die spätere Struktur sichtbar, ohne dass Platzhalter-Funktionen ausgelöst werden.
//! Ein ausgewählter Eintrag wird als Event `menu` mit seiner ID an das Frontend gesendet.

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

pub const EVENT: &str = "menu";

fn item<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    text: &str,
    accelerator: Option<&str>,
    enabled: bool,
) -> tauri::Result<tauri::menu::MenuItem<R>> {
    let mut b = MenuItemBuilder::with_id(id, text).enabled(enabled);
    if let Some(acc) = accelerator {
        b = b.accelerator(acc);
    }
    b.build(app)
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    // Phase D: Datei- und Gliederungsfunktionen werden mit ihrer Migration aktiviert.
    const LATER: bool = false;

    let file = SubmenuBuilder::new(app, "Datei")
        .item(&item(
            app,
            "project.new",
            "Neues Projekt…",
            Some("CmdOrCtrl+N"),
            LATER,
        )?)
        .item(&item(
            app,
            "project.open",
            "Projekt öffnen…",
            Some("CmdOrCtrl+O"),
            LATER,
        )?)
        .item(&item(
            app,
            "project.import",
            "Importieren (XML/JSON)…",
            None,
            LATER,
        )?)
        .separator()
        .item(&item(
            app,
            "project.save",
            "Speichern",
            Some("CmdOrCtrl+S"),
            LATER,
        )?)
        .item(&item(
            app,
            "project.saveAs",
            "Speichern unter…",
            Some("CmdOrCtrl+Shift+S"),
            LATER,
        )?)
        .item(&item(
            app,
            "project.exportLegacy",
            "Exportieren als XML/JSON…",
            None,
            LATER,
        )?)
        .separator()
        .item(&item(
            app,
            "export.tex",
            "Export als LaTeX…",
            Some("CmdOrCtrl+L"),
            LATER,
        )?)
        .item(&item(
            app,
            "export.pdf",
            "Export als PDF…",
            Some("CmdOrCtrl+E"),
            LATER,
        )?)
        .separator()
        .item(&item(
            app,
            "app.quit",
            "Beenden",
            Some("CmdOrCtrl+Q"),
            true,
        )?)
        .build()?;

    // Die vordefinierten Einträge sorgen dafür, dass Kopieren/Einfügen in Textfeldern
    // (vor allem unter macOS) über das Menü und die Standardkürzel funktioniert.
    let edit = SubmenuBuilder::new(app, "Bearbeiten")
        .item(&PredefinedMenuItem::undo(app, Some("Rückgängig"))?)
        .item(&PredefinedMenuItem::redo(app, Some("Wiederholen"))?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, Some("Ausschneiden"))?)
        .item(&PredefinedMenuItem::copy(app, Some("Kopieren"))?)
        .item(&PredefinedMenuItem::paste(app, Some("Einfügen"))?)
        .item(&PredefinedMenuItem::select_all(
            app,
            Some("Alles auswählen"),
        )?)
        .separator()
        .item(&item(
            app,
            "column.add",
            "Spalte hinzufügen…",
            Some("CmdOrCtrl+Shift+N"),
            LATER,
        )?)
        .build()?;

    let outline = SubmenuBuilder::new(app, "Gliederung")
        .item(&item(
            app,
            "outline.addSibling",
            "Neuer Eintrag",
            Some("CmdOrCtrl+W"),
            LATER,
        )?)
        .item(&item(
            app,
            "outline.addChild",
            "Neuer Untereintrag",
            Some("CmdOrCtrl+Shift+Enter"),
            LATER,
        )?)
        .item(&item(
            app,
            "outline.addRoot",
            "Neuer Root-Eintrag",
            Some("CmdOrCtrl+Shift+R"),
            LATER,
        )?)
        .item(&item(
            app,
            "outline.delete",
            "Eintrag löschen",
            None,
            LATER,
        )?)
        .separator()
        .item(&item(
            app,
            "outline.promote",
            "Eintrag ausrücken",
            Some("CmdOrCtrl+Left"),
            LATER,
        )?)
        .item(&item(
            app,
            "outline.demote",
            "Eintrag einrücken",
            Some("CmdOrCtrl+Right"),
            LATER,
        )?)
        .build()?;

    let view = SubmenuBuilder::new(app, "Ansicht")
        .item(&item(
            app,
            "view.tree",
            "Gliederung",
            Some("CmdOrCtrl+1"),
            true,
        )?)
        .item(&item(
            app,
            "view.images",
            "Bilder",
            Some("CmdOrCtrl+2"),
            true,
        )?)
        .item(&item(
            app,
            "view.formalities",
            "Formalitäten",
            Some("CmdOrCtrl+3"),
            true,
        )?)
        .item(&item(
            app,
            "view.sources",
            "Quellen",
            Some("CmdOrCtrl+4"),
            true,
        )?)
        .separator()
        .item(&item(
            app,
            "view.togglePreview",
            "PDF-Vorschau ein/aus",
            None,
            true,
        )?)
        .separator()
        .item(&item(
            app,
            "outline.expandAll",
            "Alles auf-/zuklappen",
            Some("CmdOrCtrl+Alt+Enter"),
            LATER,
        )?)
        .item(&item(app, "build", "PDF bauen", Some("F5"), LATER)?)
        .build()?;

    let settings = SubmenuBuilder::new(app, "Einstellungen")
        .item(&item(
            app,
            "settings.open",
            "Einstellungen…",
            Some("CmdOrCtrl+,"),
            true,
        )?)
        .build()?;

    let help = SubmenuBuilder::new(app, "Hilfe")
        .item(&item(app, "help.manual", "Benutzerhandbuch", None, true)?)
        .build()?;

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut menu = MenuBuilder::new(app);
    #[cfg(target_os = "macos")]
    {
        let app_menu = SubmenuBuilder::new(app, "TeXlinr")
            .item(&PredefinedMenuItem::about(app, Some("Über TeXlinr"), None)?)
            .separator()
            .item(&PredefinedMenuItem::hide(app, Some("TeXlinr ausblenden"))?)
            .item(&PredefinedMenuItem::hide_others(
                app,
                Some("Andere ausblenden"),
            )?)
            .separator()
            .item(&PredefinedMenuItem::quit(app, Some("TeXlinr beenden"))?)
            .build()?;
        menu = menu.item(&app_menu);
    }
    menu.items(&[&file, &edit, &outline, &view, &settings, &help])
        .build()
}

/// Leitet Menü-Ereignisse weiter. „Beenden“ und „Handbuch“ erledigt Rust direkt.
pub fn handle<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match id {
        "app.quit" => app.exit(0),
        "help.manual" => {
            use tauri_plugin_opener::OpenerExt;
            if let Err(e) = app
                .opener()
                .open_url(crate::commands::app::MANUAL_URL, None::<&str>)
            {
                tracing::warn!("Handbuch konnte nicht geöffnet werden: {e}");
            }
        }
        other => {
            if let Err(e) = app.emit(EVENT, other) {
                tracing::warn!("Menü-Event konnte nicht gesendet werden: {e}");
            }
        }
    }
}
