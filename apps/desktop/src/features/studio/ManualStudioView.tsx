import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type {
  AudioMixConfig,
  DialogueSegmentRecord,
  SubtitleStyleRecord,
} from "@xakustudio/shared";
import {
  AudioWaveform,
  Layers,
  Pause,
  Play,
  RefreshCw,
  Save,
  Sliders,
  Volume2,
  Wand2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import {
  buildProjectAudioMix,
  getAudioMixState,
  getProjectSummary,
  getSegmentAudioUrls,
  getTranscript,
  isTauriRuntime,
  listProjects,
  listSubtitles,
  listSubtitleStyles,
  separateProjectAudio,
  subscribeSchedulerEvents,
  syncSegmentPreview,
  synthesizeSegmentTts,
  updateSegmentSync,
  updateSegmentTranslation,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

type MonitorBus = "dubbed" | "dialogue" | "bgm" | "vocals" | "original";

const SPEAKER_COLORS = [
  "bg-blue-500/30 border-blue-400/70 text-blue-100",
  "bg-emerald-500/30 border-emerald-400/70 text-emerald-100",
  "bg-amber-500/30 border-amber-400/70 text-amber-100",
  "bg-violet-500/30 border-violet-400/70 text-violet-100",
  "bg-rose-500/30 border-rose-400/70 text-rose-100",
];

function formatTimeMs(ms: number): string {
  const safe = Math.max(0, Math.round(ms));
  const m = Math.floor(safe / 60_000);
  const s = Math.floor((safe % 60_000) / 1_000);
  const rem = safe % 1_000;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}.${String(
    rem
  ).padStart(3, "0")}`;
}

export function ManualStudioView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveProjectId = useAppStore((s) => s.setActiveProjectId);

  const videoRef = useRef<HTMLVideoElement | null>(null);
  const busAudioRef = useRef<HTMLAudioElement | null>(null);
  const lineAudioRef = useRef<HTMLAudioElement | null>(null);

  const [monitorBus, setMonitorBus] = useState<MonitorBus>("dubbed");
  const [playheadMs, setPlayheadMs] = useState(0);
  const [isPlaying, setIsPlaying] = useState(false);
  const [selectedSegId, setSelectedSegId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);

  const [startMsDraft, setStartMsDraft] = useState(0);
  const [endMsDraft, setEndMsDraft] = useState(1000);
  const [syncModeDraft, setSyncModeDraft] = useState<
    "fit_tempo" | "natural" | "manual"
  >("fit_tempo");
  const [speedDraft, setSpeedDraft] = useState(1.0);
  const [gainDraft, setGainDraft] = useState(0.0);
  const [textDraft, setTextDraft] = useState("");
  const [linePreviewUrl, setLinePreviewUrl] = useState<string | null>(null);

  const [mixConfig, setMixConfig] = useState<AudioMixConfig>({
    original_mode: "duck",
    original_gain_db: -2.0,
    duck_level_db: -14.0,
    dialogue_gain_db: 1.0,
    normalize_loudness: true,
    use_separated_bgm: true,
  });

  const projectsQuery = useQuery({
    queryKey: ["projects", "list"],
    queryFn: listProjects,
    enabled: inTauri,
  });

  useEffect(() => {
    if (!activeProjectId && projectsQuery.data && projectsQuery.data.length > 0) {
      setActiveProjectId(projectsQuery.data[0].id);
    }
  }, [activeProjectId, projectsQuery.data, setActiveProjectId]);

  const summaryQuery = useQuery({
    queryKey: ["projects", "summary", activeProjectId],
    queryFn: () => getProjectSummary(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const transcriptQuery = useQuery({
    queryKey: ["transcript", activeProjectId],
    queryFn: () => getTranscript(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const mixQuery = useQuery({
    queryKey: ["studio", "mix", activeProjectId],
    queryFn: () => getAudioMixState(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const ttsUrlsQuery = useQuery({
    queryKey: ["tts-urls", activeProjectId],
    queryFn: () => getSegmentAudioUrls(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const stylesQuery = useQuery({
    queryKey: ["subtitles", "styles", activeProjectId],
    queryFn: () => listSubtitleStyles(activeProjectId ?? undefined),
    enabled: inTauri,
  });

  const cuesQuery = useQuery({
    queryKey: ["subtitles", "list", activeProjectId],
    queryFn: () => listSubtitles(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  useEffect(() => {
    if (mixQuery.data?.config) {
      setMixConfig({
        ...mixQuery.data.config,
        use_separated_bgm: mixQuery.data.config.use_separated_bgm ?? true,
      });
    }
  }, [mixQuery.data?.config]);

  useEffect(() => {
    if (!inTauri || !activeProjectId) return;
    let disposed = false;
    let unsub: (() => void) | undefined;
    subscribeSchedulerEvents(
      (task) => {
        if (disposed || task.project_id !== activeProjectId) return;
        if (task.task_type === "audio.persist_stems" && task.status === "completed") {
          setFeedback("Separated BGM and original vocal stems are ready.");
          queryClient.invalidateQueries({
            queryKey: ["studio", "mix", activeProjectId],
          });
        } else if (
          (task.task_type === "audio.separate" ||
            task.task_type === "audio.persist_stems") &&
          task.status === "failed"
        ) {
          setFeedback(
            task.error_message || "Background audio separation failed."
          );
        }
      },
      () => {}
    ).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unsub = fn;
      }
    });
    return () => {
      disposed = true;
      unsub?.();
    };
  }, [inTauri, activeProjectId, queryClient]);

  const segments = useMemo(
    () => transcriptQuery.data?.segments ?? [],
    [transcriptQuery.data?.segments]
  );
  const speakers = useMemo(
    () => transcriptQuery.data?.speakers ?? [],
    [transcriptQuery.data?.speakers]
  );

  useEffect(() => {
    if (!selectedSegId && segments.length > 0) {
      setSelectedSegId(segments[0].id);
    } else if (
      selectedSegId &&
      segments.length > 0 &&
      !segments.some((s) => s.id === selectedSegId)
    ) {
      setSelectedSegId(segments[0].id);
    }
  }, [segments, selectedSegId]);

  const selectedSegment: DialogueSegmentRecord | null = useMemo(
    () => segments.find((s) => s.id === selectedSegId) ?? null,
    [segments, selectedSegId]
  );

  useEffect(() => {
    if (!selectedSegment) return;
    setStartMsDraft(selectedSegment.start_ms);
    setEndMsDraft(selectedSegment.end_ms);
    const mode = selectedSegment.sync_mode;
    setSyncModeDraft(
      mode === "natural" || mode === "manual" ? mode : "fit_tempo"
    );
    setSpeedDraft(selectedSegment.speed_ratio || 1.0);
    setGainDraft(selectedSegment.gain_db || 0.0);
    setTextDraft(selectedSegment.translated_text);
    const syncedUrl = mixQuery.data?.synced_segment_urls[selectedSegment.id];
    const rawUrl = ttsUrlsQuery.data?.[selectedSegment.id];
    setLinePreviewUrl(syncedUrl ?? rawUrl ?? null);
  }, [
    selectedSegment,
    mixQuery.data?.synced_segment_urls,
    ttsUrlsQuery.data,
  ]);

  const speakerIndexMap = useMemo(() => {
    const map = new Map<string, number>();
    speakers.forEach((sp, idx) => map.set(sp.id, idx));
    return map;
  }, [speakers]);

  const speakerNameMap = useMemo(() => {
    const map = new Map<string, string>();
    speakers.forEach((sp) => map.set(sp.id, sp.display_name));
    return map;
  }, [speakers]);

  const totalDurationMs = useMemo(() => {
    const mediaMs = summaryQuery.data?.inspection?.duration_ms ?? 0;
    const maxSegMs = segments.reduce((acc, s) => Math.max(acc, s.end_ms), 0);
    return Math.max(mediaMs, maxSegMs, 1000);
  }, [summaryQuery.data?.inspection?.duration_ms, segments]);

  const activeBusUrl = useMemo(() => {
    if (monitorBus === "dubbed") {
      return mixQuery.data?.dubbed_mix_url ?? null;
    }
    if (monitorBus === "dialogue") {
      return mixQuery.data?.dialogue_bus_url ?? null;
    }
    if (monitorBus === "bgm") {
      return mixQuery.data?.bgm_stem_url ?? null;
    }
    if (monitorBus === "vocals") {
      return mixQuery.data?.vocals_stem_url ?? null;
    }
    return null;
  }, [monitorBus, mixQuery.data]);

  const activeStyle: SubtitleStyleRecord | null =
    stylesQuery.data?.[0] ?? null;

  const activeSubtitleText = useMemo(() => {
    const cues = cuesQuery.data ?? [];
    const matchedCue = cues.find(
      (c) => playheadMs >= c.start_ms && playheadMs <= c.end_ms
    );
    if (matchedCue) return matchedCue.text;
    const seg = segments.find(
      (s) => playheadMs >= s.start_ms && playheadMs <= s.end_ms
    );
    return seg?.translated_text || seg?.source_text || "";
  }, [cuesQuery.data, segments, playheadMs]);

  function seekToMs(ms: number) {
    const sec = Math.max(0, ms) / 1000;
    setPlayheadMs(Math.max(0, Math.round(ms)));
    if (videoRef.current) {
      videoRef.current.currentTime = sec;
    }
    if (busAudioRef.current && activeBusUrl) {
      busAudioRef.current.currentTime = sec;
    }
  }

  function togglePlayback() {
    const v = videoRef.current;
    const a = busAudioRef.current;
    if (!v) return;
    if (v.paused) {
      if (a && activeBusUrl) {
        a.currentTime = v.currentTime;
        void a.play();
      }
      void v.play();
      setIsPlaying(true);
    } else {
      v.pause();
      a?.pause();
      setIsPlaying(false);
    }
  }

  useEffect(() => {
    const v = videoRef.current;
    const a = busAudioRef.current;
    if (!v) return;
    v.muted = monitorBus !== "original" && Boolean(activeBusUrl);
    if (a && activeBusUrl && !v.paused) {
      a.currentTime = v.currentTime;
      void a.play();
    } else {
      a?.pause();
    }
  }, [monitorBus, activeBusUrl]);

  const saveSyncMutation = useMutation({
    mutationFn: async () => {
      if (!selectedSegment) return;
      await updateSegmentSync({
        segmentId: selectedSegment.id,
        startMs: Math.round(startMsDraft),
        endMs: Math.round(endMsDraft),
        syncMode: syncModeDraft,
        speedRatio: speedDraft,
        gainDb: gainDraft,
      });
      if (textDraft !== selectedSegment.translated_text) {
        await updateSegmentTranslation(selectedSegment.id, textDraft);
      }
    },
    onSuccess: () => {
      setFeedback("Saved line timing, sync settings, and text.");
      if (activeProjectId) {
        queryClient.invalidateQueries({
          queryKey: ["transcript", activeProjectId],
        });
      }
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const regenLineMutation = useMutation({
    mutationFn: async (segId: string) => {
      const updated = await synthesizeSegmentTts(segId);
      try {
        return await syncSegmentPreview(updated.id);
      } catch {
        return null;
      }
    },
    onSuccess: (synced) => {
      setFeedback(
        synced
          ? `Regenerated and time-aligned line (${synced.effective_tempo}x).`
          : "Regenerated character speech for this line."
      );
      if (synced?.synced_url) {
        setLinePreviewUrl(`${synced.synced_url}?t=${Date.now()}`);
      }
      if (activeProjectId) {
        queryClient.invalidateQueries({
          queryKey: ["transcript", activeProjectId],
        });
        queryClient.invalidateQueries({
          queryKey: ["tts-urls", activeProjectId],
        });
        queryClient.invalidateQueries({
          queryKey: ["studio", "mix", activeProjectId],
        });
      }
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const previewSyncedLineMutation = useMutation({
    mutationFn: async (segId: string) => {
      await updateSegmentSync({
        segmentId: segId,
        startMs: Math.round(startMsDraft),
        endMs: Math.round(endMsDraft),
        syncMode: syncModeDraft,
        speedRatio: speedDraft,
        gainDb: gainDraft,
      });
      return syncSegmentPreview(segId);
    },
    onSuccess: (res) => {
      const url = `${res.synced_url}?t=${Date.now()}`;
      setLinePreviewUrl(url);
      setFeedback(
        `Prepared ${res.effective_tempo}x synced clip (${res.synced_duration_ms} ms) via ${
          res.has_rubberband ? "rubberband" : "atempo"
        }.`
      );
      if (lineAudioRef.current) {
        lineAudioRef.current.src = url;
        void lineAudioRef.current.play();
      }
      if (activeProjectId) {
        queryClient.invalidateQueries({
          queryKey: ["transcript", activeProjectId],
        });
      }
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const separateMutation = useMutation({
    mutationFn: () => separateProjectAudio(activeProjectId!),
    onSuccess: () => {
      setFeedback(
        "Queued HDemucs background audio separation (BGM + SFX vs. original vocals)."
      );
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const buildMixMutation = useMutation({
    mutationFn: () => buildProjectAudioMix(activeProjectId!, mixConfig),
    onSuccess: (res) => {
      setFeedback(
        `Built dubbed mix from ${res.synced_segment_count} aligned lines (${
          res.has_rubberband ? "rubberband" : "atempo"
        }${res.used_bgm_stem ? ", clean BGM stem" : ", original mix"} + sidechain ducking).`
      );
      setMonitorBus("dubbed");
      queryClient.invalidateQueries({
        queryKey: ["studio", "mix", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const origWave = useMemo(
    () => summaryQuery.data?.waveform_peaks ?? [],
    [summaryQuery.data?.waveform_peaks]
  );
  const dubbedWave = useMemo(
    () => mixQuery.data?.dubbed_waveform_peaks ?? [],
    [mixQuery.data?.dubbed_waveform_peaks]
  );
  const bgmWave = useMemo(
    () => mixQuery.data?.bgm_waveform_peaks ?? [],
    [mixQuery.data?.bgm_waveform_peaks]
  );
  const sampleWave = (peaks: number[], count: number) => {
    if (peaks.length === 0) return [];
    const step = peaks.length / count;
    return Array.from({ length: count }, (_, idx) => {
      const i = Math.min(peaks.length - 1, Math.floor(idx * step));
      return peaks[i] ?? 0;
    });
  };
  const origBars = useMemo(() => sampleWave(origWave, 140), [origWave]);
  const dubbedBars = useMemo(() => sampleWave(dubbedWave, 140), [dubbedWave]);
  const bgmBars = useMemo(() => sampleWave(bgmWave, 140), [bgmWave]);

  return (
    <div className="space-y-6">
      <PageHeader
        title="Manual Studio & Timeline"
        description="Align dialogue timing, separate clean BGM stems, duck original audio, preview waveforms, and regenerate individual lines."
        actions={
          <>
            <select
              aria-label="Active Project"
              className="rounded-lg border border-border bg-surface-elevated px-2.5 py-1.5 text-xs text-foreground"
              value={activeProjectId ?? ""}
              onChange={(e) => setActiveProjectId(e.target.value || null)}
            >
              {projectsQuery.data?.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.source_lang} → {p.target_lang})
                </option>
              ))}
              {(!projectsQuery.data || projectsQuery.data.length === 0) && (
                <option value="">No project selected</option>
              )}
            </select>

            <Button
              size="sm"
              variant="secondary"
              onClick={() => separateMutation.mutate()}
              disabled={!inTauri || !activeProjectId || separateMutation.isPending}
            >
              <Layers className="h-3.5 w-3.5" />
              {separateMutation.isPending
                ? "Queuing..."
                : "Separate Vocals & BGM"}
            </Button>

            <Button
              size="sm"
              onClick={() => buildMixMutation.mutate()}
              disabled={!inTauri || !activeProjectId || buildMixMutation.isPending}
            >
              <AudioWaveform className="h-3.5 w-3.5" />
              {buildMixMutation.isPending ? "Mixing Audio..." : "Build Audio Mix"}
            </Button>
          </>
        }
      />

      {feedback && (
        <div className="rounded-md border border-border bg-surface-elevated px-3 py-2 text-xs text-foreground">
          {feedback}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Play className="h-4 w-4 text-primary" />
              Synchronized Preview
            </CardTitle>
            <div className="flex flex-wrap items-center gap-1.5">
              {(
                [
                  ["dubbed", "Dubbed Mix"],
                  ["dialogue", "Dialogue Only"],
                  ["bgm", "Clean BGM"],
                  ["vocals", "Original Vocals"],
                  ["original", "Original Audio"],
                ] as const
              ).map(([mode, label]) => {
                const unavailable =
                  (mode === "bgm" && !mixQuery.data?.bgm_stem_url) ||
                  (mode === "vocals" && !mixQuery.data?.vocals_stem_url);
                return (
                  <button
                    key={mode}
                    type="button"
                    disabled={unavailable}
                    onClick={() => setMonitorBus(mode)}
                    className={`rounded px-2.5 py-1 text-xs font-medium transition-colors ${
                      unavailable
                        ? "border border-border bg-surface text-muted-foreground/40 cursor-not-allowed"
                        : monitorBus === mode
                          ? "bg-primary text-primary-foreground cursor-pointer"
                          : "border border-border bg-surface text-muted-foreground hover:text-foreground cursor-pointer"
                    }`}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="relative overflow-hidden rounded-lg border border-border bg-black">
              {summaryQuery.data?.source_preview_url ? (
                <video
                  ref={videoRef}
                  src={summaryQuery.data.source_preview_url}
                  className="aspect-video w-full object-contain"
                  muted={monitorBus !== "original" && Boolean(activeBusUrl)}
                  onTimeUpdate={(e) => {
                    const ms = Math.round(e.currentTarget.currentTime * 1000);
                    setPlayheadMs(ms);
                  }}
                  onPlay={() => {
                    setIsPlaying(true);
                    if (busAudioRef.current && activeBusUrl && videoRef.current) {
                      busAudioRef.current.currentTime = videoRef.current.currentTime;
                      void busAudioRef.current.play();
                    }
                  }}
                  onPause={() => {
                    setIsPlaying(false);
                    busAudioRef.current?.pause();
                  }}
                  onSeeked={() => {
                    if (busAudioRef.current && videoRef.current) {
                      busAudioRef.current.currentTime = videoRef.current.currentTime;
                    }
                  }}
                />
              ) : (
                <div className="flex aspect-video items-center justify-center px-4 text-center text-xs text-muted-foreground">
                  Import a source video in Projects to preview synchronized dubbing.
                </div>
              )}

              {activeSubtitleText && (
                <div
                  className="pointer-events-none absolute inset-x-4 flex justify-center text-center"
                  style={{
                    bottom:
                      activeStyle?.alignment && activeStyle.alignment >= 7
                        ? "auto"
                        : `${Math.max(12, (activeStyle?.margin_v ?? 36) * 0.6)}px`,
                    top:
                      activeStyle?.alignment && activeStyle.alignment >= 7
                        ? `${Math.max(12, (activeStyle?.margin_v ?? 36) * 0.6)}px`
                        : "auto",
                  }}
                >
                  <span
                    className="rounded px-2.5 py-1 leading-snug"
                    style={{
                      fontFamily: activeStyle?.font_family ?? "Noto Sans Khmer",
                      fontSize: `${Math.max(14, (activeStyle?.font_size ?? 24) * 0.75)}px`,
                      fontWeight: activeStyle?.font_weight ?? 600,
                      color: activeStyle?.text_color ?? "#FFFFFF",
                      backgroundColor: `rgba(0, 0, 0, ${activeStyle?.bg_opacity ?? 0.45})`,
                      textShadow: `0 1px ${activeStyle?.outline_width ?? 2}px ${
                        activeStyle?.outline_color ?? "#000000"
                      }`,
                    }}
                  >
                    {activeSubtitleText}
                  </span>
                </div>
              )}
            </div>

            <audio
              ref={busAudioRef}
              src={activeBusUrl ? `${activeBusUrl}?bus=${monitorBus}` : undefined}
              className="hidden"
            />
            <audio ref={lineAudioRef} className="hidden" />

            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={togglePlayback}
                  disabled={!summaryQuery.data?.source_preview_url}
                >
                  {isPlaying ? (
                    <Pause className="h-3.5 w-3.5" />
                  ) : (
                    <Play className="h-3.5 w-3.5" />
                  )}
                  {isPlaying ? "Pause" : "Play"}
                </Button>
                <span className="font-mono text-xs text-muted-foreground tabular-nums">
                  {formatTimeMs(playheadMs)} / {formatTimeMs(totalDurationMs)}
                </span>
              </div>

              <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                <Badge tone={mixQuery.data?.dubbed_mix_url ? "success" : "neutral"}>
                  {mixQuery.data?.dubbed_mix_url ? "Mix Ready" : "Mix Not Built"}
                </Badge>
                <Badge
                  tone={mixQuery.data?.has_separated_stems ? "success" : "neutral"}
                >
                  {mixQuery.data?.has_separated_stems
                    ? "BGM Stem Ready"
                    : "No BGM Stem"}
                </Badge>
                <Badge tone="neutral">
                  {mixQuery.data?.has_rubberband ? "Rubberband" : "ATempo"}
                </Badge>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Volume2 className="h-4 w-4 text-primary" />
              Audio Mix & Ducking
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <label className="font-medium text-muted-foreground">
                Original Audio Handling
              </label>
              <select
                aria-label="Original Audio Handling"
                className="w-full rounded-md border border-border bg-surface px-2.5 py-1.5 text-sm text-foreground"
                value={mixConfig.original_mode}
                onChange={(e) =>
                  setMixConfig((c) => ({
                    ...c,
                    original_mode: e.target.value as AudioMixConfig["original_mode"],
                  }))
                }
              >
                <option value="duck">Sidechain Duck Under Dialogue</option>
                <option value="blend">Fixed Blend Level</option>
                <option value="mute">Mute Original (Dialogue Only)</option>
              </select>
            </div>

            <div className="space-y-1">
              <div className="flex justify-between">
                <span className="text-muted-foreground">Dialogue Bus Gain</span>
                <span className="font-mono">{mixConfig.dialogue_gain_db.toFixed(1)} dB</span>
              </div>
              <input
                type="range"
                min={-12}
                max={12}
                step={0.5}
                value={mixConfig.dialogue_gain_db}
                onChange={(e) =>
                  setMixConfig((c) => ({
                    ...c,
                    dialogue_gain_db: parseFloat(e.target.value),
                  }))
                }
                className="w-full accent-primary"
              />
            </div>

            <div className="space-y-1">
              <div className="flex justify-between">
                <span className="text-muted-foreground">Original Base Gain</span>
                <span className="font-mono">{mixConfig.original_gain_db.toFixed(1)} dB</span>
              </div>
              <input
                type="range"
                min={-24}
                max={6}
                step={0.5}
                value={mixConfig.original_gain_db}
                onChange={(e) =>
                  setMixConfig((c) => ({
                    ...c,
                    original_gain_db: parseFloat(e.target.value),
                  }))
                }
                className="w-full accent-primary"
              />
            </div>

            {mixConfig.original_mode === "duck" && (
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span className="text-muted-foreground">Duck Depth</span>
                  <span className="font-mono">{mixConfig.duck_level_db.toFixed(1)} dB</span>
                </div>
                <input
                  type="range"
                  min={-24}
                  max={-2}
                  step={1}
                  value={mixConfig.duck_level_db}
                  onChange={(e) =>
                    setMixConfig((c) => ({
                      ...c,
                      duck_level_db: parseFloat(e.target.value),
                    }))
                  }
                  className="w-full accent-primary"
                />
              </div>
            )}

            <label className="flex items-center gap-2 pt-1 text-foreground cursor-pointer">
              <input
                type="checkbox"
                checked={mixConfig.normalize_loudness}
                onChange={(e) =>
                  setMixConfig((c) => ({
                    ...c,
                    normalize_loudness: e.target.checked,
                  }))
                }
                className="accent-primary"
              />
              <span>EBU R128 Loudness Normalization (-16 LUFS)</span>
            </label>

            <label className="flex items-center gap-2 text-foreground cursor-pointer">
              <input
                type="checkbox"
                checked={mixConfig.use_separated_bgm ?? true}
                onChange={(e) =>
                  setMixConfig((c) => ({
                    ...c,
                    use_separated_bgm: e.target.checked,
                  }))
                }
                className="accent-primary"
              />
              <span>Use separated BGM stem (mute original vocals)</span>
            </label>
          </CardContent>
        </Card>
      </div>

      {/* Multi-Track Interactive Timeline */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center justify-between text-base">
            <span className="flex items-center gap-2">
              <Sliders className="h-4 w-4 text-primary" />
              Multi-Track Waveform & Dialogue Timeline
            </span>
            <span className="font-mono text-xs font-normal text-muted-foreground">
              {segments.length} dialogue segments
            </span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div
            role="region"
            aria-label="Timeline Scrubber"
            onClick={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              const ratio = Math.min(
                1,
                Math.max(0, (e.clientX - rect.left) / Math.max(1, rect.width))
              );
              seekToMs(ratio * totalDurationMs);
            }}
            className="relative space-y-2 rounded-lg border border-border bg-surface p-3 cursor-pointer select-none"
          >
            {/* Playhead needle */}
            <div
              className="pointer-events-none absolute top-0 bottom-0 z-10 w-0.5 bg-primary"
              style={{
                left: `${Math.min(100, Math.max(0, (playheadMs / totalDurationMs) * 100))}%`,
              }}
            />

            {/* Track 1: Original Waveform */}
            <div>
              <div className="mb-1 text-[10px] uppercase tracking-wider text-muted-foreground">
                Original Audio Waveform
              </div>
              <div className="flex h-10 items-center gap-0.5 rounded bg-background/60 px-1">
                {origBars.length > 0 ? (
                  origBars.map((amp, i) => (
                    <div
                      key={i}
                      className="flex-1 rounded-xs bg-muted-foreground/50"
                      style={{ height: `${Math.max(10, Math.round(amp * 100))}%` }}
                    />
                  ))
                ) : (
                  <span className="text-[11px] text-muted-foreground px-2">
                    No source audio waveform
                  </span>
                )}
              </div>
            </div>

            {/* Track 1b: Separated Clean BGM Waveform */}
            {bgmBars.length > 0 && (
              <div>
                <div className="mb-1 text-[10px] uppercase tracking-wider text-emerald-700 dark:text-emerald-400">
                  Separated BGM &amp; SFX Stem Waveform
                </div>
                <div className="flex h-10 items-center gap-0.5 rounded bg-background/60 px-1">
                  {bgmBars.map((amp, i) => (
                    <div
                      key={i}
                      className="flex-1 rounded-xs bg-emerald-400/70"
                      style={{
                        height: `${Math.max(10, Math.round(amp * 100))}%`,
                      }}
                    />
                  ))}
                </div>
              </div>
            )}

            {/* Track 2: Dubbed Mix Waveform */}
            <div>
              <div className="mb-1 text-[10px] uppercase tracking-wider text-primary/90">
                Dubbed Mix Waveform
              </div>
              <div className="flex h-10 items-center gap-0.5 rounded bg-background/60 px-1">
                {dubbedBars.length > 0 ? (
                  dubbedBars.map((amp, i) => (
                    <div
                      key={i}
                      className="flex-1 rounded-xs bg-primary/80"
                      style={{ height: `${Math.max(10, Math.round(amp * 100))}%` }}
                    />
                  ))
                ) : (
                  <span className="text-[11px] text-muted-foreground px-2">
                    Click &ldquo;Build Audio Mix&rdquo; to render synchronized Khmer dubbing track
                  </span>
                )}
              </div>
            </div>

            {/* Track 3: Dialogue Blocks */}
            <div>
              <div className="mb-1 text-[10px] uppercase tracking-wider text-muted-foreground">
                Dialogue Segments (click block to inspect & edit)
              </div>
              <div className="relative h-12 rounded bg-background/60">
                {segments.map((seg) => {
                  const leftPct = (seg.start_ms / totalDurationMs) * 100;
                  const widthPct = Math.max(
                    1.2,
                    ((seg.end_ms - seg.start_ms) / totalDurationMs) * 100
                  );
                  const spIdx = seg.speaker_id
                    ? speakerIndexMap.get(seg.speaker_id) ?? 0
                    : 0;
                  const colorCls = SPEAKER_COLORS[spIdx % SPEAKER_COLORS.length];
                  const active = seg.id === selectedSegId;
                  const overflows =
                    seg.sync_mode === "natural" &&
                    seg.tts_duration_ms !== null &&
                    seg.tts_duration_ms > seg.end_ms - seg.start_ms;

                  return (
                    <button
                      key={seg.id}
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedSegId(seg.id);
                        seekToMs(seg.start_ms);
                      }}
                      title={`${speakerNameMap.get(seg.speaker_id ?? "") ?? "Speaker"}: ${
                        seg.translated_text || seg.source_text
                      }`}
                      style={{ left: `${leftPct}%`, width: `${widthPct}%` }}
                      className={`absolute top-1.5 bottom-1.5 overflow-hidden rounded border px-1.5 text-left text-[10px] font-medium transition-all cursor-pointer ${colorCls} ${
                        active ? "ring-2 ring-primary" : ""
                      } ${overflows ? "border-amber-400" : ""}`}
                    >
                      <span className="block truncate">
                        #{seg.segment_index + 1}{" "}
                        {seg.translated_text || seg.source_text}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Selected Line Inspector */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center justify-between text-base">
            <span>Line Sync & Regeneration Inspector</span>
            {selectedSegment && (
              <span className="font-mono text-xs font-normal text-muted-foreground">
                Slot: {selectedSegment.end_ms - selectedSegment.start_ms} ms
                {selectedSegment.tts_duration_ms
                  ? ` · Raw TTS: ${selectedSegment.tts_duration_ms} ms`
                  : ""}
              </span>
            )}
          </CardTitle>
        </CardHeader>
        <CardContent>
          {selectedSegment ? (
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <div className="space-y-3">
                <div className="rounded border border-border bg-surface p-2.5 text-xs">
                  <div className="mb-1 flex items-center justify-between text-muted-foreground">
                    <span>
                      Speaker:{" "}
                      <strong className="text-foreground">
                        {speakerNameMap.get(selectedSegment.speaker_id ?? "") ??
                          "Unassigned"}
                      </strong>
                    </span>
                    <Badge tone="neutral">{selectedSegment.emotion_est}</Badge>
                  </div>
                  <div className="text-muted-foreground">
                    {selectedSegment.source_text}
                  </div>
                </div>

                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    Khmer / Target Dialogue
                  </label>
                  <textarea
                    rows={3}
                    className="w-full rounded-md border border-border bg-surface px-2.5 py-1.5 text-sm text-foreground"
                    value={textDraft}
                    onChange={(e) => setTextDraft(e.target.value)}
                  />
                </div>
              </div>

              <div className="space-y-3 text-xs">
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="mb-1 block text-muted-foreground">
                      Start (ms)
                    </label>
                    <div className="flex gap-1">
                      <input
                        type="number"
                        className="w-full rounded border border-border bg-surface px-2 py-1 font-mono text-foreground"
                        value={startMsDraft}
                        onChange={(e) =>
                          setStartMsDraft(Math.max(0, Number(e.target.value)))
                        }
                      />
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() =>
                          setStartMsDraft((v) => Math.max(0, v - 100))
                        }
                      >
                        -100
                      </Button>
                    </div>
                  </div>
                  <div>
                    <label className="mb-1 block text-muted-foreground">
                      End (ms)
                    </label>
                    <div className="flex gap-1">
                      <input
                        type="number"
                        className="w-full rounded border border-border bg-surface px-2 py-1 font-mono text-foreground"
                        value={endMsDraft}
                        onChange={(e) =>
                          setEndMsDraft(Math.max(startMsDraft + 100, Number(e.target.value)))
                        }
                      />
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() => setEndMsDraft((v) => v + 100)}
                      >
                        +100
                      </Button>
                    </div>
                  </div>
                </div>

                <div className="grid grid-cols-3 gap-2">
                  <div>
                    <label className="mb-1 block text-muted-foreground">
                      Sync Mode
                    </label>
                    <select
                      className="w-full rounded border border-border bg-surface px-2 py-1 text-foreground"
                      value={syncModeDraft}
                      onChange={(e) =>
                        setSyncModeDraft(
                          e.target.value as "fit_tempo" | "natural" | "manual"
                        )
                      }
                    >
                      <option value="fit_tempo">Fit Slot Tempo</option>
                      <option value="natural">Natural 1.0x</option>
                      <option value="manual">Manual Speed</option>
                    </select>
                  </div>
                  <div>
                    <label className="mb-1 block text-muted-foreground">
                      Speed ({speedDraft.toFixed(2)}x)
                    </label>
                    <input
                      type="range"
                      min={0.5}
                      max={2.0}
                      step={0.05}
                      disabled={syncModeDraft !== "manual"}
                      value={speedDraft}
                      onChange={(e) => setSpeedDraft(parseFloat(e.target.value))}
                      className="w-full accent-primary"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-muted-foreground">
                      Gain ({gainDraft.toFixed(1)} dB)
                    </label>
                    <input
                      type="range"
                      min={-12}
                      max={12}
                      step={0.5}
                      value={gainDraft}
                      onChange={(e) => setGainDraft(parseFloat(e.target.value))}
                      className="w-full accent-primary"
                    />
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <Button
                    size="sm"
                    onClick={() => saveSyncMutation.mutate()}
                    disabled={saveSyncMutation.isPending}
                  >
                    <Save className="h-3.5 w-3.5" />
                    Save Timing & Text
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() =>
                      previewSyncedLineMutation.mutate(selectedSegment.id)
                    }
                    disabled={previewSyncedLineMutation.isPending}
                  >
                    <Play className="h-3.5 w-3.5" />
                    Audition Aligned Clip
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => regenLineMutation.mutate(selectedSegment.id)}
                    disabled={regenLineMutation.isPending}
                  >
                    {regenLineMutation.isPending ? (
                      <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Wand2 className="h-3.5 w-3.5" />
                    )}
                    Regenerate Line TTS
                  </Button>
                </div>

                {linePreviewUrl && (
                  <audio controls src={linePreviewUrl} className="h-8 w-full" />
                )}
              </div>
            </div>
          ) : (
            <p className="text-xs text-muted-foreground">
              No dialogue segments available yet. Run Transcription &amp;
              Translation first.
            </p>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
