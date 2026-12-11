import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  AudioClipRecord,
  AudioDspConfig,
  AudioMixConfig,
  AudioMixResult,
  AudioMixState,
  AudioTrackRecord,
  AutoDubConfig,
  AutoDubRunStatus,
  BatchJobOverview,
  CharacterMatchSuggestion,
  CharacterProfileOverview,
  CharacterRecord,
  CharacterRelationshipRecord,
  DialogueSegmentRecord,
  DownloadRecord,
  EmotionStyleInfo,
  EpisodeRecord,
  ExportHistoryItem,
  ExportStartResult,
  GlossaryEntryRecord,
  KhmerFontInfo,
  MediaEngineStatus,
  MissingAssetItem,
  ModelCatalogItem,
  ProjectQaReport,
  ProjectRecord,
  ProjectSnapshotRecord,
  ProjectSummary,
  PronunciationEntryRecord,
  ProviderCatalogEntry,
  SceneItemView,
  SelfTestResult,
  SpeakerRecord,
  StorageUsageReport,
  SubtitleExportResult,
  SubtitleMaskRecord,
  SubtitleRecord,
  SubtitleStyleRecord,
  SyncedSegmentAudioResult,
  SystemResourceInfo,
  TaskProgressEvent,
  TaskRecord,
  TimingAlignmentReport,
  TranscriptPayload,
  TranslationHistoryRecord,
  TranslationMemoryRecord,
  TranslationOptions,
  VideoExportConfig,
  VisualCharacterView,
  VoicePreset,
  VoicePreviewResult,
  VoiceProfileRecord,
  WorkerStatus,
} from "@xakustudio/shared";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getWorkerStatus(): Promise<WorkerStatus> {
  return invoke<WorkerStatus>("get_worker_status");
}

export async function pingWorker(): Promise<WorkerStatus> {
  return invoke<WorkerStatus>("ping_worker");
}

export async function restartWorker(): Promise<WorkerStatus> {
  return invoke<WorkerStatus>("restart_worker");
}

export async function runWorkerSelfTest(
  steps = 6,
  stepDelayMs = 150
): Promise<SelfTestResult> {
  return invoke<SelfTestResult>("run_worker_self_test", {
    steps,
    stepDelayMs,
  });
}

export async function cancelWorkerTask(taskId: string): Promise<boolean> {
  return invoke<boolean>("cancel_worker_task", { taskId });
}

export async function getDefaultProjectsDir(): Promise<string> {
  return invoke<string>("get_default_projects_dir");
}

export async function getMediaEngineStatus(): Promise<MediaEngineStatus> {
  return invoke<MediaEngineStatus>("get_media_engine_status");
}

export async function listProjects(): Promise<ProjectRecord[]> {
  return invoke<ProjectRecord[]>("list_projects");
}

export async function createProject(input: {
  parentDir: string;
  name: string;
  sourceLang: string;
  targetLang: string;
  preset: string;
}): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("create_project", input);
}

export async function openProjectManifest(
  xakuPath: string
): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("open_project_manifest", { xakuPath });
}

export async function getProjectSummary(
  projectId: string
): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("get_project_summary", { projectId });
}

export async function renameProject(
  projectId: string,
  newName: string
): Promise<ProjectRecord> {
  return invoke<ProjectRecord>("rename_project", { projectId, newName });
}

export async function deleteProject(
  projectId: string,
  deleteFiles: boolean
): Promise<void> {
  return invoke<void>("delete_project", { projectId, deleteFiles });
}

export async function importProjectMedia(
  projectId: string,
  sourceFile: string
): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("import_project_media", {
    projectId,
    sourceFile,
  });
}

export async function getSystemResources(): Promise<SystemResourceInfo> {
  return invoke<SystemResourceInfo>("get_system_resources");
}

export async function listProvidersStatus(): Promise<ProviderCatalogEntry[]> {
  return invoke<ProviderCatalogEntry[]>("list_providers_status");
}

export async function setProviderCredential(
  keyName: string,
  secret: string
): Promise<void> {
  return invoke<void>("set_provider_credential", { keyName, secret });
}

export async function deleteProviderCredential(keyName: string): Promise<void> {
  return invoke<void>("delete_provider_credential", { keyName });
}

export async function listScheduledTasks(
  projectId?: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("list_scheduled_tasks", {
    projectId: projectId ?? null,
  });
}

