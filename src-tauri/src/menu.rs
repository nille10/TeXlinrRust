//! Natives Menü (ersetzt `view.Menubar`).
//!
//! Ein ausgewählter Eintrag wird als Event `menu` mit seiner ID an das Frontend gesendet, das
//! ihn wie das Tastenkürzel ausführt.
//!
//! Tastenkürzel, die in Textfeldern eine eigene Bedeutung haben (Entf, Rücktaste, Enter,
//! Strg+Pfeil, Kopieren/Einfügen), stehen bewusst nicht im Menü: ein Menükürzel würde sie
//! dem Textfeld wegnehmen. Die Gliederung behandelt sie selbst, wenn sie den Fokus hat – wie in
//! der Java-Version, wo sie an den Baum gebunden waren.

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

pub const EVENT: &str = "menu";

fn item<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    text: &str,
    accelerator: Option<&str>,
) -> tauri::Result<tauri::menu::MenuItem<R>> {
    let mut b = MenuItemBuilder::with_id(id, text);
    if let Some(acc) = accelerator {
        b = b.accelerator(acc);
    }
    b.build(app)
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let mut file = SubmenuBuilder::new(app, "Datei")
        .item(&item(
            app,
            "project.new",
            "Neues Projekt…",
            Some("CmdOrCtrl+N"),
        )?)
        .item(&item(
            app,
            "project.open",
            "Projekt öffnen…",
            Some("CmdOrCtrl+O"),
        )?)
        .item(&item(
            app,
            "project.import",
            "Importieren (TeXlinr 1.x)…",
            None,
        )?)
        .item(&item(
            app,
            "project.importTex",
            "LaTeX-Datei importieren (.tex)…",
            None,
        )?)
        .separator()
        .item(&item(
            app,
            "project.save",
            "Speichern",
            Some("CmdOrCtrl+S"),
        )?)
        .item(&item(
            app,
            "project.saveAs",
            "Speichern unter…",
            Some("CmdOrCtrl+Shift+S"),
        )?)
        .item(&item(
            app,
            "project.exportXml",
            "Für TeXlinr 1.x exportieren (XML)…",
            None,
        )?)
        .item(&item(
            app,
            "project.exportJson",
            "Für TeXlinr 1.x exportieren (JSON)…",
            None,
        )?)
        .separator()
        .item(&item(
            app,
            "export.tex",
            "Export als LaTeX…",
            Some("CmdOrCtrl+L"),
        )?)
        .item(&item(
            app,
            "export.pdf",
            "Export als PDF…",
            Some("CmdOrCtrl+E"),
        )?)
        .separator()
        .item(&item(app, "project.close", "Projekt schließen", None)?);
    // Unter macOS steht „Beenden“ im App-Menü.
    if !cfg!(target_os = "macos") {
        file = file
            .separator()
            .item(&item(app, "app.quit", "Beenden", Some("CmdOrCtrl+Q"))?);
    }
    let file = file.build()?;

    // Ausschneiden/Kopieren/Einfügen/Alles auswählen bleiben die Systemeinträge: so arbeiten
    // sie in Textfeldern wie gewohnt. In der Gliederung lösen sie die Ereignisse
    // copy/cut/paste aus, die das Frontend für Einträge verwendet.
    let edit = SubmenuBuilder::new(app, "Bearbeiten")
        .item(&item(app, "edit.undo", "Rückgängig", Some("CmdOrCtrl+Z"))?)
        .item(&item(app, "edit.redo", "Wiederholen", Some("CmdOrCtrl+Y"))?)
        .separator()
        .item(&item(
            app,
            "column.add",
            "Spalte hinzufügen…",
            Some("CmdOrCtrl+Shift+N"),
        )?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, Some("Ausschneiden"))?)
        .item(&PredefinedMenuItem::copy(app, Some("Kopieren"))?)
        .item(&PredefinedMenuItem::paste(app, Some("Einfügen"))?)
        .item(&PredefinedMenuItem::select_all(
            app,
            Some("Alles auswählen"),
        )?)
        .separator()
        .item(&item(app, "search.open", "Suchen (2× Umschalt)", None)?)
        .build()?;

    let outline = SubmenuBuilder::new(app, "Gliederung")
        .item(&item(
            app,
            "outline.addSibling",
            "Neuer Eintrag",
            Some("Ctrl+W"),
        )?)
        .item(&item(app, "outline.addChild", "Neuer Untereintrag", None)?)
        .item(&item(
            app,
            "outline.addRoot",
            "Neuer Root-Eintrag",
            Some("Ctrl+Shift+R"),
        )?)
        .item(&item(app, "outline.delete", "Eintrag löschen", None)?)
        .separator()
        .item(&item(app, "outline.promote", "Eintrag ausrücken", None)?)
        .item(&item(app, "outline.demote", "Eintrag einrücken", None)?)
        .separator()
        .item(&item(app, "outline.rename", "Eintrag umbenennen", None)?)
        .build()?;

    let view = SubmenuBuilder::new(app, "Ansicht")
        .item(&item(app, "view.tree", "Gliederung", Some("CmdOrCtrl+1"))?)
        .item(&item(app, "view.images", "Bilder", Some("CmdOrCtrl+2"))?)
        .item(&item(
            app,
            "view.formalities",
            "Formalitäten",
            Some("CmdOrCtrl+3"),
        )?)
        .item(&item(app, "view.sources", "Quellen", Some("CmdOrCtrl+4"))?)
        .separator()
        .item(&item(
            app,
            "outline.toggle",
            "Eintrag auf-/zuklappen",
            None,
        )?)
        .item(&item(app, "outline.expandAll", "Alles aufklappen", None)?)
        .item(&item(app, "outline.collapseAll", "Alles zuklappen", None)?)
        .separator()
        .item(&item(
            app,
            "view.togglePreview",
            "PDF-Vorschau ein/aus",
            None,
        )?)
        .item(&item(
            app,
            "view.showInPdf",
            "Im PDF zeigen",
            Some("CmdOrCtrl+J"),
        )?)
        .item(&item(app, "build", "PDF bauen", Some("F5"))?)
        .build()?;

    let settings = SubmenuBuilder::new(app, "Einstellungen")
        .item(&item(
            app,
            "settings.open",
            "Einstellungen…",
            Some("CmdOrCtrl+,"),
        )?)
        .build()?;

    let help = SubmenuBuilder::new(app, "Hilfe")
        .item(&item(app, "help.manual", "Benutzerhandbuch", None)?)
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
            // Eigener Eintrag statt des Systemeintrags, damit vorher nach ungespeicherten
            // Änderungen gefragt wird.
            .item(&item(
                app,
                "app.quit",
                "TeXlinr beenden",
                Some("CmdOrCtrl+Q"),
            )?)
            .build()?;
        menu = menu.item(&app_menu);
    }
    menu.items(&[&file, &edit, &outline, &view, &settings, &help])
        .build()
}

/// Leitet Menü-Ereignisse weiter. Das Handbuch öffnet Rust direkt.
pub fn handle<R: Runtime>(app: &AppHandle<R>, id: &str) {
    match id {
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
