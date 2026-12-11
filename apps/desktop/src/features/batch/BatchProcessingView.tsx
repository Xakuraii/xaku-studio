import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  FolderSearch,
  Layers,
  Pause,
  Play,
  Plus,
  RotateCcw,
  XCircle,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { PageHeader } from "@/components/ui/page-header";
import {
  cancelBatchJob,
  createBatchFromFiles,
  createBatchFromProjects,
  isTauriRuntime,
  listBatchJobs,
  listProjects,
  pauseBatchJob,
  retryBatchItem,
  scanEpisodeFolder,
  startBatchJob,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

function formatEta(secs: number | null | undefined) {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return null;
  if (secs < 60) return `${Math.round(secs)}s`;
  const m = Math.floor(secs / 60);
  const s = Math.round(secs % 60);
  return `${m}m ${s}s`;
}

export function BatchProcessingView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const pushToast = useAppStore((s) => s.pushToast);

  const [batchName, setBatchName] = useState("Short Drama Season Batch");
  const [sourceLang, setSourceLang] = useState("zh");
  const [targetLang, setTargetLang] = useState("km");
  const [preset, setPreset] = useState("balanced");
  const [priority, setPriority] = useState(1);
  const [translationProvider, setTranslationProvider] = useState("gemini-translation");
  const [separateAudio, setSeparateAudio] = useState(false);
  const [autoExport, setAutoExport] = useState(true);
  const [cloudConsent, setCloudConsent] = useState(false);

  const [folderInput, setFolderInput] = useState("");
  const [queuedFiles, setQueuedFiles] = useState<string[]>([]);
  const [selectedProjectIds, setSelectedProjectIds] = useState<string[]>([]);
  const [cancelTargetId, setCancelTargetId] = useState<string | null>(null);

  const projectsQuery = useQuery({
    queryKey: ["projects", "list"],
    queryFn: listProjects,
    enabled: inTauri,
  });

  const jobsQuery = useQuery({
    queryKey: ["batch", "jobs"],
    queryFn: listBatchJobs,
    enabled: inTauri,
    refetchInterval: 2500,
  });

  const baseConfig = () => ({
    use_saved_translations: false,
    model_size: "auto",
    include_diarization: true,
    scene_context: "",
    translation_model: "gemini-4-hydrogen",
    translation_provider_id: translationProvider,
    cloud_consent: translationProvider === "local-nmt-nllb200" ? true : cloudConsent,
    analyze_emotions: true,
    separate_audio: separateAudio,
    auto_export: autoExport,
    audio_mix: {
      original_mode: "duck" as const,
      original_gain_db: -2,
      duck_level_db: -14,
      dialogue_gain_db: 1,
      normalize_loudness: true,
      use_separated_bgm: separateAudio,
    },
    export_config: {
      encoder: "auto" as const,
      quality_preset: "balanced" as const,
      subtitle_mode: "burn_in" as const,
      audio_source: "dubbed_mix" as const,
      audio_bitrate_kbps: 192,
      style_id: null,
      mask_bottom_subtitle_bar: false,
      mask_height_pct: 0.14,
      output_filename: null,
      container: "mp4" as const,
      video_codec: "h264" as const,
      resolution: "original" as const,
      exclude_embedded_subtitles: true,
      target_lang_code: targetLang === "km" ? "khm" : targetLang,
    },
  });

  const scanMutation = useMutation({
    mutationFn: (folder: string) => scanEpisodeFolder(folder),
    onSuccess: (files) => {
      setQueuedFiles(files);
      pushToast({ tone: "success", title: `Found ${files.length} episode video(s)` });
    },
    onError: (err) => {
      pushToast({ tone: "error", title: "Folder scan failed", message: String(err) });
    },
  });

  const createFilesMutation = useMutation({
    mutationFn: () =>
      createBatchFromFiles({
        name: batchName,
        videoPaths: queuedFiles,
        sourceLang,
        targetLang,
        preset,
        priority,
        config: baseConfig(),
        autoStart: true,
      }),
    onSuccess: (ov) => {
      setQueuedFiles([]);
      queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
      queryClient.invalidateQueries({ queryKey: ["projects", "list"] });
      pushToast({ tone: "success", title: `Started batch "${ov.job.name}" (${ov.total_count} episodes)` });
    },
    onError: (err) => {
      pushToast({ tone: "error", title: "Failed to create batch", message: String(err) });
    },
  });

  const createProjectsMutation = useMutation({
    mutationFn: () =>
      createBatchFromProjects({
        name: batchName,
        projectIds: selectedProjectIds,
        priority,
        config: baseConfig(),
        autoStart: true,
      }),
    onSuccess: (ov) => {
      setSelectedProjectIds([]);
      queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
      pushToast({ tone: "success", title: `Started project batch "${ov.job.name}"` });
    },
    onError: (err) => {
      pushToast({ tone: "error", title: "Failed to start project batch", message: String(err) });
    },
  });

  const pickFiles = async () => {
    const picked = await openDialog({
      multiple: true,
      filters: [{ name: "Video", extensions: ["mp4", "mkv", "mov", "webm", "avi"] }],
    });
    if (Array.isArray(picked)) {
      setQueuedFiles(picked);
    } else if (typeof picked === "string") {
      setQueuedFiles([picked]);
    }
  };

  const pickFolder = async () => {
    const picked = await openDialog({ directory: true });
    if (typeof picked === "string") {
      setFolderInput(picked);
      scanMutation.mutate(picked);
    }
  };

  const jobs = jobsQuery.data ?? [];
  const projects = projectsQuery.data ?? [];

  return (
    <div className="space-y-6">
      <PageHeader
        title="Batch Episode Localization"
        description="Process multiple drama episodes sequentially with 4 GB VRAM-safe scheduling, shared presets, and measured ETAs."
      />

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Layers className="h-4 w-4 text-primary" />
              New Episode Batch Queue
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="grid gap-3 sm:grid-cols-2">
              <label className="space-y-1">
                <span className="text-muted-foreground">Batch Name</span>
                <input
                  value={batchName}
                  onChange={(e) => setBatchName(e.target.value)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                />
              </label>
              <label className="space-y-1">
                <span className="text-muted-foreground">Priority (higher runs first)</span>
                <input
                  type="number"
                  value={priority}
                  onChange={(e) => setPriority(Number(e.target.value) || 0)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                />
              </label>
              <label className="space-y-1">
                <span className="text-muted-foreground">Source Language</span>
                <select
                  value={sourceLang}
                  onChange={(e) => setSourceLang(e.target.value)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                >
                  <option value="zh">Chinese (zh)</option>
                  <option value="en">English (en)</option>
                  <option value="auto">Auto-detect</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="text-muted-foreground">Target Language</span>
                <select
                  value={targetLang}
                  onChange={(e) => setTargetLang(e.target.value)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                >
                  <option value="km">Khmer (km)</option>
                  <option value="en">English (en)</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="text-muted-foreground">Performance Preset</span>
                <select
                  value={preset}
                  onChange={(e) => setPreset(e.target.value)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                >
                  <option value="performance">Performance (lightweight)</option>
                  <option value="balanced">Balanced (recommended)</option>
                  <option value="quality">Quality</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="text-muted-foreground">Translation Engine</span>
                <select
                  value={translationProvider}
                  onChange={(e) => setTranslationProvider(e.target.value)}
                  className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 text-foreground"
                >
                  <option value="gemini-translation">Gemini Cloud (context-aware)</option>
                  <option value="local-nmt-nllb200">Local NLLB-200 (100% offline)</option>
                </select>
              </label>
            </div>

            <div className="flex flex-wrap gap-4 pt-1">
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={separateAudio}
                  onChange={(e) => setSeparateAudio(e.target.checked)}
                />
                <span>Separate vocals & BGM stems</span>
              </label>
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={autoExport}
                  onChange={(e) => setAutoExport(e.target.checked)}
                />
                <span>Auto-export final MP4 per episode</span>
              </label>
              {translationProvider === "gemini-translation" && (
                <label className="flex items-center gap-2 cursor-pointer text-amber-300">
                  <input
                    type="checkbox"
                    checked={cloudConsent}
                    onChange={(e) => setCloudConsent(e.target.checked)}
                  />
                  <span>Consent to send dialogue text to Gemini Cloud</span>
                </label>
              )}
            </div>

            <div className="space-y-2 border-t border-border pt-3">
              <div className="flex flex-wrap gap-2">
                <input
                  placeholder="Episode folder path (natural sorted)…"
                  value={folderInput}
                  onChange={(e) => setFolderInput(e.target.value)}
                  className="min-w-0 flex-1 rounded-md border border-border bg-surface-elevated px-2.5 py-1.5"
                />
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri || !folderInput.trim() || scanMutation.isPending}
                  onClick={() => scanMutation.mutate(folderInput)}
                >
                  <FolderSearch className="h-3.5 w-3.5" />
                  Scan
                </Button>
                <Button size="sm" variant="secondary" disabled={!inTauri} onClick={pickFolder}>
                  Browse Folder
                </Button>
                <Button size="sm" variant="secondary" disabled={!inTauri} onClick={pickFiles}>
                  <Plus className="h-3.5 w-3.5" />
                  Pick Files
                </Button>
              </div>
              {queuedFiles.length > 0 && (
                <div className="max-h-32 overflow-y-auto rounded-md border border-border bg-background/60 p-2 font-mono text-[11px]">
                  {queuedFiles.map((f, i) => (
                    <div key={f} className="truncate">
                      {i + 1}. {f}
                    </div>
                  ))}
                </div>
              )}
              <Button
                size="sm"
                disabled={
                  !inTauri ||
                  queuedFiles.length === 0 ||
                  createFilesMutation.isPending ||
                  (translationProvider === "gemini-translation" && !cloudConsent)
                }
                onClick={() => createFilesMutation.mutate()}
              >
                <Play className="h-3.5 w-3.5" />
                Start Video Batch ({queuedFiles.length} file{queuedFiles.length === 1 ? "" : "s"})
              </Button>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Queue Existing Projects</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <p className="text-muted-foreground">
              Select already-imported episode projects to batch process using shared dubbing config.
            </p>
            <div className="max-h-56 space-y-1.5 overflow-y-auto rounded-md border border-border p-2">
              {projects.map((p) => {
                const checked = selectedProjectIds.includes(p.id);
                return (
                  <label
                    key={p.id}
                    className="flex cursor-pointer items-center justify-between rounded px-2 py-1 hover:bg-surface-elevated"
                  >
                    <span className="flex items-center gap-2 truncate">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() =>
                          setSelectedProjectIds((prev) =>
                            checked ? prev.filter((id) => id !== p.id) : [...prev, p.id]
                          )
                        }
                      />
                      <span className="truncate font-medium">{p.name}</span>
                    </span>
                    <Badge tone="neutral">
                      {p.source_lang}→{p.target_lang}
                    </Badge>
                  </label>
                );
              })}
              {projects.length === 0 && (
                <p className="py-4 text-center text-muted-foreground">No existing projects found.</p>
              )}
            </div>
            <Button
              size="sm"
              disabled={
                !inTauri ||
                selectedProjectIds.length === 0 ||
                createProjectsMutation.isPending ||
                (translationProvider === "gemini-translation" && !cloudConsent)
              }
              onClick={() => createProjectsMutation.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              Run Project Batch ({selectedProjectIds.length})
            </Button>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Active & Historical Batch Jobs</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          {jobs.length === 0 && (
            <p className="text-xs text-muted-foreground">No batch jobs queued yet.</p>
          )}
          {jobs.map((ov) => {
            const eta = formatEta(ov.estimated_remaining_seconds);
            return (
              <div
                key={ov.job.id}
                className="space-y-3 rounded-lg border border-border bg-surface-elevated/50 p-4 text-xs"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-semibold">{ov.job.name}</span>
                      <Badge
                        tone={
                          ov.job.status === "completed"
                            ? "success"
                            : ov.job.status === "running"
                              ? "primary"
                              : ov.job.status.includes("error") || ov.job.status === "cancelled"
                                ? "danger"
                                : "warning"
                        }
                      >
                        {ov.job.status}
                      </Badge>
                      <Badge tone="neutral">
                        {ov.completed_count}/{ov.total_count} done ({ov.overall_progress.toFixed(1)}%)
                      </Badge>
                      {eta && <Badge tone="primary">Measured ETA: ~{eta}</Badge>}
                    </div>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {ov.job.status === "paused" || ov.job.status === "queued" ? (
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={async () => {
                          await startBatchJob(ov.job.id);
                          queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
                        }}
                      >
                        <Play className="h-3.5 w-3.5" />
                        Resume
                      </Button>
                    ) : ov.job.status === "running" ? (
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={async () => {
                          await pauseBatchJob(ov.job.id);
                          queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
                        }}
                      >
                        <Pause className="h-3.5 w-3.5" />
                        Pause
                      </Button>
                    ) : null}
                    {ov.job.status !== "completed" && ov.job.status !== "cancelled" && (
                      <Button
                        size="sm"
                        variant="danger"
                        onClick={() => setCancelTargetId(ov.job.id)}
                      >
                        <XCircle className="h-3.5 w-3.5" />
                        Cancel
                      </Button>
                    )}
                  </div>
                </div>

                <div className="h-1.5 w-full overflow-hidden rounded-full bg-border">
                  <div
                    className="h-full bg-primary transition-all"
                    style={{ width: `${Math.min(100, ov.overall_progress)}%` }}
                  />
                </div>

                <div className="grid gap-1.5">
                  {ov.items.map((item) => (
                    <div
                      key={item.record.id}
                      className="flex flex-wrap items-center justify-between gap-2 rounded border border-border/70 bg-background/60 px-2.5 py-1.5"
                    >
                      <span className="min-w-0 flex-1 truncate font-medium">
                        #{item.record.item_order + 1} · {item.project_name}
                      </span>
                      <div className="flex items-center gap-2">
                        <span className="text-muted-foreground">
                          {item.task_progress.toFixed(0)}%
                        </span>
                        <Badge
                          tone={
                            item.overall_status === "completed"
                              ? "success"
                              : item.overall_status === "running"
                                ? "primary"
                                : item.overall_status === "failed"
                                  ? "danger"
                                  : "neutral"
                          }
                        >
                          {item.overall_status}
                        </Badge>
                        {item.overall_status === "failed" && (
                          <Button
                            size="sm"
                            variant="secondary"
                            onClick={async () => {
                              await retryBatchItem(ov.job.id, item.record.id);
                              queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
                            }}
                          >
                            <RotateCcw className="h-3 w-3" />
                            Retry
                          </Button>
                        )}
                      </div>
                      {item.record.error_message && (
                        <p className="w-full text-[11px] text-red-400">
                          {item.record.error_message}
                        </p>
                      )}
                    </div>
                  ))}
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>

      <ConfirmDialog
        open={Boolean(cancelTargetId)}
        title="Cancel Batch Job?"
        description="Running episode tasks for this batch will be stopped cleanly. Completed episodes stay intact."
        confirmLabel="Cancel Batch"
        onCancel={() => setCancelTargetId(null)}
        onConfirm={async () => {
          if (cancelTargetId) {
            await cancelBatchJob(cancelTargetId);
            queryClient.invalidateQueries({ queryKey: ["batch", "jobs"] });
          }
          setCancelTargetId(null);
        }}
      />
    </div>
  );
}