export async function enqueueDiagnosticDag(
  projectId?: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("enqueue_diagnostic_dag", {
    projectId: projectId ?? null,
  });
}

export async function cancelScheduledTask(taskId: string): Promise<boolean> {
  return invoke<boolean>("cancel_scheduled_task", { taskId });
}

export async function retryScheduledTask(taskId: string): Promise<TaskRecord> {
  return invoke<TaskRecord>("retry_scheduled_task", { taskId });
}

export async function listDownloads(): Promise<DownloadRecord[]> {
  return invoke<DownloadRecord[]>("list_downloads");
}

export async function startAssetDownload(input: {
  resourceType: string;
  resourceId: string;
  url: string;
  fileName: string;
  sha256Expected?: string | null;
}): Promise<DownloadRecord> {
  return invoke<DownloadRecord>("start_asset_download", {
    resourceType: input.resourceType,
    resourceId: input.resourceId,
    url: input.url,
    fileName: input.fileName,
    sha256Expected: input.sha256Expected ?? null,
  });
}

export async function pauseAssetDownload(downloadId: string): Promise<boolean> {
  return invoke<boolean>("pause_asset_download", { downloadId });
}

export async function resumeAssetDownload(
  downloadId: string
): Promise<DownloadRecord> {
  return invoke<DownloadRecord>("resume_asset_download", { downloadId });
}

export async function cancelAssetDownload(downloadId: string): Promise<boolean> {
  return invoke<boolean>("cancel_asset_download", { downloadId });
}

export async function startTranscription(
  projectId: string,
  modelSize?: string,
  language?: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("start_transcription", {
    projectId,
    modelSize: modelSize ?? null,
    language: language ?? null,
  });
}

export async function getTranscript(
  projectId: string
): Promise<TranscriptPayload> {
  return invoke<TranscriptPayload>("get_transcript", { projectId });
}

export async function updateSegmentText(
  segmentId: string,
  sourceText: string
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_text", {
    segmentId,
    sourceText,
  });
}

export async function updateSegmentSpeaker(
  segmentId: string,
  speakerId: string | null
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_speaker", {
    segmentId,
    speakerId,
  });
}

export async function createSpeaker(
  projectId: string,
  displayName: string
): Promise<SpeakerRecord> {
  return invoke<SpeakerRecord>("create_speaker", { projectId, displayName });
}

export async function renameSpeaker(
  speakerId: string,
  displayName: string
): Promise<SpeakerRecord> {
  return invoke<SpeakerRecord>("rename_speaker", { speakerId, displayName });
}

export async function setSpeakerVoicePresentation(
  speakerId: string,
  voiceGenderEst: "masculine" | "feminine" | "uncertain"
): Promise<SpeakerRecord> {
  return invoke<SpeakerRecord>("set_speaker_voice_presentation", {
    speakerId,
    voiceGenderEst,
  });
}

export async function mergeSpeakers(
  sourceSpeakerId: string,
  targetSpeakerId: string
): Promise<void> {
  return invoke<void>("merge_speakers", {
    sourceSpeakerId,
    targetSpeakerId,
  });
}

export async function splitSegment(
  segmentId: string,
  charIndex: number
): Promise<DialogueSegmentRecord[]> {
  return invoke<DialogueSegmentRecord[]>("split_segment", {
    segmentId,
    charIndex,
  });
}

export async function startTranslation(input: {
  projectId: string;
  segmentIds?: string[];
  sceneContext?: string;
  model?: string;
}): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("start_translation", {
    projectId: input.projectId,
    segmentIds: input.segmentIds ?? null,
    sceneContext: input.sceneContext ?? null,
    model: input.model ?? null,
  });
}

export async function updateSegmentTranslation(
  segmentId: string,
  translatedText: string
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_translation", {
    segmentId,
    translatedText,
  });
}

export async function listGlossary(
  projectId?: string
): Promise<GlossaryEntryRecord[]> {
  return invoke<GlossaryEntryRecord[]>("list_glossary", {
    projectId: projectId ?? null,
  });
}

export async function upsertGlossaryEntry(input: {
  id?: string;
  projectId?: string | null;
  sourceTerm: string;
  targetTerm: string;
  notes?: string;
}): Promise<GlossaryEntryRecord> {
  return invoke<GlossaryEntryRecord>("upsert_glossary_entry", {
    id: input.id ?? null,
    projectId: input.projectId ?? null,
    sourceTerm: input.sourceTerm,
    targetTerm: input.targetTerm,
    notes: input.notes ?? null,
  });
}

