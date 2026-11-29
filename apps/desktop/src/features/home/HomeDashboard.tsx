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
import { useWorker } from "@/hooks/useWorker";
import { getMediaEngineStatus, getProjectSummary } from "@/lib/tauri";
import { useAppStore, type NavSection } from "@/stores/appStore";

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

export function HomeDashboard() {
  const {
    inTauri,
    statusQuery,
    pingMutation,
    restartMutation,
    selfTestMutation,
  } = useWorker();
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

  const hasProject = Boolean(activeProjectId && summary?.project);
  const hasSource = Boolean(summary?.inspection);
  const stageSteps: {
    id: NavSection;
    title: string;
    status: string;
    tone: "primary" | "success" | "neutral";
    cta: string;
  }[] = [
    {
      id: "projects",
      title: "1. Projects & Import",
      status: hasSource ? "Source Ready" : hasProject ? "Active" : "Standby",
      tone: hasSource ? "success" : hasProject ? "primary" : "neutral",
      cta: "Manage",
    },
    {
      id: "auto-dubbing",
      title: "2. Auto-Dubbing & Translation",
      status:
        status?.state === "ready"
          ? hasSource
            ? "Ready"
            : "Worker Ready"
          : "Standby",
      tone: status?.state === "ready" && hasSource ? "primary" : "neutral",
      cta: "Launch",
    },
    {
      id: "manual-studio",
      title: "3. Manual Studio & BGM",
      status: hasSource ? "Workspace Ready" : "Standby",
      tone: "neutral",
      cta: "Open",
    },
    {
      id: "export",
      title: "4. Export & QA",
      status:
        media?.ffmpeg_available && media?.ffprobe_available
          ? "Engine Ready"
          : "Standby",
      tone: "neutral",
      cta: "Review",
    },
  ];

  return (
    <div className="space-y-6">
      <PageHeader
        title="Workstation Foundation"
        description="Pipeline overview & local compute runtime for Chinese → Khmer video localization."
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

      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle>Production Launchpad</CardTitle>
            {summary?.project && (
              <span className="font-mono text-xs text-muted-foreground tabular-nums">
                {summary.project.name} ({summary.project.source_lang} →{" "}
                {summary.project.target_lang})
              </span>
            )}
          </div>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
            {stageSteps.map((step, idx) => (
              <div key={step.id} className="flex items-stretch gap-2">
                <button
                  type="button"
                  onClick={() => setActiveSection(step.id)}
                  className="group flex flex-1 flex-col justify-between rounded-lg border border-border bg-surface-elevated/70 p-4 text-left transition-colors hover:border-primary/40 hover:bg-surface-elevated cursor-pointer"
                >
                  <div>
                    <div className="text-[13px] font-semibold tracking-tight text-foreground">
                      {step.title}
                    </div>
                    <div className="mt-2.5">
                      <Badge tone={step.tone}>{step.status}</Badge>
                    </div>
                  </div>
                  <div className="mt-4 inline-flex items-center gap-1 text-xs font-medium text-primary group-hover:underline">
                    <span>{step.cta}</span>
                    <ArrowRight className="h-3 w-3 transition-transform group-hover:translate-x-0.5" />
                  </div>
                </button>
                {idx < stageSteps.length - 1 && (
                  <div
                    className="hidden items-center text-muted-foreground/50 xl:flex"
                    aria-hidden="true"
                  >
                    <ArrowRight className="h-4 w-4" />
                  </div>
                )}
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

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
                  : "CPU Mode"}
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
