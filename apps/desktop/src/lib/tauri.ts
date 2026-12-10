import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AudioMixConfig,
  AudioMixResult,
  AudioMixState,
  AutoDubConfig,
  AutoDubRunStatus,
  DialogueSegmentRecord,
  DownloadRecord,
  ExportHistoryItem,
  ExportStartResult,
  GlossaryEntryRecord,
  MediaEngineStatus,
  ProjectRecord,
  ProjectSummary,
  ProviderCatalogEntry,
  SelfTestResult,
  SpeakerRecord,
  SubtitleExportResult,
  SubtitleRecord,
  SubtitleStyleRecord,
  SyncedSegmentAudioResult,
  SystemResourceInfo,
  TaskProgressEvent,
  TaskRecord,
  TranscriptPayload,
  VideoExportConfig,
  VoicePreset,
  VoicePreviewResult,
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
  modelSize?: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("start_transcription", {
    projectId,
    modelSize: modelSize ?? null,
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
  device?: string
): Promise<TaskRecord[]> {
  return invoke<TaskRecord[]>("separate_project_audio", {
    projectId,
    device: device ?? null,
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
