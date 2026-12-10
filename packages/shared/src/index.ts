export type WorkerConnectionState =
  | "stopped"
  | "starting"
  | "ready"
  | "error";

export interface ProviderMetadata {
  provider_id: string;
  name: string;
  version: string;
  capability: string;
  supported_languages: string[];
  supported_features: string[];
  required_hardware: string;
  is_local: boolean;
  requires_credential: boolean;
  license: string;
  available: boolean;
  unavailable_reason: string | null;
}

export interface WorkerCapabilities {
  python_version: string;
  python_executable: string;
  platform: string;
  machine: string;
  cpu_count: number;
  torch_installed: boolean;
  cuda_available: boolean;
  gpu_name: string | null;
  vram_mb: number | null;
  providers: ProviderMetadata[];
}

export interface WorkerStatus {
  state: WorkerConnectionState;
  protocol_version: string | null;
  python_version: string | null;
  pid: number | null;
  uptime_seconds: number | null;
  active_tasks: string[];
  loaded_models: string[];
  capabilities: WorkerCapabilities | null;
  last_error: string | null;
}

export interface TaskProgressEvent {
  task_id: string;
  percent: number;
  stage: string;
  message: string;
  eta_seconds?: number;
}

export interface SelfTestResult {
  task_id: string;
  status: string;
  steps_completed: number;
  python_version: string;
}

export interface MediaEngineStatus {
  ffmpeg_available: boolean;
  ffprobe_available: boolean;
  ffmpeg_version: string | null;
  has_nvenc: boolean;
  has_libx264: boolean;
  has_libass: boolean;
  has_rubberband: boolean;
  error: string | null;
}