export async function deleteGlossaryEntry(id: string): Promise<void> {
  return invoke<void>("delete_glossary_entry", { id });
}

export async function listTtsVoices(): Promise<VoicePreset[]> {
  return invoke<VoicePreset[]>("list_tts_voices");
}

export async function assignSpeakerVoice(input: {
  speakerId: string;
  voiceProviderId: string;
  voiceId: string;
  voiceSettingsJson: string;
}): Promise<SpeakerRecord> {
  return invoke<SpeakerRecord>("assign_speaker_voice", {
    speakerId: input.speakerId,
    voiceProviderId: input.voiceProviderId,
    voiceId: input.voiceId,
    voiceSettingsJson: input.voiceSettingsJson,
  });
}

export async function previewTtsVoice(input: {
  text: string;
  voiceId: string;
  speedRatio?: number;
  pitchHzDelta?: number;
}): Promise<VoicePreviewResult> {
  return invoke<VoicePreviewResult>("preview_tts_voice", {
    text: input.text,
    voiceId: input.voiceId,
    speedRatio: input.speedRatio ?? 1.0,
    pitchHzDelta: input.pitchHzDelta ?? 0,
  });
}

export async function synthesizeProjectTts(
  projectId: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("synthesize_project_tts", { projectId });
}

export async function synthesizeSegmentTts(
  segmentId: string
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("synthesize_segment_tts", { segmentId });
}

export async function getSegmentAudioUrls(
  projectId: string
): Promise<Record<string, string>> {
  return invoke<Record<string, string>>("get_segment_audio_urls", {
    projectId,
  });
}

export async function updateSegmentSync(input: {
  segmentId: string;
  startMs: number;
  endMs: number;
  syncMode: "fit_tempo" | "natural" | "manual";
  speedRatio: number;
  gainDb: number;
}): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_sync", {
    segmentId: input.segmentId,
    startMs: input.startMs,
    endMs: input.endMs,
    syncMode: input.syncMode,
    speedRatio: input.speedRatio,
    gainDb: input.gainDb,
  });
}

export async function syncSegmentPreview(
  segmentId: string
): Promise<SyncedSegmentAudioResult> {
  return invoke<SyncedSegmentAudioResult>("sync_segment_preview", {
    segmentId,
  });
}

export async function getAudioMixState(
  projectId: string
): Promise<AudioMixState> {
  return invoke<AudioMixState>("get_audio_mix_state", { projectId });
}

export async function buildProjectAudioMix(
  projectId: string,
  config: AudioMixConfig
): Promise<AudioMixResult> {
  return invoke<AudioMixResult>("build_project_audio_mix", {
    projectId,
    config,
  });
}

export async function separateProjectAudio(
  projectId: string,
  device?: string,
  fourStems = false
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("separate_project_audio", {
    projectId,
    device: device ?? null,
    fourStems,
  });
}

export async function listSubtitleStyles(
  projectId?: string
): Promise<SubtitleStyleRecord[]> {
  return invoke<SubtitleStyleRecord[]>("list_subtitle_styles", {
    projectId: projectId ?? null,
  });
}

export async function upsertSubtitleStyle(
  style: SubtitleStyleRecord
): Promise<SubtitleStyleRecord> {
  return invoke<SubtitleStyleRecord>("upsert_subtitle_style", { style });
}

export async function listSubtitles(
  projectId: string
): Promise<SubtitleRecord[]> {
  return invoke<SubtitleRecord[]>("list_subtitles", { projectId });
}

export async function syncSubtitlesFromSegments(input: {
  projectId: string;
  styleId?: string;
  preferTranslated?: boolean;
}): Promise<SubtitleRecord[]> {
  return invoke<SubtitleRecord[]>("sync_subtitles_from_segments", {
    projectId: input.projectId,
    styleId: input.styleId ?? null,
    preferTranslated: input.preferTranslated ?? true,
  });
}

export async function upsertSubtitleCue(input: {
  id?: string;
  projectId: string;
  segmentId?: string | null;
  startMs: number;
  endMs: number;
  text: string;
  styleId?: string | null;
}): Promise<SubtitleRecord> {
  return invoke<SubtitleRecord>("upsert_subtitle_cue", {
    id: input.id ?? null,
    projectId: input.projectId,
    segmentId: input.segmentId ?? null,
    startMs: input.startMs,
    endMs: input.endMs,
    text: input.text,
    styleId: input.styleId ?? null,
  });
}

