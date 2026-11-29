import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { AutoDubConfig } from "@xakustudio/shared";
import {
  CheckCircle2,
  Film,
  Play,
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
  subscribeSchedulerEvents,
  subscribeWorkerEvents,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

const TASK_LABELS: Record<string, string> = {
  "stt.transcribe": "1. Speech Recognition",
  "diarization.run": "2. Speaker Diarization",
  "voice.analyze": "3. Voice Analysis",
  "audio.separate": "Separate BGM & Vocals",
  "audio.persist_stems": "Save Separated Stems",
  "transcript.persist": "Save Transcript",
  "speakers.apply": "Assign Speakers",
  "pipeline.ensure_speakers": "Default Speaker Setup",
  "pipeline.translate": "Khmer Translation",
  "pipeline.synthesize_tts": "Khmer Speech Synthesis",
  "pipeline.mix_and_subtitles": "Audio Sync & Subtitles",
  "export.render": "Render MP4 & QA",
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
}

export function OneClickPipelinePanel({
  projectId,
  hfMissing,
}: OneClickPipelinePanelProps) {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const setActiveSection = useAppStore((s) => s.setActiveSection);

  const [feedback, setFeedback] = useState<string | null>(null);
  const [config, setConfig] = useState<AutoDubConfig>({
    model_size: "auto",
    include_diarization: !hfMissing,
    scene_context: "",
    translation_model: "gemini-4-hydrogen",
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

  useEffect(() => {
    setConfig((c) => ({ ...c, include_diarization: !hfMissing }));
  }, [hfMissing]);

  useEffect(() => {
    let unsubSched: (() => void) | undefined;
    let unsubWorker: (() => void) | undefined;
    const invalidate = () => {
      if (projectId) {
        queryClient.invalidateQueries({ queryKey: ["pipeline", "status", projectId] });
        queryClient.invalidateQueries({ queryKey: ["transcript", projectId] });
        queryClient.invalidateQueries({ queryKey: ["exports", projectId] });
      }
    };
    subscribeSchedulerEvents(invalidate, () => {}).then((fn) => {
      unsubSched = fn;
    });
    subscribeWorkerEvents(() => {}, invalidate).then((fn) => {
      unsubWorker = fn;
    });
    return () => {
      unsubSched?.();
      unsubWorker?.();
    };
  }, [projectId, queryClient]);

  const statusQuery = useQuery({
    queryKey: ["pipeline", "status", projectId],
    queryFn: () => getAutoDubStatus(projectId!),
    enabled: inTauri && Boolean(projectId),
    refetchInterval: (q) =>
      q.state.data?.overall_status === "running" ? 1_500 : false,
  });

  const runStatus = statusQuery.data;
  const isRunning = runStatus?.overall_status === "running";

  const startMutation = useMutation({
    mutationFn: () => startAutoDubPipeline(projectId!, config),
    onSuccess: (st) => {
      setFeedback(`Started resumable auto-dubbing DAG (${st.total_steps} steps).`);
      queryClient.invalidateQueries({ queryKey: ["pipeline", "status", projectId] });
      queryClient.invalidateQueries({ queryKey: ["transcript", projectId] });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const resumeMutation = useMutation({
    mutationFn: () =>
      resumeAutoDubPipeline(projectId!, runStatus?.pipeline_run_id ?? undefined),
    onSuccess: () => {
      setFeedback("Resumed pipeline from last incomplete step.");
      queryClient.invalidateQueries({ queryKey: ["pipeline", "status", projectId] });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const cancelMutation = useMutation({
    mutationFn: () =>
      cancelAutoDubPipeline(projectId!, runStatus?.pipeline_run_id ?? undefined),
    onSuccess: () => {
      setFeedback("Cancelled active auto-dubbing pipeline run.");
      queryClient.invalidateQueries({ queryKey: ["pipeline", "status", projectId] });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  return (
    <Card className="border-primary/30 bg-surface-elevated/30">
      <CardHeader className="pb-2">
        <CardTitle className="flex flex-wrap items-center justify-between gap-2 text-base">
          <span className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-primary" />
            One-Click Auto-Dubbing Pipeline
          </span>
          {runStatus && runStatus.total_steps > 0 && (
            <div className="flex items-center gap-2 text-xs font-normal">
              <Badge tone={statusTone(runStatus.overall_status)}>
                {runStatus.overall_status}
              </Badge>
              <span className="font-mono text-muted-foreground">
                {runStatus.completed_steps}/{runStatus.total_steps} steps ·{" "}
                {Math.round(runStatus.overall_progress)}%
              </span>
            </div>
          )}
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 text-xs">
        <div className="grid grid-cols-1 gap-3 md:grid-cols-4">
          <div>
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
          </div>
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
          <div>
            <label className="mb-1 block text-muted-foreground">
              Scene Context (optional)
            </label>
            <input
              type="text"
              placeholder="e.g. Modern office drama, formal tone"
              className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
              value={config.scene_context}
              onChange={(e) =>
                setConfig((c) => ({ ...c, scene_context: e.target.value }))
              }
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-4 text-foreground">
            <label className="flex items-center gap-1.5 cursor-pointer">
              <input
                type="checkbox"
                checked={config.include_diarization}
                onChange={(e) =>
                  setConfig((c) => ({
                    ...c,
                    include_diarization: e.target.checked,
                  }))
                }
                className="accent-primary"
              />
              <span>Multi-Speaker Diarization (requires HF_TOKEN)</span>
            </label>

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
              <span>Auto-Export Final MP4 &amp; QA</span>
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {runStatus?.can_resume && !isRunning && (
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || !projectId || resumeMutation.isPending}
                onClick={() => resumeMutation.mutate()}
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Resume Failed / Interrupted Run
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
                !inTauri || !projectId || isRunning || startMutation.isPending
              }
              onClick={() => startMutation.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              {isRunning ? "Auto-Dubbing Running..." : "Run Full Auto-Dubbing"}
            </Button>
          </div>
        </div>

        {feedback && (
          <div className="rounded border border-border bg-surface px-2.5 py-1.5 text-foreground">
            {feedback}
          </div>
        )}

        {runStatus && runStatus.tasks.length > 0 && (
          <div className="space-y-2 pt-1">
            <div className="h-2 w-full overflow-hidden rounded-full bg-surface">
              <div
                className="h-full bg-primary transition-all duration-200"
                style={{
                  width: `${Math.max(2, Math.min(100, runStatus.overall_progress))}%`,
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
                    <Badge tone={statusTone(t.status)}>{t.status}</Badge>
                  </div>
                  <div className="truncate text-[11px] text-muted-foreground">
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
