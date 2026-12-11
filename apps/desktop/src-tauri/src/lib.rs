pub mod commands;
pub mod core;
pub mod database;
pub mod downloads;
pub mod media;
pub mod resources;
pub mod scheduler;
pub mod worker;

use std::sync::{Arc, OnceLock};

use tauri::{AppHandle, Emitter, Manager};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use core::batch::BatchService;
use core::characters::CharacterService;
use core::export::ExportService;
use core::localization::LocalizationService;
use core::models::ModelManagerService;
use core::pipeline::PipelineService;
use core::projects::ProjectManager;
use core::settings::SettingsService;
use core::studio::StudioService;
use core::transcription::TranscriptionService;
use core::vision::VisionAndMediaService;
use core::voices::VoiceProfileService;
use database::AppDatabase;
use downloads::DownloadManager;
use media::preview_server::MediaPreviewServer;
use resources::probe_system_resources;
use scheduler::TaskScheduler;
use worker::protocol::{TaskProgressEvent, WorkerStatus};
use worker::{WorkerConfig, WorkerEventSink, WorkerManager};

struct TauriWorkerEventSink {
    app: AppHandle,
    db: OnceLock<AppDatabase>,
}

impl WorkerEventSink for TauriWorkerEventSink {
    fn on_status_changed(&self, status: &WorkerStatus) {
        let _ = self.app.emit("worker:status", status);
    }

    fn on_task_progress(&self, progress: &TaskProgressEvent) {
        let _ = self.app.emit("worker:progress", progress);
        if let Some(db) = self.db.get() {
            let db = db.clone();
            let task_id = progress.task_id.clone();
            let pct = progress.percent;
            let msg = progress.message.clone();
            tauri::async_runtime::spawn(async move {
                let _ = db.update_task_progress(&task_id, pct, &msg).await;
            });
        }
    }
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("xakustudio=info,python_worker=info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve Tauri app data directory");
            let db_path = app_data_dir.join("xakustudio.db");
            let models_dir = app_data_dir.join("models");
            let hf_home = models_dir.join("huggingface");

            let sink = Arc::new(TauriWorkerEventSink {
                app: app.handle().clone(),
                db: OnceLock::new(),
            });

            let mut worker_config = WorkerConfig::discover_default();
            worker_config.env.extend([
                (
                    "XAKU_MODELS_DIR".to_string(),
                    models_dir.to_string_lossy().into_owned(),
                ),
                (
                    "HF_HOME".to_string(),
                    hf_home.to_string_lossy().into_owned(),
                ),
                (
                    "HF_HUB_DISABLE_SYMLINKS_WARNING".to_string(),
                    "1".to_string(),
                ),
            ]);

            let worker = WorkerManager::new(worker_config, Arc::clone(&sink) as Arc<dyn WorkerEventSink>);
            app.manage(Arc::clone(&worker));

            let app_handle_dl = app.handle().clone();
            let app_handle_sched = app.handle().clone();
            let worker_for_sched = Arc::clone(&worker);
            let worker_for_loc = Arc::clone(&worker);
            let cache_dir_for_loc = app_data_dir.join("cache");
            let cache_dir_for_settings = cache_dir_for_loc.clone();
            let models_dir_for_mgr = models_dir.clone();
            let models_dir_for_settings = models_dir.clone();
            let voices_dir_for_svc = app_data_dir.join("voices");
            let voices_dir_for_settings = voices_dir_for_svc.clone();
            let default_projects_dir = app
                .path()
                .document_dir()
                .or_else(|_| app.path().app_data_dir())
                .unwrap_or_else(|_| app_data_dir.clone())
                .join("XakuStudioProjects");