export async function deleteSubtitleCue(
  projectId: string,
  id: string
): Promise<void> {
  return invoke<void>("delete_subtitle_cue", { projectId, id });
}

export async function exportSubtitles(input: {
  projectId: string;
  format: "srt" | "vtt" | "ass";
  styleId?: string;
}): Promise<SubtitleExportResult> {
  return invoke<SubtitleExportResult>("export_subtitles", {
    projectId: input.projectId,
    format: input.format,
    styleId: input.styleId ?? null,
  });
}

export async function startVideoExport(
  projectId: string,
  config: VideoExportConfig
): Promise<ExportStartResult> {
  return invoke<ExportStartResult>("start_video_export", {
    projectId,
    config,
  });
}

export async function listProjectExports(
  projectId: string
): Promise<ExportHistoryItem[]> {
  return invoke<ExportHistoryItem[]>("list_project_exports", { projectId });
}

export async function revalidateExport(
  exportId: string
): Promise<ExportHistoryItem> {
  return invoke<ExportHistoryItem>("revalidate_export", { exportId });
}

export async function deleteExportRecord(
  exportId: string,
  deleteFile: boolean
): Promise<void> {
  return invoke<void>("delete_export_record", { exportId, deleteFile });
}

export async function startAutoDubPipeline(
  projectId: string,
  config: AutoDubConfig
): Promise<AutoDubRunStatus> {
  return invoke<AutoDubRunStatus>("start_auto_dub_pipeline", {
    projectId,
    config,
  });
}

export async function getAutoDubStatus(
  projectId: string
): Promise<AutoDubRunStatus> {
  return invoke<AutoDubRunStatus>("get_auto_dub_status", { projectId });
}

export async function resumeAutoDubPipeline(
  projectId: string,
  runId?: string
): Promise<AutoDubRunStatus> {
  return invoke<AutoDubRunStatus>("resume_auto_dub_pipeline", {
    projectId,
    runId: runId ?? null,
  });
}

export async function cancelAutoDubPipeline(
  projectId: string,
  runId?: string
): Promise<AutoDubRunStatus> {
  return invoke<AutoDubRunStatus>("cancel_auto_dub_pipeline", {
    projectId,
    runId: runId ?? null,
  });
}

export async function rerunPipelineStage(
  projectId: string,
  stage: string
): Promise<AutoDubRunStatus> {
  return invoke<AutoDubRunStatus>("rerun_pipeline_stage", { projectId, stage });
}

export async function unloadWorkerModels(modelKey?: string): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("unload_worker_models", {
    modelKey: modelKey ?? null,
  });
}

// --- Stage B Project Lifecycle & Episodes ---
export async function archiveProject(projectId: string, archived = true): Promise<void> {
  return invoke<void>("archive_project", { projectId, archived });
}

export async function duplicateProject(projectId: string, newName?: string): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("duplicate_project", { projectId, newName: newName ?? null });
}

export async function backupProject(projectId: string, destDir: string): Promise<string> {
  return invoke<string>("backup_project", { projectId, destDir });
}

export async function restoreProjectBackup(backupManifestPath: string, targetParentDir: string): Promise<ProjectSummary> {
  return invoke<ProjectSummary>("restore_project_backup", { backupManifestPath, targetParentDir });
}

export async function createProjectSnapshot(projectId: string, label: string): Promise<ProjectSnapshotRecord> {
  return invoke<ProjectSnapshotRecord>("create_project_snapshot", { projectId, label });
}

export async function listProjectSnapshots(projectId: string): Promise<ProjectSnapshotRecord[]> {
  return invoke<ProjectSnapshotRecord[]>("list_project_snapshots", { projectId });
}

export async function restoreProjectSnapshot(projectId: string, snapshotId: string): Promise<void> {
  return invoke<void>("restore_project_snapshot", { projectId, snapshotId });
}

export async function checkMissingAssets(projectId: string): Promise<MissingAssetItem[]> {
  return invoke<MissingAssetItem[]>("check_missing_assets", { projectId });
}

export async function relinkMissingAsset(assetId: string, newFilePath: string): Promise<void> {
  return invoke<void>("relink_missing_asset", { assetId, newFilePath });
}

