import { useQuery } from "@tanstack/react-query";
import {
  ArrowRight,
  Cpu,
  Film,
  FolderKanban,
  Play,
  RefreshCw,
  Server,
  Terminal,
  Wifi,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import type { useWorker } from "@/hooks/useWorker";
import { getMediaEngineStatus, getProjectSummary } from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

function stateTone(state?: string) {
  switch (state) {
    case "ready":
      return "success" as const;
    case "starting":
      return "warning" as const;
    case "error":
      return "danger" as const;
    default:
      return "neutral" as const;
  }
}

export function HomeDashboard({ worker }: { worker: ReturnType<typeof useWorker> }) {
  const {
    inTauri,
    statusQuery,
    pingMutation,
    restartMutation,
    selfTestMutation,
  } = worker;
  const latestProgress = useAppStore((s) => s.latestProgress);
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveSection = useAppStore((s) => s.setActiveSection);

  const mediaQuery = useQuery({
    queryKey: ["media", "engine-status"],
    queryFn: getMediaEngineStatus,
    enabled: inTauri,
  });

  const summaryQuery = useQuery({
    queryKey: ["projects", "summary", activeProjectId],
    queryFn: () => getProjectSummary(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const status = statusQuery.data;
  const caps = status?.capabilities;
  const media = mediaQuery.data;
  const summary = summaryQuery.data;

  const source = summary?.assets.find((asset) => asset.role === "source_video");
  const hasAudio = summary?.assets.some((asset) => asset.role === "extracted_audio_ai");
  const project = summary?.project;
  const loadingProject = Boolean(activeProjectId) && summaryQuery.isLoading;

  return (
    <div className="space-y-6">
      <PageHeader
        title="Dubbing workspace"
        description="Manage the current production and check your local rendering tools."
        actions={
          <>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setActiveSection("projects")}
            >
              <FolderKanban className="h-3.5 w-3.5" />
              Projects
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!inTauri || pingMutation.isPending}
              onClick={() => pingMutation.mutate()}
            >
              <Wifi className="h-3.5 w-3.5" />
              Ping
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!inTauri || restartMutation.isPending}
              onClick={() => restartMutation.mutate()}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Restart
            </Button>
            <Button
              size="sm"
              disabled={!inTauri || selfTestMutation.isPending}
              onClick={() => selfTestMutation.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              {selfTestMutation.isPending
                ? "Running Self-Test..."
                : "Run Worker Self-Test"}
            </Button>
          </>
        }
      />

      {!inTauri && (
        <div className="rounded-xl border border-amber-500/35 bg-amber-500/8 px-4 py-3 text-xs leading-relaxed text-amber-800 dark:text-amber-200">
          Browser preview mode active — local Tauri commands are disabled. Run{" "}
          <code className="rounded bg-surface px-1.5 py-0.5 font-mono text-foreground">
            npm run dev
          </code>{" "}
          or{" "}
          <code className="rounded bg-surface px-1.5 py-0.5 font-mono text-foreground">
            scripts/dev.ps1
          </code>{" "}
          to connect to SQLite, FFmpeg, and the Python 3.12.10 AI worker.
        </div>
      )}

      <section aria-label="Active production" className="overflow-hidden rounded-xl border border-border bg-surface">
        <div className="grid md:grid-cols-[minmax(0,1fr)_minmax(13rem,0.55fr)]">
          <div className="min-w-0 p-6 md:p-8">
            <div className="flex items-center gap-2 text-sm text-muted-foreground">
              <Film className="size-4 text-primary" /> Active project
            </div>
            <h2 className="my-3 break-words text-3xl font-semibold tracking-tight">
              {project?.name ?? (loadingProject ? "Loading project…" : summaryQuery.isError ? "Project unavailable" : "Start a dubbing project")}
            </h2>
            <p className="break-words text-sm text-muted-foreground">
              {source ? source.file_path.split(/[\\/]/).pop() : summaryQuery.isError ? String(summaryQuery.error) :
                loadingProject ? "Reading project details." : project ? "Import media with an audio track to begin dubbing." :
                "Create a project and import the video you want to localize."}
            </p>
            <Button className="mt-5" onClick={() => setActiveSection(hasAudio ? "auto-dubbing" : "projects")}>
              {hasAudio ? "Continue to auto-dubbing" : project ? "Manage source media" : "Open projects"}
              <ArrowRight className="size-4" />
            </Button>
          </div>
          <div className="flex flex-col justify-center gap-4 border-t border-border bg-surface-elevated p-6 md:border-t-0 md:border-l">
            {project && <span className="font-mono text-sm text-foreground">{project.source_lang} → {project.target_lang}</span>}
            <div className="text-sm font-semibold">Review workspace</div>
            <button className="flex items-center justify-between text-left text-sm hover:text-primary" onClick={() => setActiveSection("manual-studio")}>Open audio timeline <ArrowRight className="size-4" /></button>
            <button className="flex items-center justify-between text-left text-sm hover:text-primary" onClick={() => setActiveSection("subtitles")}>Edit subtitles <ArrowRight className="size-4" /></button>
            <button className="flex items-center justify-between text-left text-sm hover:text-primary" onClick={() => setActiveSection("batch")}>Batch episodes queue <ArrowRight className="size-4" /></button>
            <button className="flex items-center justify-between text-left text-sm hover:text-primary" onClick={() => setActiveSection("models")}>AI models &amp; VoxPocket v6.3 <ArrowRight className="size-4" /></button>
            <button className="flex items-center justify-between text-left text-sm hover:text-primary" onClick={() => setActiveSection("export")}>Review exports &amp; QA <ArrowRight className="size-4" /></button>
          </div>
        </div>
      </section>

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <Card>
          <CardHeader className="flex-row items-center justify-between gap-2 px-4 pt-4 pb-2">
            <CardTitle className="flex items-center gap-2 text-sm whitespace-nowrap">
              <Server className="h-4 w-4 shrink-0 text-primary" />
              Python Worker
            </CardTitle>
            <Badge tone={stateTone(status?.state)}>
              {status?.state ?? (inTauri ? "connecting" : "offline")}
            </Badge>
          </CardHeader>
          <CardContent className="divide-y divide-border/70 px-4 pt-1 pb-4 text-xs">
            <div className="flex items-center justify-between py-2 first:pt-0">
              <span className="text-muted-foreground">PID</span>
              <span className="font-mono tabular-nums">{status?.pid ?? "—"}</span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">Python</span>
              <span className="font-mono tabular-nums">
                {status?.python_version ?? "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">Protocol</span>
              <span className="font-mono tabular-nums">
                {status?.protocol_version ?? "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2 last:pb-0">
              <span className="text-muted-foreground">Uptime</span>
              <span className="font-mono tabular-nums">
                {status?.uptime_seconds != null
                  ? `${status.uptime_seconds.toFixed(1)}s`
                  : "—"}
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex-row items-center justify-between gap-2 px-4 pt-4 pb-2">
            <CardTitle className="flex items-center gap-2 text-sm whitespace-nowrap">
              <Cpu className="h-4 w-4 shrink-0 text-primary" />
              Hardware Profile
            </CardTitle>
            <Badge tone={caps?.cuda_available ? "primary" : "neutral"}>
              {caps?.cuda_available
                ? "CUDA Ready"
                : caps?.gpu_name
                  ? "GPU Detected"
                  : caps ? "CPU Mode" : "Unknown"}
            </Badge>
          </CardHeader>
          <CardContent className="divide-y divide-border/70 px-4 pt-1 pb-4 text-xs">
            <div className="flex items-center justify-between gap-2 py-2 first:pt-0">
              <span className="text-muted-foreground">GPU</span>
              <span className="truncate font-mono">
                {caps?.gpu_name?.replace("NVIDIA GeForce ", "") ?? "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">VRAM</span>
              <span className="font-mono tabular-nums">
                {caps?.vram_mb != null ? `${caps.vram_mb} MiB` : "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">CPU Threads</span>
              <span className="font-mono tabular-nums">
                {caps?.cpu_count ?? "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2 last:pb-0">
              <span className="text-muted-foreground">PyTorch</span>
              <span className="font-mono">
                {caps ? (caps.torch_installed ? "Loaded" : "Missing") : "—"}
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex-row items-center justify-between gap-2 px-4 pt-4 pb-2">
            <CardTitle className="flex items-center gap-2 text-sm whitespace-nowrap">
              <Film className="h-4 w-4 shrink-0 text-primary" />
              FFmpeg Engine
            </CardTitle>
            <Badge
              tone={
                media?.ffmpeg_available && media?.ffprobe_available
                  ? "success"
                  : media
                    ? "danger"
                    : "neutral"
              }
            >
              {media
                ? media.ffmpeg_available && media.ffprobe_available
                  ? "Ready"
                  : "Missing"
                : inTauri
                  ? "Checking"
                  : "Offline"}
            </Badge>
          </CardHeader>
          <CardContent className="divide-y divide-border/70 px-4 pt-1 pb-4 text-xs">
            <div className="flex items-center justify-between gap-2 py-2 first:pt-0">
              <span className="text-muted-foreground">Version</span>
              <span className="truncate font-mono tabular-nums">
                {media?.ffmpeg_version?.replace("ffmpeg version ", "") ?? "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">H.264 / NVENC</span>
              <span className="font-mono">
                {media
                  ? `${media.has_libx264 ? "x264" : "no"} / ${media.has_nvenc ? "nvenc" : "no"}`
                  : "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2">
              <span className="text-muted-foreground">libass</span>
              <span className="font-mono">
                {media ? (media.has_libass ? "enabled" : "missing") : "—"}
              </span>
            </div>
            <div className="flex items-center justify-between py-2 last:pb-0">
              <span className="text-muted-foreground">Rubberband</span>
              <span className="font-mono">
                {media ? (media.has_rubberband ? "enabled" : "atempo") : "—"}
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex-row items-center justify-between gap-2 px-4 pt-4 pb-2">
            <CardTitle className="flex items-center gap-2 text-sm whitespace-nowrap">
              <Terminal className="h-4 w-4 shrink-0 text-primary" />
              Worker Self-Test
            </CardTitle>
            <Badge
              tone={
                selfTestMutation.isSuccess
                  ? "success"
                  : selfTestMutation.isError
                    ? "danger"
                    : "neutral"
              }
            >
              {selfTestMutation.isPending
                ? "Running"
                : selfTestMutation.isSuccess
                  ? "Passed"
                  : selfTestMutation.isError
                    ? "Failed"
                    : "Idle"}
            </Badge>
          </CardHeader>
          <CardContent className="space-y-3 px-4 pt-2 pb-4 text-xs">
            <div className="space-y-2">
              <div className="h-2 w-full overflow-hidden rounded-full bg-surface-elevated">
                <div
                  className="h-full bg-primary transition-all duration-150"
                  style={{ width: `${latestProgress?.percent ?? 0}%` }}
                />
              </div>
              <div className="flex items-center justify-between gap-2 text-muted-foreground">
                <span className="truncate">
                  {latestProgress?.message ?? "Ready to run JSON-RPC check"}
                </span>
                <span className="font-mono tabular-nums">
                  {latestProgress ? `${latestProgress.percent.toFixed(0)}%` : "0%"}
                </span>
              </div>
            </div>

            {selfTestMutation.data && (
              <div className="rounded-lg border border-border bg-surface-elevated p-2.5 font-mono text-[11px] tabular-nums">
                Task {selfTestMutation.data.task_id.slice(0, 8)} ·{" "}
                {selfTestMutation.data.steps_completed} steps (
                {selfTestMutation.data.python_version})
              </div>
            )}

            {(status?.last_error || selfTestMutation.error) && (
              <div className="rounded-lg border border-red-500/35 bg-red-500/10 p-2.5 text-red-700 dark:text-red-300">
                {String(selfTestMutation.error ?? status?.last_error)}
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