            let (db, preview_server, sys_res, download_mgr, task_scheduler, transcription_svc, localization_svc) =
                tauri::async_runtime::block_on(async move {
                    let db = AppDatabase::connect(&db_path)
                        .await
                        .expect("failed to initialize XakuStudio SQLite database");
                    let _ = sink.db.set(db.clone());
                    let preview_server = MediaPreviewServer::start()
                        .await
                        .expect("failed to start local media preview server");
                    let sys_res = probe_system_resources().await;

                    let download_mgr = DownloadManager::new(
                        db.clone(),
                        Arc::new(move |dl| {
                            let _ = app_handle_dl.emit("download:updated", dl);
                        }),
                    );
                    let _ = download_mgr.recover_interrupted().await;

                    let task_scheduler = TaskScheduler::new(
                        db.clone(),
                        worker_for_sched,
                        sys_res.gpu_heavy_slots,
                        sys_res.cpu_light_slots,
                        sys_res.network_io_slots,
                        Arc::new(move |task| {
                            let _ = app_handle_sched.emit("scheduler:task-updated", task);
                        }),
                    )
                    .await
                    .expect("failed to initialize task scheduler");

                    let transcription_svc =
                        TranscriptionService::new(db.clone(), Arc::clone(&task_scheduler));
                    transcription_svc.register_handlers().await;

                    let localization_svc = LocalizationService::new(
                        db.clone(),
                        Arc::clone(&task_scheduler),
                        worker_for_loc,
                        preview_server.clone(),
                        cache_dir_for_loc,
                    );
                    localization_svc.register_handlers().await;

                    (
                        db,
                        preview_server,
                        sys_res,
                        download_mgr,
                        task_scheduler,
                        transcription_svc,
                        localization_svc,
                    )
                });

            info!(
                gpu_slots = sys_res.gpu_heavy_slots,
                cpu_slots = sys_res.cpu_light_slots,
                preset = %sys_res.recommended_preset,
                "Initialized resource-aware task scheduler"
            );

            let project_manager = Arc::new(ProjectManager::new(db.clone(), preview_server.clone()));
            let studio_svc = StudioService::with_worker(
                db.clone(),
                Arc::clone(&task_scheduler),
                Arc::clone(&worker),
                preview_server.clone(),
            );
            tauri::async_runtime::block_on(studio_svc.register_handlers());
            let export_svc = ExportService::new(
                db.clone(),
                Arc::clone(&task_scheduler),
                Arc::clone(&studio_svc),
                preview_server.clone(),
            );
            tauri::async_runtime::block_on(export_svc.register_handlers());
            let model_manager_svc = ModelManagerService::new(
                db.clone(),
                Arc::clone(&task_scheduler),
                Arc::clone(&worker),
                models_dir_for_mgr,
            );
            let voice_profile_svc = VoiceProfileService::new(
                db.clone(),
                Arc::clone(&worker),
                preview_server.clone(),
                voices_dir_for_svc,
            );
            let character_svc = CharacterService::new(db.clone());
            let vision_svc = VisionAndMediaService::new(
                db.clone(),
                Arc::clone(&worker),
                preview_server.clone(),
            );
            let pipeline_svc = PipelineService::new(
                db.clone(),
                Arc::clone(&task_scheduler),
                Arc::clone(&worker),
                Arc::clone(&localization_svc),
                Arc::clone(&studio_svc),
                preview_server,
            );
            let batch_svc = BatchService::new(
                db.clone(),
                Arc::clone(&project_manager),
                Arc::clone(&pipeline_svc),
                default_projects_dir.clone(),
            );
            let settings_svc = SettingsService::new(
                db.clone(),
                default_projects_dir,
                models_dir_for_settings,
                cache_dir_for_settings,
                voices_dir_for_settings,
            );
            let sched_init = Arc::clone(&task_scheduler);
            tauri::async_runtime::block_on(async {
                pipeline_svc.register_handlers().await;
                sched_init.start_dispatching();
            });
            let pm_init = Arc::clone(&project_manager);
            tauri::async_runtime::spawn(async move {
                if let Err(err) = pm_init.register_existing_assets().await {
                    error!("Failed to register existing media assets: {err}");
                }
            });
            app.manage(db);
            app.manage(project_manager);
            app.manage(download_mgr);
            app.manage(task_scheduler);
            app.manage(transcription_svc);
            app.manage(localization_svc);
            app.manage(studio_svc);
            app.manage(export_svc);
            app.manage(model_manager_svc);
            app.manage(voice_profile_svc);
            app.manage(character_svc);
            app.manage(vision_svc);
            app.manage(pipeline_svc);
            app.manage(batch_svc);
            app.manage(settings_svc);