export async function listProjectEpisodes(projectId: string): Promise<EpisodeRecord[]> {
  return invoke<EpisodeRecord[]>("list_project_episodes", { projectId });
}

export async function importEpisodeMedia(projectId: string, title: string, sourceFilePath: string): Promise<EpisodeRecord> {
  return invoke<EpisodeRecord>("import_episode_media", { projectId, title, sourceFilePath });
}

export async function reorderProjectEpisodes(projectId: string, orderedIds: string[]): Promise<void> {
  return invoke<void>("reorder_project_episodes", { projectId, orderedIds });
}

export async function deleteProjectEpisode(episodeId: string): Promise<void> {
  return invoke<void>("delete_project_episode", { episodeId });
}

// --- Stage C Models & Voice Profiles ---
export async function listModelCatalog(): Promise<ModelCatalogItem[]> {
  return invoke<ModelCatalogItem[]>("list_model_catalog");
}

export async function installVoxpocketModel(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("install_voxpocket_model");
}

export async function verifyVoxpocketModel(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("verify_voxpocket_model");
}

export async function loadVoxpocketModel(device?: string, precision?: string): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("load_voxpocket_model", {
    device: device ?? null,
    precision: precision ?? null,
  });
}

export async function removeInstalledModel(modelId: string): Promise<void> {
  return invoke<void>("remove_installed_model", { modelId });
}

export async function listVoiceProfiles(): Promise<VoiceProfileRecord[]> {
  return invoke<VoiceProfileRecord[]>("list_voice_profiles");
}

export async function upsertVoiceProfile(profile: VoiceProfileRecord): Promise<VoiceProfileRecord> {
  return invoke<VoiceProfileRecord>("upsert_voice_profile", { profile });
}

export async function deleteVoiceProfile(id: string): Promise<void> {
  return invoke<void>("delete_voice_profile", { id });
}

export async function inspectVoiceReference(audioPath: string): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("inspect_voice_reference", { audioPath });
}

export async function prepareVoiceReference(input: {
  sourcePath: string;
  trimStartSec?: number;
  trimEndSec?: number;
  targetName?: string;
}): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("prepare_voice_reference", input);
}

export async function previewVoxpocketVoice(input: {
  text: string;
  language?: string;
  voiceId?: string;
  referenceWavPath?: string;
  referenceTranscript?: string;
  authorizationConfirmed?: boolean;
  style?: string;
  styleInstruction?: string;
  cfgValue?: number;
  inferenceTimesteps?: number;
  seed?: number;
  pronunciationEntries?: Array<{ term: string; replacement: string; enabled: boolean }>;
}): Promise<VoicePreviewResult> {
  return invoke<VoicePreviewResult>("preview_voxpocket_voice", input);
}

export async function exportVoiceProfile(profileId: string, destPath: string): Promise<string> {
  return invoke<string>("export_voice_profile", { profileId, destPath });
}

export async function importVoiceProfile(filePath: string): Promise<VoiceProfileRecord> {
  return invoke<VoiceProfileRecord>("import_voice_profile", { filePath });
}

export async function listPronunciationEntries(projectId?: string): Promise<PronunciationEntryRecord[]> {
  return invoke<PronunciationEntryRecord[]>("list_pronunciation_entries", { projectId: projectId ?? null });
}

export async function upsertPronunciationEntry(entry: PronunciationEntryRecord): Promise<PronunciationEntryRecord> {
  return invoke<PronunciationEntryRecord>("upsert_pronunciation_entry", { entry });
}

export async function deletePronunciationEntry(id: string): Promise<void> {
  return invoke<void>("delete_pronunciation_entry", { id });
}

// --- Stage D Transcription, Characters, Emotion, Translation ---
export async function retranscribeSegment(input: {
  projectId: string;
  segmentId: string;
  modelSize?: string;
  language?: string;
}): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("retranscribe_segment", input);
}

export async function mergeSegments(segmentIdA: string, segmentIdB: string): Promise<DialogueSegmentRecord[]> {
  return invoke<DialogueSegmentRecord[]>("merge_segments", { segmentIdA, segmentIdB });
}

export async function searchReplaceTranscript(
  projectId: string,
  search: string,
  replace: string,
  matchCase = false
): Promise<number> {
  return invoke<number>("search_replace_transcript", { projectId, search, replace, matchCase });
}

