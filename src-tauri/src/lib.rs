pub mod app_state;
pub mod commands;
pub mod platform;

use manju_core::ManjuCore;
use tauri::Manager;
use tracing::info;

use crate::app_state::AppState;
use crate::commands::{
    app as app_cmds, import as import_cmds, model as model_cmds, project as project_cmds,
};
use crate::platform::{logging, paths};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_root =
                paths::resolve_data_root(app.handle()).map_err(std::io::Error::other)?;
            let log_guard =
                logging::init_logging(&data_root.join("Logs")).map_err(std::io::Error::other)?;

            let core = tauri::async_runtime::block_on(ManjuCore::initialize(data_root))
                .map_err(|e| std::io::Error::other(e.to_string()))?;

            info!("Manju Studio desktop shell ready");
            app.manage(AppState::new(core, log_guard));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_cmds::app_bootstrap,
            app_cmds::privacy_policy_get,
            app_cmds::privacy_policy_update,
            app_cmds::model_profile_list,
            project_cmds::project_list,
            project_cmds::project_create,
            project_cmds::project_get,
            project_cmds::project_update,
            project_cmds::project_archive,
            project_cmds::project_duplicate,
            project_cmds::project_delete,
            project_cmds::job_list,
            import_cmds::novel_import_preview,
            import_cmds::novel_import_commit,
            import_cmds::novel_import_cancel,
            import_cmds::source_document_list,
            import_cmds::chapter_list,
            import_cmds::chapter_get_segments,
            import_cmds::chapter_rename,
            import_cmds::chapter_toggle_ignore,
            import_cmds::chapter_create,
            import_cmds::chapter_split,
            import_cmds::chapter_merge,
            import_cmds::chapter_reorder,
            import_cmds::novel_search,
            model_cmds::model_profile_list_detail,
            model_cmds::model_profile_upsert,
            model_cmds::model_profile_delete,
            model_cmds::model_profile_test,
            model_cmds::model_profile_list_remote_models,
            model_cmds::task_route_get_all,
            model_cmds::task_route_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Manju Studio");
}