export interface ProjectRecord {
  id: string;
  name: string;
  root_path: string;
  source_lang: string;
  target_lang: string;
  preset: string;
  settings_json: string;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface MediaAssetRecord {
  id: string;
  project_id: string;
  role: string;
  file_path: string;
  sha256: string | null;
  duration_ms: number | null;
  width: number | null;
  height: number | null;
  fps_num: number | null;
  fps_den: number | null;
  audio_channels: number | null;
  sample_rate: number | null;
  metadata_json: string;
  created_at: string;
}

export interface VideoStreamInfo {
  index: number;
  codec: string;
  width: number;
  height: number;
  fps_num: number;
  fps_den: number;
}

export interface AudioStreamInfo {
  index: number;
  codec: string;
  channels: number;
  sample_rate: number;
  language: string | null;
}

export interface SubtitleStreamInfo {
  index: number;
  codec: string;
  language: string | null;
  title: string | null;
}

export interface MediaInspection {
  format_name: string;
  duration_ms: number;
  size_bytes: number;
  video: VideoStreamInfo | null;
  audio_streams: AudioStreamInfo[];
  subtitle_streams: SubtitleStreamInfo[];
}

export interface ProjectSummary {
  project: ProjectRecord;
  assets: MediaAssetRecord[];
  source_preview_url: string | null;
  inspection: MediaInspection | null;
  waveform_peaks: number[] | null;
}

export interface SystemResourceInfo {
  cpu_threads: number;
  gpu_name: string | null;
  vram_total_mb: number | null;
  vram_used_mb: number | null;
  vram_free_mb: number | null;
  recommended_preset: string;
  gpu_heavy_slots: number;
  cpu_light_slots: number;
  network_io_slots: number;
}

export interface ProviderCatalogEntry {
  provider_id: string;
  name: string;
  version: string;
  capability: string;
  supported_languages: string[];
  required_hardware: string;
  is_local: boolean;
  requires_credential: boolean;
  credential_key: string | null;
  credential_configured: boolean;
  license: string;
  available: boolean;
  notes: string;
}

export interface TaskRecord {
  id: string;
  project_id: string | null;
  pipeline_run_id: string | null;
  task_type: string;
  resource_class: string;
  status: string;
  progress: number;
  stage_message: string;
  input_json: string;
  output_json: string;
  error_code: string | null;
  error_message: string | null;
  retry_count: number;
  max_retries: number;
  started_at: string | null;
  completed_at: string | null;
  created_at: string;
}

export interface DownloadRecord {
  id: string;
  resource_type: string;
  resource_id: string;
  url: string;
  dest_path: string;
  total_bytes: number | null;
  downloaded_bytes: number;
  sha256_expected: string | null;
  status: string;
  error_message: string | null;
  updated_at: string;
}

export interface SpeakerRecord {
  id: string;
  project_id: string;
  diarization_label: string;
  display_name: string;
  voice_gender_est: string;
  gender_confidence: number;
  pitch_hz_avg: number | null;
  voice_provider_id: string | null;
  voice_id: string | null;
  voice_settings_json: string;
  is_user_overridden: number;
  created_at: string;
  updated_at: string;
}

export interface DialogueSegmentRecord {
  id: string;
  project_id: string;
  segment_index: number;
  speaker_id: string | null;
  start_ms: number;
  end_ms: number;
  source_text: string;
  source_text_original: string;
  words_json: string;
  emotion_est: string;
  emotion_confidence: number;
  translated_text: string;
  translated_text_auto: string;
  translation_status: string;
  tts_provider_id: string | null;
  tts_voice_id: string | null;
  tts_audio_path: string | null;
  tts_duration_ms: number | null;
  sync_mode: string;
  speed_ratio: number;
  gain_db: number;
  updated_at: string;
}

export interface TranscriptPayload {
  segments: DialogueSegmentRecord[];
  speakers: SpeakerRecord[];
  latest_run_tasks: TaskRecord[];
}

export interface GlossaryEntryRecord {
  id: string;
  project_id: string | null;
  source_term: string;
  target_term: string;
  notes: string;
}

export interface VoicePreset {
  provider_id: string;
  voice_id: string;
  display_name: string;
  language: string;
  gender_presentation: string;
  supports_rate: boolean;
  supports_pitch: boolean;
  requires_authorization: boolean;
  notes: string;
}

export interface VoicePreviewResult {
  asset_id: string;
  preview_url: string;
  duration_ms: number;
  voice_id: string;
}

export interface AudioMixConfig {
  original_mode: "duck" | "mute" | "blend";
  original_gain_db: number;
  duck_level_db: number;
  dialogue_gain_db: number;
  normalize_loudness: boolean;
  use_separated_bgm?: boolean;
}

export interface SyncedSegmentAudioResult {
  segment_id: string;
  effective_tempo: number;
  synced_url: string;
  synced_duration_ms: number;
  has_rubberband: boolean;
}

export interface AudioMixResult {
  dialogue_bus_url: string;
  dubbed_mix_url: string;
  dubbed_waveform_peaks: number[];
  synced_segment_count: number;
  effective_tempos: Record<string, number>;
  synced_segment_urls: Record<string, string>;
  config: AudioMixConfig;
  has_rubberband: boolean;
  used_bgm_stem: boolean;
}

export interface AudioMixState {
  dialogue_bus_url: string | null;
  dubbed_mix_url: string | null;
  bgm_stem_url: string | null;
  vocals_stem_url: string | null;
  dubbed_waveform_peaks: number[] | null;
  bgm_waveform_peaks: number[] | null;
  synced_segment_urls: Record<string, string>;
  subtitle_vtt_url: string | null;
  config: AudioMixConfig;
  has_rubberband: boolean;
  has_separated_stems: boolean;
}

export interface SubtitleStyleRecord {
  id: string;
  project_id: string | null;
  name: string;
  font_family: string;
  font_size: number;
  font_weight: number;
  text_color: string;
  outline_color: string;
  outline_width: number;
  shadow_color: string;
  shadow_depth: number;
  bg_opacity: number;
  alignment: number;
  margin_v: number;
  is_default: number;
}

export interface SubtitleRecord {
  id: string;
  project_id: string;
  segment_id: string | null;
  start_ms: number;
  end_ms: number;
  text: string;
  style_id: string | null;
  position_override_json: string | null;
}

export interface SubtitleExportResult {
  format: string;
  file_path: string;
  preview_url: string;
  cue_count: number;
  content: string;
}

export interface VideoExportConfig {
  encoder: "auto" | "libx264" | "h264_nvenc";
  quality_preset: "fast" | "balanced" | "high";
  subtitle_mode: "burn_in" | "soft_track" | "both" | "none";
  audio_source: "dubbed_mix" | "dialogue_bus" | "original";
  audio_bitrate_kbps: number;
  style_id: string | null;
  mask_bottom_subtitle_bar: boolean;
  mask_height_pct: number;
  output_filename: string | null;
}

export interface QaCheckItem {
  id: string;
  label: string;
  passed: boolean;
  severity: string;
  detail: string;
}

export interface AudioQaMetrics {
  mean_volume_db: number | null;
  max_volume_db: number | null;
  silence_segments: number;
  total_silence_ms: number;
  is_clipping: boolean;
  is_effectively_silent: boolean;
}

export interface ExportQaReport {
  passed: boolean;
  file_exists: boolean;
  file_size_bytes: number;
  duration_ms: number | null;
  source_duration_ms: number;
  duration_delta_ms: number | null;
  video_codec: string | null;
  width: number | null;
  height: number | null;
  audio_codec: string | null;
  audio_sample_rate: number | null;
  subtitle_stream_count: number;
  subtitle_overlap_count: number;
  encoder_used: string;
  audio_metrics: AudioQaMetrics | null;
  checks: QaCheckItem[];
  error_message: string | null;
}

export interface ExportRecord {
  id: string;
  project_id: string;
  output_path: string;
  format: string;
  config_json: string;
  qa_report_json: string;
  status: string;
  file_size_bytes: number | null;
  duration_ms: number | null;
  created_at: string;
}

export interface ExportHistoryItem {
  record: ExportRecord;
  qa_report: ExportQaReport | null;
  preview_url: string | null;
}

export interface ExportStartResult {
  export: ExportRecord;
  task: TaskRecord;
}

export interface AutoDubConfig {
  use_saved_translations?: boolean;
  model_size: string;
  include_diarization: boolean;
  scene_context: string;
  translation_model: string;
  audio_mix: AudioMixConfig;
  auto_export: boolean;
  export_config: VideoExportConfig;
  separate_audio?: boolean;
}

export interface AutoDubRunStatus {
  pipeline_run_id: string | null;
  project_id: string;
  overall_status: string;
  overall_progress: number;
  completed_steps: number;
  total_steps: number;
  can_resume: boolean;
  tasks: TaskRecord[];
  latest_export_id: string | null;
  latest_export_status: string | null;
}
