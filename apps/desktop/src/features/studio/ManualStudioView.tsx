import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type {
  AudioDspConfig,
  AudioMixConfig,
  DialogueSegmentRecord,
  SubtitleStyleRecord,
} from "@xakustudio/shared";
import {
  Activity,
  AudioWaveform,
  Clapperboard,
  Download,
  Eye,
  Film,
  Layers,
  Maximize2,
  Pause,
  Play,
  Redo2,
  RefreshCw,
  Save,
  Sliders,
  Sparkles,
  Undo2,
  Volume2,
  Wand2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import {
  analyzeDialogueTiming,
  applyLipsyncSegment,
  buildProjectAudioMix,
  checkLipsyncCompatibility,
  clusterVisualCharacters,
  confirmVisualCharacter,
  convertVoiceAudio,
  detectProjectScenes,
  exportProjectAudio,
  generateVideoProxy,
  getAudioMixState,
  getProjectSummary,
  getSegmentAudioUrls,
  getTranscript,
  isTauriRuntime,
  listAudioTracks,
  listCharacters,
  listProjects,
  listProjectScenes,
  listSubtitles,
  listSubtitleStyles,
  listVisualCharacters,
  separateProjectAudio,
  subscribeSchedulerEvents,
  syncSegmentPreview,
  synthesizeSegmentTts,
  updateSegmentSync,
  updateSegmentTranslation,
  upsertAudioTrack,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";
import { useHistoryStore } from "@/stores/historyStore";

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
  const waveformCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const previewWrapRef = useRef<HTMLDivElement | null>(null);

  const pushHistory = useHistoryStore((s) => s.push);
  const undoHistory = useHistoryStore((s) => s.undo);
  const redoHistory = useHistoryStore((s) => s.redo);
  const canUndo = useHistoryStore((s) => s.past.length > 0);
  const canRedo = useHistoryStore((s) => s.future.length > 0);
  const jumpTarget = useAppStore((s) => s.jumpTarget);
  const clearJumpTarget = useAppStore((s) => s.clearJumpTarget);

  const [monitorBus, setMonitorBus] = useState<MonitorBus>("dubbed");
  const [playheadMs, setPlayheadMs] = useState(0);
  const [isPlaying, setIsPlaying] = useState(false);
  const [playbackRate, setPlaybackRate] = useState(1.0);
  const [timelineZoom, setTimelineZoom] = useState(1);
  const [selectedSegId, setSelectedSegId] = useState<string | null>(null);
  const [multiSegIds, setMultiSegIds] = useState<string[]>([]);
  const [useProxyVideo, setUseProxyVideo] = useState(false);
  const [proxyUrl, setProxyUrl] = useState<string | null>(null);
  const [fourStemsMode, setFourStemsMode] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const [audioExportSource, setAudioExportSource] = useState("dubbed_mix");
  const [audioExportFormat, setAudioExportFormat] = useState<"wav" | "mp3" | "aac" | "flac">("wav");
  const [dspConfig, setDspConfig] = useState<AudioDspConfig>({
    noise_reduction: false,
    eq_low_db: 0,
    eq_mid_db: 0,
    eq_high_db: 0,
    compressor: false,
    loudnorm: true,
    limiter: true,
    gain_db: 0,
    pan: 0,
  });
  const [vcTargetRef, setVcTargetRef] = useState("");
  const [vcPitchSemitones, setVcPitchSemitones] = useState(0);
  const [vcFormantRatio, setVcFormantRatio] = useState(1.0);
  const [vcPreviewUrl, setVcPreviewUrl] = useState<string | null>(null);
  const [lipsyncCharConfirmed, setLipsyncCharConfirmed] = useState(false);
  const [lipsyncInfo, setLipsyncInfo] = useState<Record<string, unknown> | null>(null);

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

  const tracksQuery = useQuery({
    queryKey: ["studio", "tracks", activeProjectId],
    queryFn: () => listAudioTracks(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const timingQuery = useQuery({
    queryKey: ["studio", "timing", activeProjectId],
    queryFn: () => analyzeDialogueTiming(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const scenesQuery = useQuery({
    queryKey: ["vision", "scenes", activeProjectId],
    queryFn: () => listProjectScenes(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const visualCharsQuery = useQuery({
    queryKey: ["vision", "characters", activeProjectId],
    queryFn: () => listVisualCharacters(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const globalCharsQuery = useQuery({
    queryKey: ["characters", "list"],
    queryFn: listCharacters,
    enabled: inTauri,
  });

  useEffect(() => {
    if (jumpTarget?.segmentId) {
      setSelectedSegId(jumpTarget.segmentId);
      clearJumpTarget();
    }
  }, [jumpTarget, clearJumpTarget]);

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
      const prevStart = selectedSegment.start_ms;
      const prevEnd = selectedSegment.end_ms;
      const prevMode = (selectedSegment.sync_mode === "natural" || selectedSegment.sync_mode === "manual" ? selectedSegment.sync_mode : "fit_tempo") as "fit_tempo" | "natural" | "manual";
      const prevSpeed = selectedSegment.speed_ratio || 1.0;
      const prevGain = selectedSegment.gain_db || 0.0;
      const nextStart = Math.round(startMsDraft);
      const nextEnd = Math.round(endMsDraft);

      await updateSegmentSync({
        segmentId: selectedSegment.id,
        startMs: nextStart,
        endMs: nextEnd,
        syncMode: syncModeDraft,
        speedRatio: speedDraft,
        gainDb: gainDraft,
      });
      if (textDraft !== selectedSegment.translated_text) {
        await updateSegmentTranslation(selectedSegment.id, textDraft);
      }

      pushHistory({
        label: `Timing #${selectedSegment.segment_index + 1}`,
        undo: async () => {
          await updateSegmentSync({
            segmentId: selectedSegment.id,
            startMs: prevStart,
            endMs: prevEnd,
            syncMode: prevMode,
            speedRatio: prevSpeed,
            gainDb: prevGain,
          });
          await queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] });
        },
        redo: async () => {
          await updateSegmentSync({
            segmentId: selectedSegment.id,
            startMs: nextStart,
            endMs: nextEnd,
            syncMode: syncModeDraft,
            speedRatio: speedDraft,
            gainDb: gainDraft,
          });
          await queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] });
        },
      });
    },
    onSuccess: () => {
      setFeedback("Saved line timing, sync settings, and text.");
      if (activeProjectId) {
        queryClient.invalidateQueries({
          queryKey: ["transcript", activeProjectId],
        });
        queryClient.invalidateQueries({
          queryKey: ["studio", "timing", activeProjectId],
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
    mutationFn: () => separateProjectAudio(activeProjectId!, undefined, fourStemsMode),
    onSuccess: () => {
      setFeedback(
        fourStemsMode
          ? "Queued 4-stem HDemucs separation (vocals, drums, bass, other/SFX)."
          : "Queued HDemucs background audio separation (BGM + SFX vs. original vocals)."
      );
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const proxyMutation = useMutation({
    mutationFn: () => generateVideoProxy(activeProjectId!),
    onSuccess: (res) => {
      setProxyUrl(res.preview_url);
      setUseProxyVideo(true);
      setFeedback("Generated lightweight 720p editing proxy.");
    },
    onError: (e: unknown) => setFeedback(e instanceof Error ? e.message : String(e)),
  });

  const exportAudioMutation = useMutation({
    mutationFn: () =>
      exportProjectAudio({
        projectId: activeProjectId!,
        sourceKind: audioExportSource,
        format: audioExportFormat,
        dsp: dspConfig,
      }),
    onSuccess: (res) => {
      setFeedback(`Exported ${res.format.toUpperCase()} audio: ${res.file_path}`);
    },
    onError: (e: unknown) => setFeedback(e instanceof Error ? e.message : String(e)),
  });

  const detectScenesMutation = useMutation({
    mutationFn: () => detectProjectScenes(activeProjectId!),
    onSuccess: (res) => {
      setFeedback(`Detected ${res.length} scene boundaries.`);
      queryClient.invalidateQueries({ queryKey: ["vision", "scenes", activeProjectId] });
    },
    onError: (e: unknown) => setFeedback(e instanceof Error ? e.message : String(e)),
  });

  const clusterVisualMutation = useMutation({
    mutationFn: () => clusterVisualCharacters(activeProjectId!),
    onSuccess: (res) => {
      setFeedback(`Grouped ${res.length} recurring visual character appearance clusters.`);
      queryClient.invalidateQueries({ queryKey: ["vision", "characters", activeProjectId] });
    },
    onError: (e: unknown) => setFeedback(e instanceof Error ? e.message : String(e)),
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

  useEffect(() => {
    const canvas = waveformCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = "rgba(15, 23, 42, 0.55)";
    ctx.fillRect(0, 0, w, h);
    const drawWave = (peaks: number[], color: string, yCenter: number, ampScale: number) => {
      if (peaks.length === 0) return;
      ctx.fillStyle = color;
      const barW = Math.max(1.5, w / peaks.length);
      peaks.forEach((p, idx) => {
        const bh = Math.max(2, Math.min(ampScale, p * ampScale));
        ctx.fillRect(idx * barW, yCenter - bh / 2, Math.max(1, barW - 0.5), bh);
      });
    };
    drawWave(origBars, "rgba(148, 163, 184, 0.55)", h * 0.3, h * 0.42);
    drawWave(dubbedBars, "rgba(59, 130, 246, 0.85)", h * 0.72, h * 0.42);
    const px = Math.min(w - 1, Math.max(0, (playheadMs / totalDurationMs) * w));
    ctx.fillStyle = "#3b82f6";
    ctx.fillRect(px, 0, 2, h);
  }, [origBars, dubbedBars, playheadMs, totalDurationMs, timelineZoom]);

  useEffect(() => {
    if (videoRef.current) videoRef.current.playbackRate = playbackRate;
    if (busAudioRef.current) busAudioRef.current.playbackRate = playbackRate;
  }, [playbackRate]);

  useEffect(() => {
    if (!isPlaying) return;
    let raf = 0;
    const tick = () => {
      if (videoRef.current) {
        setPlayheadMs(Math.round(videoRef.current.currentTime * 1000));
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [isPlaying]);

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

            <label className="flex items-center gap-1.5 text-xs text-muted-foreground cursor-pointer">
              <input
                type="checkbox"
                checked={fourStemsMode}
                onChange={(e) => setFourStemsMode(e.target.checked)}
                className="accent-primary"
              />
              4-Stem
            </label>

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
              variant="secondary"
              disabled={!inTauri || !activeProjectId || proxyMutation.isPending}
              onClick={() => proxyMutation.mutate()}
            >
              <Film className="h-3.5 w-3.5" />
              {proxyMutation.isPending ? "Proxy…" : "720p Proxy"}
            </Button>

            <Button
              size="sm"
              variant="ghost"
              disabled={!canUndo}
              title="Undo timing edit"
              onClick={() => void undoHistory()}
            >
              <Undo2 className="h-3.5 w-3.5" />
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={!canRedo}
              title="Redo timing edit"
              onClick={() => void redoHistory()}
            >
              <Redo2 className="h-3.5 w-3.5" />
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
            <div ref={previewWrapRef} className="relative overflow-hidden rounded-lg border border-border bg-black">
              {summaryQuery.data?.source_preview_url ? (
                <video
                  ref={videoRef}
                  src={useProxyVideo && proxyUrl ? proxyUrl : summaryQuery.data.source_preview_url}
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
                <select
                  aria-label="Playback speed"
                  value={playbackRate}
                  onChange={(e) => setPlaybackRate(Number(e.target.value))}
                  className="rounded border border-border bg-surface px-1.5 py-0.5 text-xs"
                >
                  <option value={0.5}>0.5x</option>
                  <option value={0.75}>0.75x</option>
                  <option value={1.0}>1.0x</option>
                  <option value={1.25}>1.25x</option>
                  <option value={1.5}>1.5x</option>
                </select>
                {proxyUrl && (
                  <label className="flex items-center gap-1 text-xs cursor-pointer">
                    <input
                      type="checkbox"
                      checked={useProxyVideo}
                      onChange={(e) => setUseProxyVideo(e.target.checked)}
                      className="accent-primary"
                    />
                    Proxy
                  </label>
                )}
                <Button
                  size="icon"
                  variant="ghost"
                  title="Fullscreen video preview"
                  onClick={() => void previewWrapRef.current?.requestFullscreen?.()}
                >
                  <Maximize2 className="h-3.5 w-3.5" />
                </Button>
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
            <span className="flex items-center gap-2 font-mono text-xs font-normal text-muted-foreground">
              {timingQuery.data && (
                <Badge tone={timingQuery.data.excessive_stretch_count > 0 || timingQuery.data.overlap_count > 0 ? "warning" : "success"}>
                  {timingQuery.data.excessive_stretch_count} stretch warnings · {timingQuery.data.overlap_count} overlaps
                </Badge>
              )}
              <Button size="icon" variant="ghost" onClick={() => setTimelineZoom((z) => Math.max(1, z - 0.5))}>
                <ZoomOut className="h-3.5 w-3.5" />
              </Button>
              <span>{timelineZoom.toFixed(1)}x</span>
              <Button size="icon" variant="ghost" onClick={() => setTimelineZoom((z) => Math.min(6, z + 0.5))}>
                <ZoomIn className="h-3.5 w-3.5" />
              </Button>
              <span>{segments.length} dialogue segments</span>
            </span>
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="overflow-x-auto">
            <canvas
              ref={waveformCanvasRef}
              width={Math.round(920 * timelineZoom)}
              height={84}
              onClick={(e) => {
                const rect = e.currentTarget.getBoundingClientRect();
                const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / Math.max(1, rect.width)));
                seekToMs(ratio * totalDurationMs);
              }}
              className="h-20 w-full min-w-full cursor-pointer rounded border border-border"
            />
          </div>
          {(scenesQuery.data ?? []).length > 0 && (
            <div className="flex flex-wrap gap-1.5 text-[11px]">
              {(scenesQuery.data ?? []).map((sc) => (
                <button
                  key={sc.record.id}
                  type="button"
                  onClick={() => seekToMs(sc.record.start_ms)}
                  className="rounded border border-border bg-surface-elevated px-2 py-0.5 hover:border-primary cursor-pointer"
                >
                  Scene {sc.record.scene_index + 1} ({formatTimeMs(sc.record.start_ms)})
                </button>
              ))}
            </div>
          )}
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
                        if (e.shiftKey || e.ctrlKey || e.metaKey) {
                          setMultiSegIds((prev) =>
                            prev.includes(seg.id)
                              ? prev.filter((id) => id !== seg.id)
                              : [...prev, seg.id]
                          );
                        } else {
                          setMultiSegIds([seg.id]);
                        }
                        seekToMs(seg.start_ms);
                      }}
                      title={`${speakerNameMap.get(seg.speaker_id ?? "") ?? "Speaker"}: ${
                        seg.translated_text || seg.source_text
                      }`}
                      style={{ left: `${leftPct}%`, width: `${widthPct}%` }}
                      className={`absolute top-1.5 bottom-1.5 overflow-hidden rounded border px-1.5 text-left text-[10px] font-medium transition-all cursor-pointer ${colorCls} ${
                        active || multiSegIds.includes(seg.id) ? "ring-2 ring-primary" : ""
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

      {/* Multitrack Audio DSP, Stems & Export + Scene/Vision/Lip-Sync/VC */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Activity className="h-4 w-4 text-primary" />
              Audio Studio: Multitrack DSP &amp; Stem Export ({tracksQuery.data?.length ?? 0})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            {(tracksQuery.data ?? []).map((tr) => (
              <div key={tr.id} className="flex items-center justify-between gap-2 rounded border border-border bg-surface p-2">
                <span className="font-medium">{tr.name} ({tr.track_type})</span>
                <div className="flex items-center gap-1.5">
                  <Button
                    size="sm"
                    variant={tr.muted ? "danger" : "secondary"}
                    onClick={() =>
                      upsertAudioTrack({ ...tr, muted: tr.muted ? 0 : 1 }).then(() =>
                        queryClient.invalidateQueries({ queryKey: ["studio", "tracks", activeProjectId] })
                      )
                    }
                  >
                    M
                  </Button>
                  <Button
                    size="sm"
                    variant={tr.solo ? "default" : "secondary"}
                    onClick={() =>
                      upsertAudioTrack({ ...tr, solo: tr.solo ? 0 : 1 }).then(() =>
                        queryClient.invalidateQueries({ queryKey: ["studio", "tracks", activeProjectId] })
                      )
                    }
                  >
                    S
                  </Button>
                </div>
              </div>
            ))}

            <div className="grid grid-cols-2 gap-2 pt-1">
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={dspConfig.noise_reduction}
                  onChange={(e) => setDspConfig((d) => ({ ...d, noise_reduction: e.target.checked }))}
                  className="accent-primary"
                />
                Noise Reduction (afftdn)
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={dspConfig.compressor}
                  onChange={(e) => setDspConfig((d) => ({ ...d, compressor: e.target.checked }))}
                  className="accent-primary"
                />
                Compressor
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={dspConfig.loudnorm}
                  onChange={(e) => setDspConfig((d) => ({ ...d, loudnorm: e.target.checked }))}
                  className="accent-primary"
                />
                Loudnorm (-16 LUFS)
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={dspConfig.limiter}
                  onChange={(e) => setDspConfig((d) => ({ ...d, limiter: e.target.checked }))}
                  className="accent-primary"
                />
                Peak Limiter
              </label>
            </div>

            <div className="grid grid-cols-3 gap-2">
              <label className="space-y-1">
                <span>Low EQ ({dspConfig.eq_low_db}dB)</span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  value={dspConfig.eq_low_db}
                  onChange={(e) => setDspConfig((d) => ({ ...d, eq_low_db: Number(e.target.value) }))}
                  className="w-full accent-primary"
                />
              </label>
              <label className="space-y-1">
                <span>Mid EQ ({dspConfig.eq_mid_db}dB)</span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  value={dspConfig.eq_mid_db}
                  onChange={(e) => setDspConfig((d) => ({ ...d, eq_mid_db: Number(e.target.value) }))}
                  className="w-full accent-primary"
                />
              </label>
              <label className="space-y-1">
                <span>High EQ ({dspConfig.eq_high_db}dB)</span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  value={dspConfig.eq_high_db}
                  onChange={(e) => setDspConfig((d) => ({ ...d, eq_high_db: Number(e.target.value) }))}
                  className="w-full accent-primary"
                />
              </label>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-1">
              <select
                aria-label="Audio export source"
                value={audioExportSource}
                onChange={(e) => setAudioExportSource(e.target.value)}
                className="rounded border border-border bg-surface px-2 py-1"
              >
                <option value="dubbed_mix">Full Dubbed Mix</option>
                <option value="dialogue_bus">Dialogue Bus</option>
                <option value="bgm_stem">BGM Stem</option>
                <option value="vocals_stem">Vocals Stem</option>
                <option value="drums_stem">Drums Stem</option>
                <option value="other_stem">Other/SFX Stem</option>
              </select>
              <select
                aria-label="Audio export format"
                value={audioExportFormat}
                onChange={(e) => setAudioExportFormat(e.target.value as "wav" | "mp3" | "aac" | "flac")}
                className="rounded border border-border bg-surface px-2 py-1"
              >
                <option value="wav">WAV</option>
                <option value="mp3">MP3</option>
                <option value="aac">AAC</option>
                <option value="flac">FLAC</option>
              </select>
              <Button
                size="sm"
                disabled={!inTauri || !activeProjectId || exportAudioMutation.isPending}
                onClick={() => exportAudioMutation.mutate()}
              >
                <Download className="h-3.5 w-3.5" />
                Export Audio
              </Button>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Clapperboard className="h-4 w-4 text-primary" />
              Scene Detection, Visual Characters, Lip-Sync &amp; Voice Conversion
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex flex-wrap gap-2">
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || !activeProjectId || detectScenesMutation.isPending}
                onClick={() => detectScenesMutation.mutate()}
              >
                <Eye className="h-3.5 w-3.5" />
                Detect Scenes ({scenesQuery.data?.length ?? 0})
              </Button>
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || !activeProjectId || clusterVisualMutation.isPending}
                onClick={() => clusterVisualMutation.mutate()}
              >
                Cluster Visual Characters ({visualCharsQuery.data?.length ?? 0})
              </Button>
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri}
                onClick={() =>
                  checkLipsyncCompatibility()
                    .then((info) => setLipsyncInfo(info))
                    .catch((e) => setFeedback(String(e)))
                }
              >
                Check Lip-Sync HW
              </Button>
            </div>

            {(visualCharsQuery.data ?? []).length > 0 && (
              <div className="max-h-28 space-y-1 overflow-y-auto">
                {(visualCharsQuery.data ?? []).map((vc) => (
                  <div key={vc.record.id} className="flex items-center justify-between gap-2 rounded border border-border bg-surface px-2 py-1">
                    <span>{vc.record.label} ({Math.round(vc.record.confidence * 100)}%)</span>
                    <select
                      value={vc.record.character_id ?? ""}
                      onChange={(e) =>
                        confirmVisualCharacter(vc.record.id, e.target.value || null, true).then(() =>
                          queryClient.invalidateQueries({ queryKey: ["vision", "characters", activeProjectId] })
                        )
                      }
                      className="rounded border border-border bg-surface-elevated px-1.5 py-0.5 text-[11px]"
                    >
                      <option value="">Assign character...</option>
                      {(globalCharsQuery.data ?? []).map((c) => (
                        <option key={c.character.id} value={c.character.id}>
                          {c.character.name}
                        </option>
                      ))}
                    </select>
                  </div>
                ))}
              </div>
            )}

            <div className="space-y-2 rounded border border-border bg-surface p-2.5">
              <div className="font-medium text-foreground">
                Optional Lip-Sync (Character-Confirmed Only)
              </div>
              {lipsyncInfo && (
                <div className="font-mono text-[11px] text-muted-foreground">
                  {JSON.stringify(lipsyncInfo)}
                </div>
              )}
              <div className="flex flex-wrap items-center gap-2">
                <label className="flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={lipsyncCharConfirmed}
                    onChange={(e) => setLipsyncCharConfirmed(e.target.checked)}
                    className="accent-primary"
                  />
                  Confirm active speaker owns face region
                </label>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri || !activeProjectId || !lipsyncCharConfirmed}
                  onClick={() =>
                    applyLipsyncSegment({
                      projectId: activeProjectId!,
                      characterConfirmed: lipsyncCharConfirmed,
                      faceBbox: { x: 0.25, y: 0.15, width: 0.5, height: 0.6 },
                    })
                      .then((r) => setFeedback(`Lip-sync result: ${JSON.stringify(r)}`))
                      .catch((e) => setFeedback(String(e)))
                  }
                >
                  Apply Lip-Sync
                </Button>
              </div>
            </div>

            <div className="space-y-2 rounded border border-border bg-surface p-2.5">
              <div className="flex items-center gap-1.5 font-medium text-foreground">
                <Sparkles className="h-3.5 w-3.5 text-primary" />
                Voice Conversion (Separate from TTS Cloning)
              </div>
              <div className="grid grid-cols-3 gap-2">
                <input
                  type="text"
                  value={vcTargetRef}
                  onChange={(e) => setVcTargetRef(e.target.value)}
                  placeholder="Optional target WAV"
                  className="rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <input
                  type="number"
                  step={1}
                  min={-12}
                  max={12}
                  value={vcPitchSemitones}
                  onChange={(e) => setVcPitchSemitones(Number(e.target.value))}
                  title="Pitch shift (semitones)"
                  className="rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <input
                  type="number"
                  step={0.05}
                  min={0.7}
                  max={1.4}
                  value={vcFormantRatio}
                  onChange={(e) => setVcFormantRatio(Number(e.target.value))}
                  title="Formant ratio"
                  className="rounded border border-border bg-surface-elevated px-2 py-1"
                />
              </div>
              <div className="flex items-center gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri || !activeProjectId || !selectedSegment?.tts_audio_path}
                  onClick={() =>
                    convertVoiceAudio({
                      projectId: activeProjectId!,
                      sourceAudioPath: selectedSegment!.tts_audio_path!,
                      targetReferencePath: vcTargetRef || undefined,
                      pitchShiftSemitones: vcPitchSemitones,
                      formantShiftRatio: vcFormantRatio,
                    })
                      .then((res) => {
                        setVcPreviewUrl(res.preview_url);
                        setFeedback(res.note);
                      })
                      .catch((e) => setFeedback(String(e)))
                  }
                >
                  Convert Selected Line Audio
                </Button>
                {vcPreviewUrl && <audio controls src={vcPreviewUrl} className="h-7" />}
              </div>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
