-- XakuStudio comprehensive upgrade migration (backward-compatible extension of v1 schema)

CREATE TABLE IF NOT EXISTS episodes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_number INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    source_asset_id TEXT,
    status TEXT NOT NULL DEFAULT 'imported',
    settings_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_episodes_project_num ON episodes(project_id, episode_number);

CREATE TABLE IF NOT EXISTS voice_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    provider_id TEXT NOT NULL DEFAULT 'voxpocket-v6.3',
    voice_mode TEXT NOT NULL DEFAULT 'clone',
    reference_audio_path TEXT,
    reference_transcript TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'km',
    characteristics_json TEXT NOT NULL DEFAULT '{}',
    preferred_style TEXT NOT NULL DEFAULT 'neutral',
    model_id TEXT NOT NULL DEFAULT 'muyleanging/VoxPocket-v6',
    model_revision TEXT NOT NULL DEFAULT '868806e0ef2b268511984b7b9b4b30d6aa39d49f',
    generation_settings_json TEXT NOT NULL DEFAULT '{}',
    authorization_note TEXT NOT NULL DEFAULT '',
    authorization_confirmed INTEGER NOT NULL DEFAULT 0,
    preview_audio_path TEXT,
    duration_ms INTEGER,
    quality_report_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS characters (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    avatar_path TEXT,
    voice_profile_id TEXT REFERENCES voice_profiles(id) ON DELETE SET NULL,
    preferred_language TEXT NOT NULL DEFAULT 'km',
    speaking_style TEXT NOT NULL DEFAULT 'neutral',
    pronunciation_prefs_json TEXT NOT NULL DEFAULT '{}',
    translation_prefs_json TEXT NOT NULL DEFAULT '{}',
    embedding_json TEXT,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS character_relationships (
    id TEXT PRIMARY KEY NOT NULL,
    character_a_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    character_b_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    relationship_type TEXT NOT NULL DEFAULT 'acquaintance',
    formality TEXT NOT NULL DEFAULT 'neutral',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_char_rel_pair ON character_relationships(character_a_id, character_b_id);

CREATE TABLE IF NOT EXISTS pronunciation_entries (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    language TEXT NOT NULL DEFAULT 'km',
    term TEXT NOT NULL,
    replacement TEXT NOT NULL,
    phoneme_hint TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_pronunciation_project ON pronunciation_entries(project_id, language);

CREATE TABLE IF NOT EXISTS translation_memory (
    id TEXT PRIMARY KEY NOT NULL,
    source_lang TEXT NOT NULL,
    target_lang TEXT NOT NULL,
    source_text TEXT NOT NULL,
    target_text TEXT NOT NULL,
    context_hash TEXT NOT NULL DEFAULT '',
    approved INTEGER NOT NULL DEFAULT 0,
    usage_count INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_tm_pair_source ON translation_memory(source_lang, target_lang, source_text);

CREATE TABLE IF NOT EXISTS translation_history (
    id TEXT PRIMARY KEY NOT NULL,
    segment_id TEXT NOT NULL REFERENCES dialogue_segments(id) ON DELETE CASCADE,
    translated_text TEXT NOT NULL,
    provider_id TEXT NOT NULL DEFAULT '',
    model TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_trans_history_seg ON translation_history(segment_id, created_at);

CREATE TABLE IF NOT EXISTS scenes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT REFERENCES episodes(id) ON DELETE CASCADE,
    scene_index INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    thumbnail_path TEXT,
    summary TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_scenes_project ON scenes(project_id, scene_index);

CREATE TABLE IF NOT EXISTS visual_characters (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT REFERENCES episodes(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    character_id TEXT REFERENCES characters(id) ON DELETE SET NULL,
    thumbnail_path TEXT,
    embedding_json TEXT,
    appearances_json TEXT NOT NULL DEFAULT '[]',
    confidence REAL NOT NULL DEFAULT 0.0,
    confirmed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_visual_chars_project ON visual_characters(project_id);

CREATE TABLE IF NOT EXISTS subtitle_masks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT REFERENCES episodes(id) ON DELETE CASCADE,
    start_ms INTEGER NOT NULL DEFAULT 0,
    end_ms INTEGER NOT NULL DEFAULT 0,
    x INTEGER NOT NULL DEFAULT 0,
    y INTEGER NOT NULL DEFAULT 0,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    mode TEXT NOT NULL DEFAULT 'blur',
    color TEXT NOT NULL DEFAULT '#000000',
    blur_strength INTEGER NOT NULL DEFAULT 12,
    tracked_keyframes_json TEXT NOT NULL DEFAULT '[]',
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_subtitle_masks_project ON subtitle_masks(project_id, enabled);

CREATE TABLE IF NOT EXISTS audio_tracks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT REFERENCES episodes(id) ON DELETE CASCADE,
    track_type TEXT NOT NULL,
    name TEXT NOT NULL,
    volume_db REAL NOT NULL DEFAULT 0.0,
    pan REAL NOT NULL DEFAULT 0.0,
    muted INTEGER NOT NULL DEFAULT 0,
    solo INTEGER NOT NULL DEFAULT 0,
    locked INTEGER NOT NULL DEFAULT 0,
    dsp_json TEXT NOT NULL DEFAULT '{}',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_audio_tracks_project ON audio_tracks(project_id, sort_order);

CREATE TABLE IF NOT EXISTS audio_clips (
    id TEXT PRIMARY KEY NOT NULL,
    track_id TEXT NOT NULL REFERENCES audio_tracks(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    label TEXT NOT NULL DEFAULT '',
    file_path TEXT NOT NULL,
    start_ms INTEGER NOT NULL DEFAULT 0,
    end_ms INTEGER NOT NULL DEFAULT 0,
    trim_start_ms INTEGER NOT NULL DEFAULT 0,
    trim_end_ms INTEGER NOT NULL DEFAULT 0,
    fade_in_ms INTEGER NOT NULL DEFAULT 0,
    fade_out_ms INTEGER NOT NULL DEFAULT 0,
    gain_db REAL NOT NULL DEFAULT 0.0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_audio_clips_track ON audio_clips(track_id, start_ms);

CREATE TABLE IF NOT EXISTS batch_jobs (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued',
    priority INTEGER NOT NULL DEFAULT 0,
    shared_config_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS batch_job_items (
    id TEXT PRIMARY KEY NOT NULL,
    job_id TEXT NOT NULL REFERENCES batch_jobs(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL,
    item_order INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'queued',
    progress REAL NOT NULL DEFAULT 0.0,
    pipeline_run_id TEXT,
    error_message TEXT,
    started_at TEXT,
    completed_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_batch_items_job ON batch_job_items(job_id, item_order);

CREATE TABLE IF NOT EXISTS installed_models (
    model_id TEXT PRIMARY KEY NOT NULL,
    capability TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    revision TEXT NOT NULL DEFAULT '',
    local_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    sha256 TEXT,
    status TEXT NOT NULL DEFAULT 'installed',
    license TEXT NOT NULL DEFAULT '',
    attribution TEXT NOT NULL DEFAULT '',
    installed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    verified_at TEXT
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS project_snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_snapshots_project ON project_snapshots(project_id, created_at DESC);

-- Extend existing tables without breaking existing rows
ALTER TABLE media_assets ADD COLUMN episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL;
ALTER TABLE dialogue_segments ADD COLUMN episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL;
ALTER TABLE subtitles ADD COLUMN episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL;
ALTER TABLE exports ADD COLUMN episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL;
ALTER TABLE tasks ADD COLUMN episode_id TEXT REFERENCES episodes(id) ON DELETE SET NULL;

ALTER TABLE tasks ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN timeout_seconds INTEGER;
ALTER TABLE tasks ADD COLUMN cache_key TEXT;
ALTER TABLE tasks ADD COLUMN invalidated INTEGER NOT NULL DEFAULT 0;

ALTER TABLE speakers ADD COLUMN character_id TEXT REFERENCES characters(id) ON DELETE SET NULL;
ALTER TABLE speakers ADD COLUMN embedding_json TEXT;
ALTER TABLE speakers ADD COLUMN speaking_rate_cps REAL;

ALTER TABLE dialogue_segments ADD COLUMN emotion_override TEXT;
ALTER TABLE dialogue_segments ADD COLUMN style_instruction TEXT;
ALTER TABLE dialogue_segments ADD COLUMN confidence REAL;
ALTER TABLE dialogue_segments ADD COLUMN is_overlapping INTEGER NOT NULL DEFAULT 0;
ALTER TABLE dialogue_segments ADD COLUMN character_id TEXT REFERENCES characters(id) ON DELETE SET NULL;
ALTER TABLE dialogue_segments ADD COLUMN tts_settings_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE dialogue_segments ADD COLUMN qa_flags_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE subtitle_styles ADD COLUMN bg_color TEXT NOT NULL DEFAULT '#000000';
ALTER TABLE subtitle_styles ADD COLUMN margin_l INTEGER NOT NULL DEFAULT 24;
ALTER TABLE subtitle_styles ADD COLUMN margin_r INTEGER NOT NULL DEFAULT 24;
ALTER TABLE subtitle_styles ADD COLUMN line_spacing REAL NOT NULL DEFAULT 0.0;
ALTER TABLE subtitle_styles ADD COLUMN max_chars_per_line INTEGER NOT NULL DEFAULT 42;
ALTER TABLE subtitle_styles ADD COLUMN safe_area_pct REAL NOT NULL DEFAULT 5.0;

CREATE INDEX IF NOT EXISTS idx_tasks_dispatch_priority ON tasks(status, priority DESC, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_media_assets_episode ON media_assets(episode_id, role);
CREATE INDEX IF NOT EXISTS idx_dialogue_segments_episode ON dialogue_segments(episode_id, segment_index);
CREATE INDEX IF NOT EXISTS idx_subtitles_episode ON subtitles(episode_id, start_ms);
CREATE INDEX IF NOT EXISTS idx_speakers_character ON speakers(character_id);
CREATE INDEX IF NOT EXISTS idx_dialogue_character ON dialogue_segments(character_id);
