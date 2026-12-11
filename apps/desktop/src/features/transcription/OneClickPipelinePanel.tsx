import { useState } from "react";
import { useIsMutating, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { AutoDubConfig } from "@xakustudio/shared";
import {
  AudioLines,
  CheckCircle2,
  Film,
  Languages,
  PauseCircle,
  Play,
  RefreshCw,
  RotateCcw,
  Sparkles,
  Square,
  XCircle,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  cancelAutoDubPipeline,
  getAutoDubStatus,
  isTauriRuntime,
  resumeAutoDubPipeline,
  startAutoDubPipeline,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

const TASK_LABELS: Record<string, string> = {
  "stt.transcribe": "Speech recognition",
  "diarization.run": "Speaker detection",
  "voice.analyze": "Voice analysis",
  "audio.separate": "Separate BGM & Vocals",
  "audio.persist_stems": "Save Separated Stems",
  "transcript.persist": "Save Transcript",
  "speakers.apply": "Assign Speakers",
  "pipeline.ensure_speakers": "Default Speaker Setup",
  "pipeline.analyze_emotions": "Emotion Detection",
  "pipeline.review_gate": "Manual Review Gate",
  "pipeline.translate": "Khmer Translation",
  "pipeline.synthesize_tts": "Khmer Speech Synthesis",
  "pipeline.mix_and_subtitles": "Audio Sync & Subtitles",
  "export.render": "Render Video & QA",
};

const RERUN_STAGE_BY_TASK: Record<string, string> = {
  "stt.transcribe": "transcription",
  "diarization.run": "diarization",
  "pipeline.analyze_emotions": "emotion",
  "pipeline.translate": "translation",
  "pipeline.synthesize_tts": "tts",
  "audio.separate": "separation",
  "pipeline.mix_and_subtitles": "mix",
  "export.render": "export",
};

function statusTone(
  status: string
): "success" | "danger" | "warning" | "primary" | "neutral" {
  switch (status) {
    case "completed":
      return "success";
    case "running":
      return "primary";
    case "queued":
      return "warning";
    case "failed":
    case "interrupted":
    case "cancelled":
      return "danger";
    default:
      return "neutral";
  }
}

interface OneClickPipelinePanelProps {
  projectId: string | null;
  hfMissing: boolean;
  geminiMissing: boolean;
  hasAudio: boolean | undefined;
  translated: number;
  totalLines: number;
  projectBusy: boolean;
  onReview: () => void;
}

export function OneClickPipelinePanel({
  projectId,
  hfMissing,
  geminiMissing,
  hasAudio,
  translated,
  totalLines,
  projectBusy,
  onReview,
}: OneClickPipelinePanelProps) {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const setActiveSection = useAppStore((s) => s.setActiveSection);

  const [feedback, setFeedback] = useState<string | null>(null);
  const [presetMode, setPresetMode] = useState<"performance" | "balanced" | "quality" | "custom">("balanced");
  const [config, setConfig] = useState<AutoDubConfig>({
    model_size: "auto",
    include_diarization: true,
    scene_context: "",
    translation_model: "gemini-4-hydrogen",
    translation_provider_id: "gemini",
    cloud_consent: true,
    analyze_emotions: true,
    pause_after_transcription: false,
    pause_after_translation: false,
    custom_instructions: "",
    audio_mix: {
      original_mode: "duck",
      original_gain_db: -2.0,
      duck_level_db: -14.0,
      dialogue_gain_db: 1.0,
      normalize_loudness: true,
      use_separated_bgm: true,
    },
    auto_export: true,
    separate_audio: false,
    export_config: {
      encoder: "auto",
      quality_preset: "balanced",
      subtitle_mode: "burn_in",
      audio_source: "dubbed_mix",
      audio_bitrate_kbps: 192,
      style_id: "default-khmer",
      mask_bottom_subtitle_bar: false,
      mask_height_pct: 0.14,
      output_filename: null,
    },
  });

  function applyPresetMode(mode: "performance" | "balanced" | "quality" | "custom") {
    setPresetMode(mode);
    if (mode === "performance") {
      setConfig((c) => ({
        ...c,
        model_size: "small",
        separate_audio: false,
        analyze_emotions: false,
        export_config: { ...c.export_config, quality_preset: "fast" },
      }));
    } else if (mode === "balanced") {
      setConfig((c) => ({
        ...c,
        model_size: "auto",
        analyze_emotions: true,
        export_config: { ...c.export_config, quality_preset: "balanced" },
      }));
    } else if (mode === "quality") {
      setConfig((c) => ({
        ...c,
        model_size: "large-v3-turbo",
        separate_audio: true,
        analyze_emotions: true,
        export_config: { ...c.export_config, quality_preset: "high" },
      }));
    }
  }

  const statusQuery = useQuery({
    queryKey: ["pipeline", "status", projectId],
    queryFn: () => getAutoDubStatus(projectId!),
    enabled: inTauri && Boolean(projectId),
    refetchInterval: (q) =>
      q.state.data?.overall_status === "running" ? 1_500 : false,
  });

  const runStatus = statusQuery.data;
  const isRunning = runStatus?.overall_status === "running";
  const isPausedReview = Boolean(runStatus?.paused_for_review);
  const saved = Boolean(config.use_saved_translations);
  const usingCloudTranslation = (config.translation_provider_id ?? "gemini") === "gemini";
  const needsLines = saved && (!totalLines || translated !== totalLines);
  const needsMedia = !projectId || hasAudio === false;
  const needsKey = !saved && usingCloudTranslation && geminiMissing;
  const needsConsent = !saved && usingCloudTranslation && config.cloud_consent === false;
  const savingLines = useIsMutating({ mutationKey: ["translation", "save", projectId] }) > 0;

  const startMutation = useMutation({
    mutationFn: () => startAutoDubPipeline(projectId!, {
      ...config,
      include_diarization: !saved && !hfMissing && config.include_diarization,
    }),
    onSuccess: (st) => {
      setFeedback(`Started dubbing with ${st.total_steps} steps.`);
      queryClient.setQueryData(["pipeline", "status", st.project_id], st);
      queryClient.invalidateQueries({ queryKey: ["transcript", projectId] });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const resumeMutation = useMutation({
    mutationFn: () =>
      resumeAutoDubPipeline(projectId!, runStatus?.pipeline_run_id ?? undefined),
    onSuccess: (st) => {
      setFeedback("Resumed pipeline from last incomplete step.");
      queryClient.setQueryData(["pipeline", "status", st.project_id], st);
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const cancelMutation = useMutation({
    mutationFn: () =>
      cancelAutoDubPipeline(projectId!, runStatus?.pipeline_run_id ?? undefined),
    onSuccess: (st) => {
      setFeedback("Cancellation requested. Waiting for active processing to stop.");
      queryClient.setQueryData(["pipeline", "status", st.project_id], st);
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  return (
    <Card className="overflow-hidden border-primary/30">
      <CardHeader className="pb-2">
        <CardTitle className="flex flex-wrap items-center justify-between gap-2 text-base">
          <span className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-primary" />
            Dubbing setup
          </span>
          {runStatus && runStatus.total_steps > 0 && (
            <div className="flex items-center gap-2 text-xs font-normal">
              <Badge tone={statusTone(runStatus.overall_status)}>
                {runStatus.overall_status}
              </Badge>
              <span className="font-mono text-muted-foreground">
                {runStatus.completed_steps}/{runStatus.total_steps} steps ·{" "}
                {Math.round(runStatus.overall_progress)}%
                {runStatus.estimated_remaining_seconds != null &&
                runStatus.estimated_remaining_seconds > 0
                  ? ` · ~${Math.round(runStatus.estimated_remaining_seconds)}s left`
                  : ""}
              </span>
            </div>
          )}
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 text-xs">
        <fieldset className="grid gap-2 sm:grid-cols-2" disabled={isRunning || startMutation.isPending}>
          <legend className="mb-2 text-sm font-medium">Start from</legend>
          {[
            { value: false, label: "Source audio", detail: totalLines ? "Transcribe again and replace the current dialogue." : "Transcribe the source and translate the dialogue.", icon: AudioLines },
            { value: true, label: "Saved translations", detail: "Use your saved lines, timing, and speaker assignments.", icon: Languages },
          ].map(({ value, label, detail, icon: Icon }) => (
            <label key={label} className={`flex cursor-pointer items-start gap-3 rounded-lg border p-3 ${saved === value ? "border-primary bg-primary/8" : "border-border"}`}>
              <Icon className="mt-0.5 h-5 w-5 shrink-0 text-primary" />
              <span className="flex-1"><strong className="block text-sm">{label}</strong><span className="text-muted-foreground">{detail}</span></span>
              <input type="radio" name="dub-start" className="accent-primary" checked={saved === value}
                onChange={() => setConfig((c) => ({ ...c, use_saved_translations: value }))} />
            </label>
          ))}
        </fieldset>
          <details className="rounded-lg border border-border px-3 py-2.5">
          <summary className="cursor-pointer text-sm font-medium">Audio and export settings</summary>
          <fieldset disabled={isRunning || startMutation.isPending} className="mt-4 space-y-4">
            <div className="grid grid-cols-1 gap-3 md:grid-cols-4">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Performance Preset
                </label>
                <select
                  aria-label="Pipeline Performance Preset"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={presetMode}
                  onChange={(e) =>
                    applyPresetMode(
                      e.target.value as "performance" | "balanced" | "quality" | "custom"
                    )
                  }
                >
                  <option value="performance">Performance (Low VRAM)</option>
                  <option value="balanced">Balanced (Default)</option>
                  <option value="quality">Quality (High Accuracy)</option>
                  <option value="custom">Custom</option>
                </select>
              </div>
              {!saved && <div>
                <label className="mb-1 block text-muted-foreground">
                  Translation Engine
                </label>
                <select
                  aria-label="Pipeline Translation Provider"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.translation_provider_id ?? "gemini"}
                  onChange={(e) => {
                    setPresetMode("custom");
                    setConfig((c) => ({ ...c, translation_provider_id: e.target.value }));
                  }}
                >
                  <option value="gemini">Gemini Cloud (Context-Aware)</option>
                  <option value="local-nllb">Local NLLB-200 (Offline)</option>
                </select>
              </div>}
              {!saved && <div>
                <label className="mb-1 block text-muted-foreground">
                  Whisper Model
                </label>
                <select
                  aria-label="Pipeline Whisper Model"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.model_size}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, model_size: e.target.value }))
                  }
                >
                  <option value="auto">Auto (Project Preset)</option>
                  <option value="small">small (Fast)</option>
                  <option value="medium">medium (Balanced)</option>
                  <option value="large-v3-turbo">large-v3-turbo (High)</option>
                </select>
              </div>}
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Background Audio Mix
                </label>
                <select
                  aria-label="Pipeline Audio Mix"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.audio_mix.original_mode}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      audio_mix: {
                        ...c.audio_mix,
                        original_mode: e.target.value as
                          | "duck"
                          | "mute"
                          | "blend",
                      },
                    }))
                  }
                >
                  <option value="duck">Sidechain Duck Original</option>
                  <option value="blend">Fixed Blend</option>
                  <option value="mute">Mute Original (Dialogue Only)</option>
                </select>
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Subtitles on Export
                </label>
                <select
                  aria-label="Pipeline Subtitles"
                  disabled={!config.auto_export}
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.export_config.subtitle_mode}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      export_config: {
                        ...c.export_config,
                        subtitle_mode: e.target.value as
                          | "burn_in"
                          | "soft_track"
                          | "both"
                          | "none",
                      },
                    }))
                  }
                >
                  <option value="burn_in">Burned-In Khmer ASS</option>
                  <option value="both">Burned-In + Soft Track</option>
                  <option value="soft_track">Soft Track Only</option>
                  <option value="none">No Subtitles</option>
                </select>
              </div>
              {!saved && <div>
                <label className="mb-1 block text-muted-foreground">
                  Scene Context (optional)
                </label>
                <input
                  type="text"
                  aria-label="Scene context"
                  placeholder="e.g. Modern office drama, formal tone"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.scene_context}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, scene_context: e.target.value }))
                  }
                />
              </div>}
            </div>

              <div className="flex flex-wrap items-center gap-4 text-foreground">
                {!saved && <label className="flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={!hfMissing && config.include_diarization}
                    disabled={hfMissing}
                    onChange={(e) =>
                      setConfig((c) => ({
                        ...c,
                        include_diarization: e.target.checked,
                      }))
                    }
                    className="accent-primary"
                  />
                  <span>Multi-Speaker Diarization (requires HF_TOKEN)</span>
                </label>}

                <label className="flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={config.separate_audio ?? false}
                    onChange={(e) =>
                      setConfig((c) => ({
                        ...c,
                        separate_audio: e.target.checked,
                      }))
                    }
                    className="accent-primary"
                  />
                  <span>Separate BGM &amp; SFX (HDemucs)</span>
                </label>

                <label className="flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={config.auto_export}
                    onChange={(e) =>
                      setConfig((c) => ({ ...c, auto_export: e.target.checked }))
                    }
                    className="accent-primary"
                  />
                  <span>Auto-Export Final Video &amp; QA</span>
                </label>

                {!saved && (
                  <>
                    <label className="flex items-center gap-1.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={config.analyze_emotions ?? true}
                        onChange={(e) =>
                          setConfig((c) => ({ ...c, analyze_emotions: e.target.checked }))
                        }
                        className="accent-primary"
                      />
                      <span>Detect Dialogue Emotions</span>
                    </label>
                    <label className="flex items-center gap-1.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={config.pause_after_transcription ?? false}
                        onChange={(e) =>
                          setConfig((c) => ({ ...c, pause_after_transcription: e.target.checked }))
                        }
                        className="accent-primary"
                      />
                      <span>Pause After STT Review</span>
                    </label>
                    <label className="flex items-center gap-1.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={config.pause_after_translation ?? false}
                        onChange={(e) =>
                          setConfig((c) => ({ ...c, pause_after_translation: e.target.checked }))
                        }
                        className="accent-primary"
                      />
                      <span>Pause After Translation Review</span>
                    </label>
                    {usingCloudTranslation && (
                      <label className="flex items-center gap-1.5 cursor-pointer">
                        <input
                          type="checkbox"
                          checked={config.cloud_consent ?? true}
                          onChange={(e) =>
                            setConfig((c) => ({ ...c, cloud_consent: e.target.checked }))
                          }
                          className="accent-primary"
                        />
                        <span>Allow sending script text to Gemini Cloud</span>
                      </label>
                    )}
                  </>
                )}
              </div>
          </fieldset>
        </details>
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
          <div className="space-y-1 text-sm" aria-live="polite">
            {!inTauri ? "Open the desktop app to run a dub." : needsMedia ? (
              <Button size="sm" variant="secondary" onClick={() => setActiveSection("projects")}>Import source media</Button>
            ) : needsLines ? (
              <Button size="sm" variant="secondary" onClick={onReview}>Review translations ({translated}/{totalLines})</Button>
            ) : needsKey ? (
              <Button size="sm" variant="secondary" onClick={() => setActiveSection("models")}>Configure Gemini translation key</Button>
            ) : needsConsent ? (
              <span className="text-amber-400">Enable Gemini consent or switch to Local NLLB-200 in settings.</span>
            ) : saved ? `${translated} translated lines` : config.auto_export ? "Output · Dubbed MP4" : "Output · Audio mix and subtitles"}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {(runStatus?.can_resume || isPausedReview) && !isRunning && (
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || !projectId || resumeMutation.isPending}
                onClick={() => resumeMutation.mutate()}
              >
                {isPausedReview ? (
                  <PauseCircle className="h-3.5 w-3.5" />
                ) : (
                  <RotateCcw className="h-3.5 w-3.5" />
                )}
                {isPausedReview ? "Approve & Continue Run" : "Resume Failed / Interrupted Run"}
              </Button>
            )}

            {isRunning && (
              <Button
                size="sm"
                variant="danger"
                disabled={!inTauri || cancelMutation.isPending}
                onClick={() => cancelMutation.mutate()}
              >
                <Square className="h-3.5 w-3.5" />
                Cancel Pipeline
              </Button>
            )}

            {runStatus?.overall_status === "completed" &&
              runStatus.latest_export_id && (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setActiveSection("export")}
                >
                  <Film className="h-3.5 w-3.5" />
                  View Export &amp; QA
                </Button>
              )}

            <Button
              size="sm"
              disabled={
                !inTauri || needsMedia || needsLines || needsKey || needsConsent || isRunning || projectBusy || savingLines ||
                startMutation.isPending || resumeMutation.isPending || cancelMutation.isPending
              }
              onClick={() => startMutation.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              {isRunning ? "Dubbing in progress" : saved ? "Dub saved translations" : "Start auto-dubbing"}
            </Button>
          </div>
        </div>

        {feedback && (
          <div role="status" className="rounded border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground">
            {feedback}
          </div>
        )}

        {runStatus && runStatus.tasks.length > 0 && (
          <div className="space-y-2 pt-1">
            <div role="progressbar" aria-label="Dubbing progress" aria-valuemin={0} aria-valuemax={100} aria-valuenow={runStatus.overall_progress} className="h-2 w-full overflow-hidden rounded-full bg-muted">
              <div
                className="h-full bg-primary transition-all duration-200"
                style={{
                  width: `${runStatus.overall_progress}%`,
                }}
              />
            </div>

            <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
              {runStatus.tasks.map((t) => (
                <div
                  key={t.id}
                  className="space-y-1 rounded border border-border bg-surface p-2"
                >
                  <div className="flex items-center justify-between gap-1">
                    <span className="flex items-center gap-1 truncate font-medium text-foreground">
                      {t.status === "completed" ? (
                        <CheckCircle2 className="h-3 w-3 shrink-0 text-emerald-400" />
                      ) : t.status === "failed" ? (
                        <XCircle className="h-3 w-3 shrink-0 text-red-400" />
                      ) : null}
                      {TASK_LABELS[t.task_type] ?? t.task_type}
                    </span>
                    <div className="flex items-center gap-1 shrink-0">
                      <Badge tone={statusTone(t.status)}>{t.status}</Badge>
                      {!isRunning &&
                        projectId &&
                        RERUN_STAGE_BY_TASK[t.task_type] &&
                        (t.status === "completed" || t.status === "failed") && (
                          <button
                            type="button"
                            title="Re-run from this stage"
                            onClick={async () => {
                              try {
                                const api = await import("@/lib/tauri");
                                if (typeof api.rerunPipelineStage === "function") {
                                  const st = await api.rerunPipelineStage(
                                    projectId,
                                    RERUN_STAGE_BY_TASK[t.task_type]
                                  );
                                  queryClient.setQueryData(["pipeline", "status", st.project_id], st);
                                  setFeedback(`Re-running from stage "${RERUN_STAGE_BY_TASK[t.task_type]}".`);
                                }
                              } catch (err) {
                                setFeedback(err instanceof Error ? err.message : String(err));
                              }
                            }}
                            className="rounded p-0.5 text-muted-foreground hover:bg-surface-elevated hover:text-foreground cursor-pointer"
                          >
                            <RefreshCw className="h-3 w-3" />
                          </button>
                        )}
                    </div>
                  </div>
                  <div className="break-words text-[11px] text-muted-foreground">
                    {t.error_message || t.stage_message}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
