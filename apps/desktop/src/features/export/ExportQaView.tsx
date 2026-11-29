import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type {
  ExportHistoryItem,
  VideoExportConfig,
} from "@xakustudio/shared";
import {
  CheckCircle2,
  Film,
  RefreshCw,
  ShieldCheck,
  Trash2,
  XCircle,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import {
  deleteExportRecord,
  getMediaEngineStatus,
  isTauriRuntime,
  listProjectExports,
  listProjects,
  listScheduledTasks,
  listSubtitleStyles,
  revalidateExport,
  startVideoExport,
  subscribeSchedulerEvents,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(2)} MB`;
}

function statusTone(
  status: string
): "success" | "danger" | "warning" | "primary" | "neutral" {
  switch (status) {
    case "completed":
      return "success";
    case "failed":
    case "qa_failed":
      return "danger";
    case "rendering":
      return "primary";
    case "queued":
      return "warning";
    default:
      return "neutral";
  }
}

export function ExportQaView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveProjectId = useAppStore((s) => s.setActiveProjectId);

  const [selectedExportId, setSelectedExportId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);

  const [config, setConfig] = useState<VideoExportConfig>({
    encoder: "auto",
    quality_preset: "balanced",
    subtitle_mode: "burn_in",
    audio_source: "dubbed_mix",
    audio_bitrate_kbps: 192,
    style_id: "default-khmer",
    mask_bottom_subtitle_bar: false,
    mask_height_pct: 0.14,
    output_filename: null,
  });

  useEffect(() => {
    let unsub: (() => void) | undefined;
    subscribeSchedulerEvents(
      () => {
        if (activeProjectId) {
          queryClient.invalidateQueries({
            queryKey: ["exports", activeProjectId],
          });
          queryClient.invalidateQueries({
            queryKey: ["tasks", activeProjectId],
          });
        }
      },
      () => {}
    ).then((fn) => {
      unsub = fn;
    });
    return () => {
      unsub?.();
    };
  }, [activeProjectId, queryClient]);

  const projectsQuery = useQuery({
    queryKey: ["projects", "list"],
    queryFn: listProjects,
    enabled: inTauri,
  });

  const projects = useMemo(
    () => projectsQuery.data ?? [],
    [projectsQuery.data]
  );

  useEffect(() => {
    if (!activeProjectId && projects.length > 0) {
      setActiveProjectId(projects[0].id);
    }
  }, [activeProjectId, projects, setActiveProjectId]);

  const mediaEngineQuery = useQuery({
    queryKey: ["media", "engine"],
    queryFn: getMediaEngineStatus,
    enabled: inTauri,
  });

  const stylesQuery = useQuery({
    queryKey: ["subtitles", "styles", activeProjectId],
    queryFn: () => listSubtitleStyles(activeProjectId ?? undefined),
    enabled: inTauri,
  });

  const styles = useMemo(() => stylesQuery.data ?? [], [stylesQuery.data]);

  const exportsQuery = useQuery({
    queryKey: ["exports", activeProjectId],
    queryFn: () => listProjectExports(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const exportsList: ExportHistoryItem[] = useMemo(
    () => exportsQuery.data ?? [],
    [exportsQuery.data]
  );

  const tasksQuery = useQuery({
    queryKey: ["tasks", activeProjectId],
    queryFn: () => listScheduledTasks(activeProjectId ?? undefined),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const activeRenderTask = useMemo(() => {
    const tasks = tasksQuery.data ?? [];
    return (
      tasks.find(
        (t) =>
          t.task_type === "export.render" &&
          (t.status === "queued" || t.status === "running")
      ) ?? null
    );
  }, [tasksQuery.data]);

  useEffect(() => {
    if (!selectedExportId && exportsList.length > 0) {
      setSelectedExportId(exportsList[0].record.id);
    } else if (
      selectedExportId &&
      exportsList.length > 0 &&
      !exportsList.some((e) => e.record.id === selectedExportId)
    ) {
      setSelectedExportId(exportsList[0].record.id);
    }
  }, [exportsList, selectedExportId]);

  const selectedExport = useMemo(
    () =>
      exportsList.find((item) => item.record.id === selectedExportId) ?? null,
    [exportsList, selectedExportId]
  );

  const startExportMutation = useMutation({
    mutationFn: () => startVideoExport(activeProjectId!, config),
    onSuccess: (res) => {
      setSelectedExportId(res.export.id);
      setFeedback(`Queued MP4 export job: ${res.export.output_path}`);
      queryClient.invalidateQueries({
        queryKey: ["exports", activeProjectId],
      });
      queryClient.invalidateQueries({
        queryKey: ["tasks", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const revalidateMutation = useMutation({
    mutationFn: (exportId: string) => revalidateExport(exportId),
    onSuccess: (updated) => {
      setFeedback(
        updated.qa_report?.passed
          ? "Post-export QA passed all required checks."
          : "Post-export QA found failing checks."
      );
      queryClient.invalidateQueries({
        queryKey: ["exports", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const deleteMutation = useMutation({
    mutationFn: ({ id, deleteFile }: { id: string; deleteFile: boolean }) =>
      deleteExportRecord(id, deleteFile),
    onSuccess: () => {
      setFeedback("Removed export record.");
      queryClient.invalidateQueries({
        queryKey: ["exports", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Video Export & QA"
        description={
          <>
            Render final localized MP4 videos (
            <code className="font-mono text-xs text-foreground">libx264</code> /{" "}
            <code className="font-mono text-xs text-foreground">h264_nvenc</code>
            ) with Khmer subtitles and mandatory post-export QA checks.
          </>
        }
        actions={
          <>
            <select
              aria-label="Export Project"
              className="rounded-lg border border-border bg-surface-elevated px-2.5 py-1.5 text-xs text-foreground"
              value={activeProjectId ?? ""}
              onChange={(e) => setActiveProjectId(e.target.value || null)}
            >
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.source_lang} → {p.target_lang})
                </option>
              ))}
              {projects.length === 0 && (
                <option value="">No project selected</option>
              )}
            </select>

            <Badge
              tone={mediaEngineQuery.data?.has_nvenc ? "success" : "neutral"}
            >
              {mediaEngineQuery.data?.has_nvenc ? "NVENC Ready" : "NVENC N/A"}
            </Badge>
            <Badge
              tone={mediaEngineQuery.data?.has_libass ? "success" : "warning"}
            >
              {mediaEngineQuery.data?.has_libass ? "libass Ready" : "libass Missing"}
            </Badge>
          </>
        }
      />

      {feedback && (
        <div className="rounded-md border border-border bg-surface-elevated px-3 py-2 text-xs text-foreground">
          {feedback}
        </div>
      )}

      {activeRenderTask && (
        <Card>
          <CardContent className="space-y-2 py-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="flex items-center gap-2 font-medium text-primary">
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                {activeRenderTask.stage_message || "Rendering MP4 export..."}
              </span>
              <span className="font-mono">
                {Math.round(activeRenderTask.progress)}%
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-surface">
              <div
                className="h-full bg-primary transition-all"
                style={{
                  width: `${Math.min(100, Math.max(4, activeRenderTask.progress))}%`,
                }}
              />
            </div>
          </CardContent>
        </Card>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Film className="h-4 w-4 text-primary" />
              Render Configuration
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Video Encoder
                </label>
                <select
                  aria-label="Video Encoder"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.encoder}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      encoder: e.target.value as VideoExportConfig["encoder"],
                    }))
                  }
                >
                  <option value="auto">Auto (Prefer NVENC, fallback x264)</option>
                  <option value="h264_nvenc">NVIDIA NVENC (h264_nvenc)</option>
                  <option value="libx264">CPU Software (libx264)</option>
                </select>
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Quality Preset
                </label>
                <select
                  aria-label="Quality Preset"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.quality_preset}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      quality_preset: e.target
                        .value as VideoExportConfig["quality_preset"],
                    }))
                  }
                >
                  <option value="fast">Fast Draft (CRF 23 / CQ 26)</option>
                  <option value="balanced">Balanced (CRF 20 / CQ 21)</option>
                  <option value="high">High Quality (CRF 18 / CQ 18)</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Audio Track Source
                </label>
                <select
                  aria-label="Audio Track Source"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.audio_source}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      audio_source: e.target
                        .value as VideoExportConfig["audio_source"],
                    }))
                  }
                >
                  <option value="dubbed_mix">Dubbed Audio Mix (Ducked + Khmer)</option>
                  <option value="dialogue_bus">Khmer Dialogue Only</option>
                  <option value="original">Original Audio</option>
                </select>
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Audio Bitrate (AAC)
                </label>
                <select
                  aria-label="Audio Bitrate"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.audio_bitrate_kbps}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      audio_bitrate_kbps: Number(e.target.value),
                    }))
                  }
                >
                  <option value={128}>128 kbps</option>
                  <option value={192}>192 kbps</option>
                  <option value={256}>256 kbps</option>
                  <option value={320}>320 kbps</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Subtitles Mode
                </label>
                <select
                  aria-label="Subtitles Mode"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.subtitle_mode}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      subtitle_mode: e.target
                        .value as VideoExportConfig["subtitle_mode"],
                    }))
                  }
                >
                  <option value="burn_in">Burned-In ASS (Noto Sans Khmer)</option>
                  <option value="soft_track">Selectable MP4 Subtitle Track</option>
                  <option value="both">Both Burned-In + Soft Track</option>
                  <option value="none">No Subtitles</option>
                </select>
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Subtitle Style
                </label>
                <select
                  aria-label="Subtitle Style"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={config.style_id ?? "default-khmer"}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      style_id: e.target.value || null,
                    }))
                  }
                >
                  {styles.map((st) => (
                    <option key={st.id} value={st.id}>
                      {st.name} ({st.font_family})
                    </option>
                  ))}
                  {styles.length === 0 && (
                    <option value="default-khmer">Khmer Drama Default</option>
                  )}
                </select>
              </div>
            </div>

            <div className="space-y-2 rounded border border-border bg-surface p-2.5">
              <label className="flex items-center gap-2 text-foreground cursor-pointer">
                <input
                  type="checkbox"
                  checked={config.mask_bottom_subtitle_bar}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      mask_bottom_subtitle_bar: e.target.checked,
                    }))
                  }
                  className="accent-primary"
                />
                <span>Blur original burned-in bottom subtitle strip</span>
              </label>

              {config.mask_bottom_subtitle_bar && (
                <div className="space-y-1 pl-5">
                  <div className="flex justify-between text-muted-foreground">
                    <span>Bottom Strip Height</span>
                    <span className="font-mono">
                      {Math.round(config.mask_height_pct * 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.08}
                    max={0.28}
                    step={0.02}
                    value={config.mask_height_pct}
                    onChange={(e) =>
                      setConfig((c) => ({
                        ...c,
                        mask_height_pct: parseFloat(e.target.value),
                      }))
                    }
                    className="w-full accent-primary"
                  />
                </div>
              )}
            </div>

            <div>
              <label className="mb-1 block text-muted-foreground">
                Output Filename (optional, saved in project/exports/)
              </label>
              <input
                type="text"
                placeholder="e.g. drama_ep01_khmer.mp4"
                className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                value={config.output_filename ?? ""}
                onChange={(e) =>
                  setConfig((c) => ({
                    ...c,
                    output_filename: e.target.value || null,
                  }))
                }
              />
            </div>

            <Button
              className="w-full"
              onClick={() => startExportMutation.mutate()}
              disabled={
                !inTauri ||
                !activeProjectId ||
                startExportMutation.isPending ||
                Boolean(activeRenderTask)
              }
            >
              <Film className="h-4 w-4" />
              {startExportMutation.isPending || activeRenderTask
                ? "Rendering & Running QA..."
                : "Render MP4 & Run QA"}
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center justify-between text-base">
              <span className="flex items-center gap-2">
                <ShieldCheck className="h-4 w-4 text-primary" />
                Export Preview &amp; QA Report
              </span>
              {selectedExport && (
                <Badge tone={statusTone(selectedExport.record.status)}>
                  {selectedExport.record.status}
                </Badge>
              )}
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            {selectedExport ? (
              <>
                {selectedExport.preview_url ? (
                  <video
                    key={selectedExport.preview_url}
                    src={selectedExport.preview_url}
                    controls
                    className="aspect-video w-full rounded-lg border border-border bg-black object-contain"
                  />
                ) : (
                  <div className="flex aspect-video items-center justify-center rounded-lg border border-border bg-surface text-muted-foreground">
                    Export video preview unavailable.
                  </div>
                )}

                <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-surface px-2.5 py-2">
                  <div className="min-w-0">
                    <div className="truncate font-mono text-foreground">
                      {selectedExport.record.output_path}
                    </div>
                    <div className="text-muted-foreground">
                      Size: {formatBytes(selectedExport.record.file_size_bytes)}
                      {selectedExport.qa_report?.encoder_used
                        ? ` · Encoder: ${selectedExport.qa_report.encoder_used}`
                        : ""}
                      {selectedExport.record.duration_ms
                        ? ` · Duration: ${(selectedExport.record.duration_ms / 1000).toFixed(2)}s`
                        : ""}
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() =>
                      revalidateMutation.mutate(selectedExport.record.id)
                    }
                    disabled={revalidateMutation.isPending}
                  >
                    <RefreshCw className="h-3.5 w-3.5" />
                    Re-run QA
                  </Button>
                </div>

                {selectedExport.qa_report ? (
                  <div className="space-y-1.5">
                    {selectedExport.qa_report.checks.map((chk) => (
                      <div
                        key={chk.id}
                        className="flex items-start justify-between gap-2 rounded border border-border bg-surface px-2.5 py-1.5"
                      >
                        <div className="flex items-start gap-2">
                          {chk.passed ? (
                            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400" />
                          ) : (
                            <XCircle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-red-400" />
                          )}
                          <div>
                            <div className="font-medium text-foreground">
                              {chk.label}
                            </div>
                            <div className="text-muted-foreground">
                              {chk.detail}
                            </div>
                          </div>
                        </div>
                        <Badge
                          tone={
                            chk.passed
                              ? "success"
                              : chk.severity === "error"
                              ? "danger"
                              : "warning"
                          }
                        >
                          {chk.passed ? "pass" : chk.severity}
                        </Badge>
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="text-muted-foreground">
                    QA report pending render completion.
                  </p>
                )}
              </>
            ) : (
              <p className="text-muted-foreground">
                No exports yet for this project. Configure your render settings
                and click &ldquo;Render MP4 &amp; Run QA&rdquo;.
              </p>
            )}
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">
            Export History ({exportsList.length})
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2 text-xs">
          {exportsList.length === 0 ? (
            <p className="text-muted-foreground">
              No rendered MP4 exports recorded yet.
            </p>
          ) : (
            exportsList.map((item) => {
              const active = item.record.id === selectedExportId;
              return (
                <div
                  key={item.record.id}
                  onClick={() => setSelectedExportId(item.record.id)}
                  className={`flex flex-wrap items-center justify-between gap-2 rounded-md border px-3 py-2 cursor-pointer ${
                    active
                      ? "border-primary bg-primary/5"
                      : "border-border bg-surface"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="truncate font-mono text-foreground">
                      {item.record.output_path}
                    </div>
                    <div className="text-muted-foreground">
                      {formatBytes(item.record.file_size_bytes)} ·{" "}
                      {item.qa_report?.encoder_used || item.record.format}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <Badge tone={statusTone(item.record.status)}>
                      {item.record.status}
                    </Badge>
                    <Button
                      size="icon"
                      variant="ghost"
                      aria-label="Delete export"
                      onClick={(e) => {
                        e.stopPropagation();
                        deleteMutation.mutate({
                          id: item.record.id,
                          deleteFile: true,
                        });
                      }}
                    >
                      <Trash2 className="h-3.5 w-3.5 text-danger" />
                    </Button>
                  </div>
                </div>
              );
            })
          )}
        </CardContent>
      </Card>
    </div>
  );
}