export async function updateSegmentTimestamps(
  segmentId: string,
  startMs: number,
  endMs: number
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_timestamps", { segmentId, startMs, endMs });
}

export async function exportTranscript(projectId: string, format: "json" | "txt" | "srt"): Promise<string> {
  return invoke<string>("export_transcript", { projectId, format });
}

export async function importTranscript(
  projectId: string,
  format: "json" | "txt" | "srt",
  content: string
): Promise<DialogueSegmentRecord[]> {
  return invoke<DialogueSegmentRecord[]>("import_transcript", { projectId, format, content });
}

export async function listCharacters(): Promise<CharacterProfileOverview[]> {
  return invoke<CharacterProfileOverview[]>("list_characters");
}

export async function upsertCharacter(character: CharacterRecord): Promise<CharacterRecord> {
  return invoke<CharacterRecord>("upsert_character", { character });
}

export async function deleteCharacter(characterId: string): Promise<void> {
  return invoke<void>("delete_character", { characterId });
}

export async function upsertCharacterRelationship(input: {
  id?: string;
  characterAId: string;
  characterBId: string;
  relationshipType: string;
  formality: string;
  notes?: string;
}): Promise<CharacterRelationshipRecord> {
  return invoke<CharacterRelationshipRecord>("upsert_character_relationship", input);
}

export async function deleteCharacterRelationship(id: string): Promise<void> {
  return invoke<void>("delete_character_relationship", { id });
}

export async function linkSpeakerToCharacter(speakerId: string, characterId: string | null): Promise<SpeakerRecord> {
  return invoke<SpeakerRecord>("link_speaker_to_character", { speakerId, characterId });
}

export async function suggestCharacterMatches(projectId: string, minSimilarity = 0.72): Promise<CharacterMatchSuggestion[]> {
  return invoke<CharacterMatchSuggestion[]>("suggest_character_matches", { projectId, minSimilarity });
}

export async function listCharacterDialogueHistory(characterId: string): Promise<DialogueSegmentRecord[]> {
  return invoke<DialogueSegmentRecord[]>("list_character_dialogue_history", { characterId });
}

export async function startTranslationWithOptions(input: {
  projectId: string;
  segmentIds?: string[];
  sceneContext?: string;
  model?: string;
  options?: TranslationOptions;
}): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("start_translation", {
    projectId: input.projectId,
    segmentIds: input.segmentIds ?? null,
    sceneContext: input.sceneContext ?? null,
    model: input.model ?? null,
    options: input.options ?? null,
  });
}

export async function approveSegmentTranslation(segmentId: string, approved: boolean): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("approve_segment_translation", { segmentId, approved });
}

export async function lookupTranslationMemory(
  sourceLang: string,
  targetLang: string,
  query?: string
): Promise<TranslationMemoryRecord[]> {
  return invoke<TranslationMemoryRecord[]>("lookup_translation_memory", {
    sourceLang,
    targetLang,
    query: query ?? null,
  });
}

export async function listTranslationHistory(segmentId: string): Promise<TranslationHistoryRecord[]> {
  return invoke<TranslationHistoryRecord[]>("list_translation_history", { segmentId });
}

export async function analyzeProjectEmotions(projectId: string): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("analyze_project_emotions", { projectId });
}

export async function updateSegmentEmotion(
  segmentId: string,
  emotionOverride: string | null,
  styleInstruction?: string
): Promise<DialogueSegmentRecord> {
  return invoke<DialogueSegmentRecord>("update_segment_emotion", {
    segmentId,
    emotionOverride,
    styleInstruction: styleInstruction ?? null,
  });
}

export async function listEmotionStyles(): Promise<EmotionStyleInfo[]> {
  return invoke<EmotionStyleInfo[]>("list_emotion_styles");
}

export async function getLocalNmtStatus(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("get_local_nmt_status");
}

export async function installLocalNmt(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("install_local_nmt");
}

export async function removeLocalNmt(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("remove_local_nmt");
}

// --- Stage E Audio Studio, Subtitles/OCR/Masking, Vision, Lip-Sync, VC & QA ---
export async function analyzeDialogueTiming(projectId: string): Promise<TimingAlignmentReport> {
  return invoke<TimingAlignmentReport>("analyze_dialogue_timing", { projectId });
}

