// Verhindert unter Windows im Release-Build ein zusätzliches Konsolenfenster.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    texlinr_lib::run();
}