            tauri::async_runtime::spawn(async move {
                info!("Starting persistent Python AI worker");
                if let Err(err) = worker.start().await {
                    error!("Initial Python worker startup failed: {err}");
                }
                worker.start_health_supervisor();
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::worker::get_worker_status,
            commands::worker::ping_worker,
            commands::worker::restart_worker,
            commands::worker::run_worker_self_test,
            commands::worker::cancel_worker_task,
            commands::worker::unload_worker_models,
            commands::projects::get_default_projects_dir,
            commands::projects::get_media_engine_status,
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::open_project_manifest,
            commands::projects::get_project_summary,
            commands::projects::rename_project,
            commands::projects::delete_project,
            commands::projects::import_project_media,
            commands::projects::archive_project,
            commands::projects::duplicate_project,
            commands::projects::backup_project,
            commands::projects::restore_project_backup,
            commands::projects::create_project_snapshot,
            commands::projects::list_project_snapshots,
            commands::projects::restore_project_snapshot,
            commands::projects::check_missing_assets,
            commands::projects::relink_missing_asset,
            commands::projects::list_project_episodes,
            commands::projects::import_episode_media,
            commands::projects::reorder_project_episodes,
            commands::projects::delete_project_episode,
            commands::scheduler::get_system_resources,
            commands::scheduler::list_providers_status,
            commands::scheduler::set_provider_credential,
            commands::scheduler::delete_provider_credential,
            commands::scheduler::list_scheduled_tasks,
            commands::scheduler::enqueue_diagnostic_dag,
            commands::scheduler::cancel_scheduled_task,
            commands::scheduler::retry_scheduled_task,
            commands::scheduler::list_downloads,
            commands::scheduler::start_asset_download,
            commands::scheduler::pause_asset_download,
            commands::scheduler::resume_asset_download,
            commands::scheduler::cancel_asset_download,
            commands::transcription::start_transcription,
            commands::transcription::retranscribe_segment,
            commands::transcription::get_transcript,
            commands::transcription::update_segment_text,
            commands::transcription::update_segment_speaker,
            commands::transcription::create_speaker,
            commands::transcription::rename_speaker,
            commands::transcription::set_speaker_voice_presentation,
            commands::transcription::merge_speakers,
            commands::transcription::split_segment,
            commands::transcription::merge_segments,
            commands::transcription::search_replace_transcript,
            commands::transcription::update_segment_timestamps,
            commands::transcription::export_transcript,
            commands::transcription::import_transcript,
            commands::characters::list_characters,
            commands::characters::upsert_character,
            commands::characters::delete_character,
            commands::characters::upsert_character_relationship,
            commands::characters::delete_character_relationship,
            commands::characters::link_speaker_to_character,
            commands::characters::suggest_character_matches,
            commands::characters::list_character_dialogue_history,
            commands::localization::start_translation,
            commands::localization::update_segment_translation,
            commands::localization::approve_segment_translation,
            commands::localization::lookup_translation_memory,
            commands::localization::list_translation_history,
            commands::localization::analyze_project_emotions,
            commands::localization::update_segment_emotion,
            commands::localization::list_emotion_styles,
            commands::localization::get_local_nmt_status,
            commands::localization::install_local_nmt,
            commands::localization::remove_local_nmt,
            commands::localization::list_glossary,
            commands::localization::upsert_glossary_entry,
            commands::localization::delete_glossary_entry,
            commands::localization::list_tts_voices,
            commands::localization::assign_speaker_voice,
            commands::localization::preview_tts_voice,
            commands::localization::synthesize_project_tts,
            commands::localization::synthesize_segment_tts,
            commands::localization::get_segment_audio_urls,
            commands::studio::analyze_dialogue_timing,
            commands::studio::update_segment_sync,
            commands::studio::sync_segment_preview,
            commands::studio::get_audio_mix_state,
            commands::studio::build_project_audio_mix,
            commands::studio::separate_project_audio,
            commands::studio::export_project_audio,
            commands::studio::generate_video_proxy,
            commands::studio::list_audio_tracks,
            commands::studio::upsert_audio_track,
            commands::studio::list_audio_clips,
            commands::studio::upsert_audio_clip,
            commands::studio::delete_audio_clip,
            commands::studio::detect_burned_in_subtitles,
            commands::studio::list_subtitle_masks,
            commands::studio::upsert_subtitle_mask,
            commands::studio::delete_subtitle_mask,
            commands::studio::preview_subtitle_mask,
            commands::studio::extract_embedded_subtitle,
            commands::studio::import_subtitles_file,
            commands::studio::list_system_khmer_fonts,
            commands::studio::list_subtitle_styles,
            commands::studio::upsert_subtitle_style,
            commands::studio::list_subtitles,
            commands::studio::sync_subtitles_from_segments,
            commands::studio::upsert_subtitle_cue,
            commands::studio::delete_subtitle_cue,
            commands::studio::export_subtitles,
            commands::export::start_video_export,
            commands::export::list_project_exports,
            commands::export::revalidate_export,
            commands::export::delete_export_record,
            commands::export::run_project_qa_report,
            commands::vision::detect_project_scenes,
            commands::vision::list_project_scenes,
            commands::vision::split_project_scene,
            commands::vision::merge_project_scenes,
            commands::vision::cluster_visual_characters,
            commands::vision::list_visual_characters,
            commands::vision::confirm_visual_character,
            commands::vision::check_lipsync_compatibility,
            commands::vision::apply_lipsync_segment,
            commands::vision::convert_voice_audio,
            commands::pipeline::start_auto_dub_pipeline,
            commands::pipeline::get_auto_dub_status,
            commands::pipeline::resume_auto_dub_pipeline,
            commands::pipeline::cancel_auto_dub_pipeline,
            commands::pipeline::rerun_pipeline_stage,
            commands::models::list_model_catalog,
            commands::models::install_voxpocket_model,
            commands::models::verify_voxpocket_model,
            commands::models::load_voxpocket_model,
            commands::models::remove_installed_model,
            commands::voices::list_voice_profiles,
            commands::voices::upsert_voice_profile,
            commands::voices::delete_voice_profile,
            commands::voices::inspect_voice_reference,
            commands::voices::prepare_voice_reference,
            commands::voices::preview_voxpocket_voice,
            commands::voices::export_voice_profile,
            commands::voices::import_voice_profile,
            commands::voices::list_pronunciation_entries,
            commands::voices::upsert_pronunciation_entry,
            commands::voices::delete_pronunciation_entry,
            commands::batch::scan_episode_folder,
            commands::batch::create_batch_from_files,
            commands::batch::create_batch_from_projects,
            commands::batch::start_batch_job,
            commands::batch::pause_batch_job,
            commands::batch::cancel_batch_job,
            commands::batch::retry_batch_item,
            commands::batch::list_batch_jobs,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
            commands::settings::get_storage_usage,
            commands::settings::clear_cache_and_temp,
            commands::settings::export_settings_and_profiles_backup,
            commands::settings::import_settings_and_profiles_backup,
        ])
        .build(tauri::generate_context!())
        .expect("error while building XakuStudio Tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(worker) = app_handle.try_state::<Arc<WorkerManager>>() {
                    let worker = Arc::clone(&worker);
                    tauri::async_runtime::block_on(async move {
                        worker.stop().await;
                    });
                }
            }
        });
}