export async function exportProjectAudio(input: {
  projectId: string;
  sourceKind: string;
  format: "wav" | "mp3" | "aac" | "flac";
  dsp: AudioDspConfig;
  speakerId?: string;
}): Promise<{ file_path: string; format: string; source_kind: string; preview_url: string }> {
  return invoke("export_project_audio", {
    projectId: input.projectId,
    sourceKind: input.sourceKind,
    format: input.format,
    dsp: input.dsp,
    speakerId: input.speakerId ?? null,
  });
}

export async function generateVideoProxy(projectId: string): Promise<{ file_path: string; preview_url: string; duration_ms: number }> {
  return invoke("generate_video_proxy", { projectId });
}

export async function listAudioTracks(projectId: string): Promise<AudioTrackRecord[]> {
  return invoke<AudioTrackRecord[]>("list_audio_tracks", { projectId });
}

export async function upsertAudioTrack(track: AudioTrackRecord): Promise<AudioTrackRecord> {
  return invoke<AudioTrackRecord>("upsert_audio_track", { track });
}

export async function listAudioClips(projectId: string): Promise<AudioClipRecord[]> {
  return invoke<AudioClipRecord[]>("list_audio_clips", { projectId });
}

export async function upsertAudioClip(clip: AudioClipRecord): Promise<AudioClipRecord> {
  return invoke<AudioClipRecord>("upsert_audio_clip", { clip });
}

export async function deleteAudioClip(id: string): Promise<void> {
  return invoke<void>("delete_audio_clip", { id });
}

export async function detectBurnedInSubtitles(
  projectId: string,
  sampleFps = 2.0,
  regions?: Array<Record<string, unknown>>
): Promise<SubtitleRecord[]> {
  return invoke<SubtitleRecord[]>("detect_burned_in_subtitles", {
    projectId,
    sampleFps,
    regions: regions ?? null,
  });
}

export async function listSubtitleMasks(projectId: string): Promise<SubtitleMaskRecord[]> {
  return invoke<SubtitleMaskRecord[]>("list_subtitle_masks", { projectId });
}

export async function upsertSubtitleMask(mask: SubtitleMaskRecord): Promise<SubtitleMaskRecord> {
  return invoke<SubtitleMaskRecord>("upsert_subtitle_mask", { mask });
}

export async function deleteSubtitleMask(id: string): Promise<void> {
  return invoke<void>("delete_subtitle_mask", { id });
}

export async function previewSubtitleMask(
  projectId: string,
  timeMs: number,
  masks: SubtitleMaskRecord[]
): Promise<{ before_url: string; after_url: string; experimental_inpaint_used: boolean }> {
  return invoke("preview_subtitle_mask", { projectId, timeMs, masks });
}

export async function extractEmbeddedSubtitle(projectId: string, streamIndex: number): Promise<SubtitleRecord[]> {
  return invoke<SubtitleRecord[]>("extract_embedded_subtitle", { projectId, streamIndex });
}

export async function importSubtitlesFile(
  projectId: string,
  format: "srt" | "vtt" | "ass",
  content: string,
  language?: string
): Promise<SubtitleRecord[]> {
  return invoke<SubtitleRecord[]>("import_subtitles_file", {
    projectId,
    format,
    content,
    language: language ?? null,
  });
}

export async function listSystemKhmerFonts(): Promise<KhmerFontInfo[]> {
  return invoke<KhmerFontInfo[]>("list_system_khmer_fonts");
}

export async function runProjectQaReport(projectId: string): Promise<ProjectQaReport> {
  return invoke<ProjectQaReport>("run_project_qa_report", { projectId });
}

export async function detectProjectScenes(projectId: string, threshold?: number): Promise<SceneItemView[]> {
  return invoke<SceneItemView[]>("detect_project_scenes", { projectId, threshold: threshold ?? null });
}

export async function listProjectScenes(projectId: string): Promise<SceneItemView[]> {
  return invoke<SceneItemView[]>("list_project_scenes", { projectId });
}

export async function splitProjectScene(sceneId: string, splitMs: number): Promise<SceneItemView[]> {
  return invoke<SceneItemView[]>("split_project_scene", { sceneId, splitMs });
}

export async function mergeProjectScenes(sceneAId: string, sceneBId: string): Promise<SceneItemView[]> {
  return invoke<SceneItemView[]>("merge_project_scenes", { sceneAId, sceneBId });
}

export async function clusterVisualCharacters(projectId: string): Promise<VisualCharacterView[]> {
  return invoke<VisualCharacterView[]>("cluster_visual_characters", { projectId });
}

