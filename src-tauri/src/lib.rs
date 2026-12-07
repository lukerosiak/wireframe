mod conflicts;
mod docs;
mod export;
mod fracindex;
mod history;
mod images;
mod index;
mod office;
#[cfg(any(windows, test))]
mod pdfium;
mod structure;
mod tools;
mod topic;
mod vault;
#[cfg(windows)]
mod winextract;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// `wireframe --extract <text|pages|ocr> <file>`: on Windows the app reads
/// documents in a child copy of itself (winextract.rs). Returns the exit
/// status when that's what was asked for, or `None` to start the app.
pub fn extract_cli() -> Option<i32> {
    #[cfg(windows)]
    return winextract::cli();
    #[cfg(not(windows))]
    None
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(vault::AppState::default())
        .invoke_handler(tauri::generate_handler![
            vault::open_vault,
            vault::last_vault,
            vault::outline,
            vault::read_topic,
            vault::create_topic,
            vault::save_topic,
            vault::move_topic,
            structure::split_topic,
            structure::merge_topic,
            structure::read_topics,
            structure::delete_topic,
            structure::create_subtopics,
            structure::references,
            structure::search,
            history::history_list,
            history::history_read,
            history::history_restore,
            conflicts::list_conflicts,
            conflicts::read_conflict,
            conflicts::resolve_conflict,
            vault::rescan,
            export::export_formats,
            export::export_topic,
            export::reveal_export,
            images::save_image,
            images::save_image_from_path,
            images::read_image,
            images::open_image,
            images::reveal_image,
            docs::scan_docs,
            docs::extract_docs,
            docs::ocr_document,
            docs::document_text,
            docs::open_document,
            docs::reveal_document,
            docs::rename_document,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
