pub mod app_state;
pub mod commands;
pub mod platform;

use manju_core::ManjuCore;
use tauri::Manager;
use tracing::info;

use crate::app_state::AppState;
use crate::commands::{
    adaptation as adaptation_cmds, analysis as analysis_cmds, app as app_cmds, bible as bible_cmds,
    import as import_cmds, model as model_cmds, project as project_cmds,
    review_export as review_export_cmds, script as script_cmds, visual_bible as visual_bible_cmds,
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
            app_cmds::app_set_onboarding_completed,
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
            analysis_cmds::analysis_dashboard_get,
            analysis_cmds::analysis_dispatch_preview,
            analysis_cmds::analysis_start,
            analysis_cmds::job_resume,
            analysis_cmds::job_pause,
            analysis_cmds::job_cancel,
            analysis_cmds::job_retry,
            analysis_cmds::job_resolve_unknown_step,
            analysis_cmds::job_resolve_all_unknown_steps,
            analysis_cmds::job_delete_finished,
            analysis_cmds::job_steps_list,
            analysis_cmds::analysis_chapter_detail,
            analysis_cmds::analysis_cross_chapter_merge,
            analysis_cmds::analysis_book_synthesize,
            analysis_cmds::analysis_book_get,
            analysis_cmds::ai_runs_list,
            bible_cmds::bible_characters_list,
            bible_cmds::bible_character_upsert,
            bible_cmds::bible_relationships_list,
            bible_cmds::bible_relationship_upsert,
            bible_cmds::bible_world_rules_list,
            bible_cmds::bible_world_rule_upsert,
            bible_cmds::bible_factions_list,
            bible_cmds::bible_faction_upsert,
            bible_cmds::bible_timeline_list,
            bible_cmds::bible_timeline_upsert,
            bible_cmds::bible_foreshadowing_list,
            bible_cmds::bible_foreshadowing_upsert,
            bible_cmds::bible_entity_set_approval,
            bible_cmds::bible_entity_delete,
            bible_cmds::bible_purge_rejected,
            bible_cmds::bible_evidence_list,
            visual_bible_cmds::visual_profile_list,
            visual_bible_cmds::visual_profile_get,
            visual_bible_cmds::visual_profile_upsert,
            visual_bible_cmds::visual_profile_delete,
            visual_bible_cmds::visual_profile_approve,
            visual_bible_cmds::visual_profile_set_lock,
            visual_bible_cmds::visual_look_list,
            visual_bible_cmds::visual_look_get,
            visual_bible_cmds::visual_look_upsert,
            visual_bible_cmds::visual_look_delete,
            visual_bible_cmds::visual_look_approve,
            visual_bible_cmds::visual_look_set_lock,
            visual_bible_cmds::visual_asset_import,
            visual_bible_cmds::visual_asset_list,
            visual_bible_cmds::visual_asset_update,
            visual_bible_cmds::visual_asset_delete,
            visual_bible_cmds::visual_asset_read_data_url,
            visual_bible_cmds::visual_revision_list,
            visual_bible_cmds::visual_revision_restore,
            visual_bible_cmds::visual_prompt_compose,
            visual_bible_cmds::visual_pack_export,
            visual_bible_cmds::visual_profile_ai_extract,
            adaptation_cmds::adaptation_plan_generate,
            adaptation_cmds::adaptation_plan_list,
            adaptation_cmds::adaptation_plan_update,
            adaptation_cmds::season_list,
            adaptation_cmds::season_upsert,
            adaptation_cmds::episode_outlines_generate,
            adaptation_cmds::episode_list,
            adaptation_cmds::episode_upsert,
            adaptation_cmds::episode_reorder,
            script_cmds::script_generate_episode,
            script_cmds::script_regenerate_scene,
            script_cmds::script_save_draft,
            script_cmds::script_approve_version,
            script_cmds::script_versions_list,
            script_cmds::script_diff_versions,
            script_cmds::script_estimate_duration,
            review_export_cmds::review_target_get,
            review_export_cmds::review_run_episode,
            review_export_cmds::review_issues_list,
            review_export_cmds::review_issue_update_status,
            review_export_cmds::export_generate,
            review_export_cmds::project_backup,
            review_export_cmds::project_restore,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Manju Studio")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app_handle.try_state::<AppState>()
            {
                let core = state.core.clone();
                tauri::async_runtime::block_on(async move {
                    core.shutdown().await;
                });
            }
        });
}