export async function listVisualCharacters(projectId: string): Promise<VisualCharacterView[]> {
  return invoke<VisualCharacterView[]>("list_visual_characters", { projectId });
}

export async function confirmVisualCharacter(
  visualCharacterId: string,
  characterId: string | null,
  confirmed = true
): Promise<void> {
  return invoke<void>("confirm_visual_character", { visualCharacterId, characterId, confirmed });
}

export async function checkLipsyncCompatibility(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("check_lipsync_compatibility");
}

export async function applyLipsyncSegment(input: {
  projectId: string;
  characterConfirmed: boolean;
  faceBbox: { x: number; y: number; width: number; height: number };
  outputFilename?: string;
}): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("apply_lipsync_segment", input);
}

export async function convertVoiceAudio(input: {
  projectId: string;
  sourceAudioPath: string;
  targetReferencePath?: string;
  pitchShiftSemitones?: number;
  formantShiftRatio?: number;
}): Promise<{
  provider_id: string;
  output_path: string;
  preview_url: string;
  duration_ms: number;
  applied_pitch_semitones: number;
  applied_formant_ratio: number;
  note: string;
}> {
  return invoke("convert_voice_audio", input);
}

// --- Stage F Batch Processing & Settings ---
export async function scanEpisodeFolder(folderPath: string): Promise<string[]> {
  return invoke<string[]>("scan_episode_folder", { folderPath });
}

export async function createBatchFromFiles(input: {
  name: string;
  videoPaths: string[];
  sourceLang: string;
  targetLang: string;
  preset: string;
  priority?: number;
  config: AutoDubConfig;
  autoStart?: boolean;
}): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("create_batch_from_files", input);
}

export async function createBatchFromProjects(input: {
  name: string;
  projectIds: string[];
  priority?: number;
  config: AutoDubConfig;
  autoStart?: boolean;
}): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("create_batch_from_projects", input);
}

export async function startBatchJob(jobId: string): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("start_batch_job", { jobId });
}

export async function pauseBatchJob(jobId: string): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("pause_batch_job", { jobId });
}

export async function cancelBatchJob(jobId: string): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("cancel_batch_job", { jobId });
}

export async function retryBatchItem(jobId: string, itemId: string): Promise<BatchJobOverview> {
  return invoke<BatchJobOverview>("retry_batch_item", { jobId, itemId });
}

export async function listBatchJobs(): Promise<BatchJobOverview[]> {
  return invoke<BatchJobOverview[]>("list_batch_jobs");
}

export async function getAppSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_app_settings");
}

export async function saveAppSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("save_app_settings", { settings });
}

export async function getStorageUsage(): Promise<StorageUsageReport> {
  return invoke<StorageUsageReport>("get_storage_usage");
}

export async function clearCacheAndTemp(): Promise<{ removed_files: number; freed_bytes: number }> {
  return invoke("clear_cache_and_temp");
}

export async function exportSettingsAndProfilesBackup(destPath: string): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("export_settings_and_profiles_backup", { destPath });
}

export async function importSettingsAndProfilesBackup(srcPath: string): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("import_settings_and_profiles_backup", { srcPath });
}

export function subscribeTaskUpdates(onUpdate: (task: TaskRecord) => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return Promise.resolve(() => {});
  return listen<TaskRecord>("scheduler:task-updated", (event) => onUpdate(event.payload));
}

export async function subscribeSchedulerEvents(
  onTaskUpdated: (task: TaskRecord) => void,
  onDownloadUpdated: (download: DownloadRecord) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const u1 = await subscribeTaskUpdates(onTaskUpdated);
  const u2 = await listen<DownloadRecord>("download:updated", (e) => {
    onDownloadUpdated(e.payload);
  });
  return () => {
    u1();
    u2();
  };
}

export async function subscribeWorkerEvents(
  onStatus: (status: WorkerStatus) => void,
  onProgress: (progress: TaskProgressEvent) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlistenStatus = await listen<WorkerStatus>("worker:status", (e) => {
    onStatus(e.payload);
  });
  const unlistenProgress = await listen<TaskProgressEvent>(
    "worker:progress",
    (e) => {
      onProgress(e.payload);
    }
  ).catch((error) => {
    unlistenStatus();
    throw error;
  });
  return () => {
    unlistenStatus();
    unlistenProgress();
  };
}
