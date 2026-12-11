import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Cpu,
  Download,
  HardDriveDownload,
  KeyRound,
  Layers,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  ShieldCheck,
  Trash2,
  XCircle,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { PageHeader } from "@/components/ui/page-header";
import {
  cancelAssetDownload,
  cancelScheduledTask,
  checkLipsyncCompatibility,
  deleteProviderCredential,
  enqueueDiagnosticDag,
  getLocalNmtStatus,
  getSystemResources,
  installLocalNmt,
  installVoxpocketModel,
  isTauriRuntime,
  listDownloads,
  listModelCatalog,
  listProvidersStatus,
  listScheduledTasks,
  loadVoxpocketModel,
  pauseAssetDownload,
  removeInstalledModel,
  removeLocalNmt,
  resumeAssetDownload,
  retryScheduledTask,
  setProviderCredential,
  subscribeSchedulerEvents,
  unloadWorkerModels,
  verifyVoxpocketModel,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

function statusTone(status: string) {
  switch (status) {
    case "completed":
      return "success" as const;
    case "running":
    case "downloading":
      return "primary" as const;
    case "queued":
    case "paused":
    case "interrupted":
      return "warning" as const;
    case "failed":
    case "cancelled":
      return "danger" as const;
    default:
      return "neutral" as const;
  }
}

export function ModelsProvidersView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const pushToast = useAppStore((s) => s.pushToast);
  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [secretInput, setSecretInput] = useState("");
  const [feedback, setFeedback] = useState<string | null>(null);
  const [capabilityFilter, setCapabilityFilter] = useState<string>("all");
  const [voxDevice, setVoxDevice] = useState<string>("auto");
  const [voxPrecision, setVoxPrecision] = useState<string>("fp16");
  const [confirmRemoveModelId, setConfirmRemoveModelId] = useState<string | null>(null);
  const [lipsyncCompat, setLipsyncCompat] = useState<Record<string, unknown> | null>(null);

  useEffect(() => {
    let unsub: (() => void) | undefined;
    subscribeSchedulerEvents(
      () => {
        queryClient.invalidateQueries({ queryKey: ["scheduler", "tasks"] });
      },
      () => {
        queryClient.invalidateQueries({ queryKey: ["downloads", "list"] });
      }
    ).then((fn) => {
      unsub = fn;
    });
    return () => {
      unsub?.();
    };
  }, [queryClient]);

  const resourcesQuery = useQuery({
    queryKey: ["system", "resources"],
    queryFn: getSystemResources,
    enabled: inTauri,
    refetchInterval: 10_000,
  });

  const providersQuery = useQuery({
    queryKey: ["providers", "catalog"],
    queryFn: listProvidersStatus,
    enabled: inTauri,
  });

  const tasksQuery = useQuery({
    queryKey: ["scheduler", "tasks"],
    queryFn: () => listScheduledTasks(),
    enabled: inTauri,
    refetchInterval: 4_000,
  });

  const downloadsQuery = useQuery({
    queryKey: ["downloads", "list"],
    queryFn: listDownloads,
    enabled: inTauri,
    refetchInterval: 4_000,
  });

  const catalogQuery = useQuery({
    queryKey: ["models", "catalog"],
    queryFn: listModelCatalog,
    enabled: inTauri,
  });

  const localNmtQuery = useQuery({
    queryKey: ["models", "local-nmt"],
    queryFn: getLocalNmtStatus,
    enabled: inTauri,
  });

  const refreshModels = () => {
    queryClient.invalidateQueries({ queryKey: ["models", "catalog"] });
    queryClient.invalidateQueries({ queryKey: ["models", "local-nmt"] });
    queryClient.invalidateQueries({ queryKey: ["providers", "catalog"] });
    queryClient.invalidateQueries({ queryKey: ["system", "resources"] });
  };

  const installVoxMutation = useMutation({
    mutationFn: installVoxpocketModel,
    onSuccess: (res) => {
      const msg = `VoxPocket v6.3 installed/verified: ${String(res.local_path ?? "ready")}`;
      setFeedback(msg);
      pushToast({ tone: "success", title: "VoxPocket v6.3", message: msg });
      refreshModels();
    },
    onError: (err) => {
      setFeedback(String(err));
      pushToast({ tone: "error", title: "VoxPocket install failed", message: String(err) });
    },
  });

  const verifyVoxMutation = useMutation({
    mutationFn: verifyVoxpocketModel,
    onSuccess: (res) => {
      const msg = `VoxPocket verify: ${JSON.stringify(res)}`;
      setFeedback(msg);
      refreshModels();
    },
    onError: (err) => setFeedback(String(err)),
  });

  const loadVoxMutation = useMutation({
    mutationFn: () =>
      loadVoxpocketModel(
        voxDevice === "auto" ? undefined : voxDevice,
        voxPrecision
      ),
    onSuccess: (res) => {
      const msg = `VoxPocket loaded (${String(res.device ?? voxDevice)} · ${String(res.precision ?? voxPrecision)})`;
      setFeedback(msg);
      pushToast({ tone: "success", title: "Model Loaded", message: msg });
      refreshModels();
    },
    onError: (err) => setFeedback(String(err)),
  });

  const installNmtMutation = useMutation({
    mutationFn: installLocalNmt,
    onSuccess: () => {
      setFeedback("Local NLLB-200 (600M) model downloaded for offline translation.");
      pushToast({ tone: "success", title: "NLLB-200 Ready" });
      refreshModels();
    },
    onError: (err) => setFeedback(String(err)),
  });

  const removeModelMutation = useMutation({
    mutationFn: async (modelId: string) => {
      if (modelId === "nllb-200-distilled-600M" || modelId.includes("nllb")) {
        await removeLocalNmt();
      } else {
        await removeInstalledModel(modelId);
      }
    },
    onSuccess: () => {
      setConfirmRemoveModelId(null);
      setFeedback("Removed installed model weights from disk.");
      refreshModels();
    },
    onError: (err) => {
      setConfirmRemoveModelId(null);
      setFeedback(String(err));
    },
  });

  const unloadMutation = useMutation({
    mutationFn: () => unloadWorkerModels(),
    onSuccess: () => {
      setFeedback("Unloaded idle Python worker AI models and freed GPU VRAM.");
      pushToast({ tone: "info", title: "VRAM Freed" });
      refreshModels();
    },
    onError: (err) => setFeedback(String(err)),
  });

  const probeLipsyncMutation = useMutation({
    mutationFn: checkLipsyncCompatibility,
    onSuccess: (res) => {
      setLipsyncCompat(res);
      setFeedback(`Lip-sync probe: ${JSON.stringify(res)}`);
    },
    onError: (err) => setFeedback(String(err)),
  });

  const saveCredMutation = useMutation({
    mutationFn: ({ keyName, secret }: { keyName: string; secret: string }) =>
      setProviderCredential(keyName, secret),
    onSuccess: () => {
      setEditingKey(null);
      setSecretInput("");
      setFeedback("Credential saved to Windows Credential Manager.");
      queryClient.invalidateQueries({ queryKey: ["providers", "catalog"] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const deleteCredMutation = useMutation({
    mutationFn: deleteProviderCredential,
    onSuccess: () => {
      setFeedback("Credential removed from Windows Credential Manager.");
      queryClient.invalidateQueries({ queryKey: ["providers", "catalog"] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const runDagMutation = useMutation({
    mutationFn: () => enqueueDiagnosticDag(),
    onSuccess: () => {
      setFeedback("Enqueued 4-node diagnostic DAG (1 GPU slot enforced).");
      queryClient.invalidateQueries({ queryKey: ["scheduler", "tasks"] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const cancelTaskMutation = useMutation({
    mutationFn: cancelScheduledTask,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["scheduler", "tasks"] }),
  });

  const retryTaskMutation = useMutation({
    mutationFn: retryScheduledTask,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["scheduler", "tasks"] }),
  });

  const pauseDlMutation = useMutation({
    mutationFn: pauseAssetDownload,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["downloads", "list"] }),
  });

  const resumeDlMutation = useMutation({
    mutationFn: resumeAssetDownload,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["downloads", "list"] }),
  });

  const cancelDlMutation = useMutation({
    mutationFn: cancelAssetDownload,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["downloads", "list"] }),
  });

  const res = resourcesQuery.data;
  const providers = providersQuery.data ?? [];
  const tasks = tasksQuery.data ?? [];
  const downloads = downloadsQuery.data ?? [];
  const catalog = catalogQuery.data ?? [];
  const capabilities = ["all", ...Array.from(new Set(catalog.map((m) => m.capability)))];
  const filteredCatalog =
    capabilityFilter === "all"
      ? catalog
      : catalog.filter((m) => m.capability === capabilityFilter);

  return (
    <div className="space-y-6">
      <ConfirmDialog
        open={confirmRemoveModelId !== null}
        title="Remove Installed Model?"
        description={`This removes local downloaded weights for "${confirmRemoveModelId ?? ""}" from disk. Projects and voice profiles remain intact, and you can re-download later.`}
        confirmLabel="Remove Weights"
        busy={removeModelMutation.isPending}
        onCancel={() => setConfirmRemoveModelId(null)}
        onConfirm={() => {
          if (confirmRemoveModelId) {
            removeModelMutation.mutate(confirmRemoveModelId);
          }
        }}
      />

      <PageHeader
        title="Models, Providers & Task Queue"
        description="On-demand local model catalog, VoxPocket v6.3 gated setup, OS-backed credentials, concurrency slots, and scheduler queues."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={!inTauri || unloadMutation.isPending}
              onClick={() => unloadMutation.mutate()}
            >
              <Archive className="h-3.5 w-3.5" />
              {unloadMutation.isPending ? "Freeing VRAM…" : "Free VRAM"}
            </Button>
            <Button
              size="sm"
              disabled={!inTauri || runDagMutation.isPending}
              onClick={() => runDagMutation.mutate()}
            >
              <Play className="h-3.5 w-3.5" />
              Run Diagnostic DAG
            </Button>
          </div>
        }
      />

      {feedback && (
        <Card className="border-primary/40 bg-primary/5">
          <CardContent className="pt-4 text-xs text-foreground">
            {feedback}
          </CardContent>
        </Card>
      )}

      <div className="grid gap-4 md:grid-cols-4">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Cpu className="h-4 w-4 text-primary" />
              GPU & VRAM
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-1 text-xs">
            <div className="truncate font-mono">{res?.gpu_name ?? "—"}</div>
            <div className="text-muted-foreground">
              {res?.vram_total_mb != null
                ? `${res.vram_used_mb ?? 0} / ${res.vram_total_mb} MiB used`
                : "No NVIDIA GPU probed"}
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Concurrency Slots</CardTitle>
          </CardHeader>
          <CardContent className="space-y-1 text-xs font-mono">
            <div>GPU Heavy: {res?.gpu_heavy_slots ?? 1}</div>
            <div>CPU Light: {res?.cpu_light_slots ?? 4}</div>
            <div>Network I/O: {res?.network_io_slots ?? 3}</div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Recommended Preset</CardTitle>
          </CardHeader>
          <CardContent className="space-y-1 text-xs">
            <Badge tone="primary">{res?.recommended_preset ?? "balanced"}</Badge>
            <div className="text-muted-foreground">
              {res?.cpu_threads ?? "—"} logical CPU threads
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <ShieldCheck className="h-4 w-4 text-primary" />
              Credential Store
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Secrets are stored exclusively in Windows Credential Manager—never in
            SQLite or <code className="font-mono">.xaku</code> files.
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3">
          <div>
            <CardTitle className="flex items-center gap-2">
              <HardDriveDownload className="h-4 w-4 text-primary" />
              Local AI Model Catalog ({filteredCatalog.length}/{catalog.length})
            </CardTitle>
            <p className="mt-1 text-xs text-muted-foreground">
              Models install on demand and remain separate from the application binary.
              VoxPocket v6.3 requires accepting access on Hugging Face (muyleanging/VoxPocket-v6)
              and setting your <code className="font-mono">HF_TOKEN</code> below.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {capabilities.map((cap) => (
              <Button
                key={cap}
                size="sm"
                variant={capabilityFilter === cap ? "default" : "secondary"}
                onClick={() => setCapabilityFilter(cap)}
              >
                {cap}
              </Button>
            ))}
          </div>
        </CardHeader>
        <CardContent className="space-y-3">
          {filteredCatalog.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              {inTauri
                ? "No models matched the selected capability."
                : "Launch the Tauri desktop app to inspect installed AI models."}
            </p>
          ) : (
            filteredCatalog.map((m) => {
              const isVox = m.model_id.includes("voxpocket");
              const isNmt = m.model_id.includes("nllb");
              const isLipsync = m.capability === "lip_sync";
              const installedMb =
                m.installed_size_bytes > 0
                  ? `${(m.installed_size_bytes / (1024 * 1024)).toFixed(1)} MB`
                  : "Not downloaded";

              return (
                <div
                  key={m.model_id}
                  className="flex flex-col gap-3 rounded-md border border-border bg-surface-elevated/40 p-3 text-xs lg:flex-row lg:items-center lg:justify-between"
                >
                  <div className="space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-sm font-semibold text-foreground">
                        {m.display_name}
                      </span>
                      <Badge tone="neutral">{m.capability}</Badge>
                      <Badge tone={m.installed ? "success" : "warning"}>
                        {m.installed ? (
                          <span className="flex items-center gap-1">
                            <CheckCircle2 className="h-3 w-3" /> Installed ({installedMb})
                          </span>
                        ) : (
                          `Est. ${m.estimated_size_mb} MB`
                        )}
                      </Badge>
                      {m.requires_auth && (
                        <Badge tone={m.auth_configured ? "success" : "warning"}>
                          {m.auth_configured ? "HF Token Ready" : "Gated HF Auth"}
                        </Badge>
                      )}
                    </div>
                    <div className="text-muted-foreground">{m.description}</div>
                    <div className="font-mono text-[11px] text-muted-foreground">
                      ID: {m.model_id} · Rev: {m.revision.slice(0, 12)} · Min RAM:{" "}
                      {m.min_ram_gb} GB · Min VRAM: {m.min_vram_gb} GB · License:{" "}
                      {m.license}
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      Attribution: {m.attribution} · {m.compatible_note}
                    </div>
                    {isLipsync && lipsyncCompat && (
                      <div className="font-mono text-[11px] text-primary">
                        Hardware probe: {JSON.stringify(lipsyncCompat)}
                      </div>
                    )}
                    {isNmt && localNmtQuery.data && (
                      <div className="font-mono text-[11px] text-muted-foreground">
                        Local NMT status:{" "}
                        {localNmtQuery.data.installed ? "Installed" : "Not downloaded"}
                      </div>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    {isVox && (
                      <>
                        <select
                          aria-label="VoxPocket device"
                          value={voxDevice}
                          onChange={(e) => setVoxDevice(e.target.value)}
                          className="rounded border border-border bg-surface px-2 py-1 text-xs"
                        >
                          <option value="auto">Auto (CUDA/CPU)</option>
                          <option value="cuda">CUDA</option>
                          <option value="cpu">CPU</option>
                        </select>
                        <select
                          aria-label="VoxPocket precision"
                          value={voxPrecision}
                          onChange={(e) => setVoxPrecision(e.target.value)}
                          className="rounded border border-border bg-surface px-2 py-1 text-xs"
                        >
                          <option value="fp16">FP16</option>
                          <option value="fp32">FP32</option>
                        </select>
                        <Button
                          size="sm"
                          disabled={installVoxMutation.isPending || !m.auth_configured}
                          title={
                            m.auth_configured
                              ? "Download pinned VoxPocket v6.3 revision"
                              : "Configure HF_TOKEN in Credential Store first"
                          }
                          onClick={() => installVoxMutation.mutate()}
                        >
                          {installVoxMutation.isPending ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <Download className="h-3.5 w-3.5" />
                          )}
                          Install / Update
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          disabled={!m.installed || verifyVoxMutation.isPending}
                          onClick={() => verifyVoxMutation.mutate()}
                        >
                          Verify
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          disabled={!m.installed || loadVoxMutation.isPending}
                          onClick={() => loadVoxMutation.mutate()}
                        >
                          Load Model
                        </Button>
                      </>
                    )}

                    {isNmt && (
                      <Button
                        size="sm"
                        disabled={installNmtMutation.isPending}
                        onClick={() => installNmtMutation.mutate()}
                      >
                        <Download className="h-3.5 w-3.5" />
                        {installNmtMutation.isPending ? "Installing…" : "Install NLLB-200"}
                      </Button>
                    )}

                    {isLipsync && (
                      <Button
                        size="sm"
                        variant="secondary"
                        disabled={probeLipsyncMutation.isPending}
                        onClick={() => probeLipsyncMutation.mutate()}
                      >
                        <AlertTriangle className="h-3.5 w-3.5" />
                        Check Compatibility
                      </Button>
                    )}

                    {m.installed && (
                      <Button
                        size="sm"
                        variant="danger"
                        onClick={() => setConfirmRemoveModelId(m.model_id)}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Remove
                      </Button>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>AI Provider Catalog ({providers.length})</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          {providers.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              {inTauri
                ? "Loading provider catalog..."
                : "Launch the Tauri desktop app to inspect providers and credentials."}
            </p>
          ) : (
            providers.map((p) => (
              <div
                key={p.provider_id}
                className="flex flex-col gap-3 rounded-md border border-border bg-surface-elevated/40 p-3 text-xs md:flex-row md:items-center md:justify-between"
              >
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-semibold text-foreground">
                      {p.name}
                    </span>
                    <Badge tone="neutral">{p.capability.toUpperCase()}</Badge>
                    <Badge tone={p.is_local ? "primary" : "neutral"}>
                      {p.is_local ? "Local" : "Cloud"}
                    </Badge>
                    <Badge tone={p.available ? "success" : "warning"}>
                      {p.available ? "Ready" : p.version}
                    </Badge>
                  </div>
                  <div className="text-muted-foreground">{p.notes}</div>
                  <div className="font-mono text-[11px] text-muted-foreground">
                    Languages: {p.supported_languages.join(", ")} · Hardware:{" "}
                    {p.required_hardware} · License: {p.license}
                  </div>
                </div>

                {p.credential_key && (
                  <div className="flex flex-col items-end gap-2 shrink-0">
                    {editingKey === p.credential_key ? (
                      <div className="flex items-center gap-1.5">
                        <input
                          type="password"
                          value={secretInput}
                          onChange={(e) => setSecretInput(e.target.value)}
                          placeholder={`Enter ${p.credential_key}`}
                          className="w-48 rounded border border-border bg-surface px-2 py-1 text-xs"
                        />
                        <Button
                          size="sm"
                          disabled={!secretInput.trim() || saveCredMutation.isPending}
                          onClick={() =>
                            saveCredMutation.mutate({
                              keyName: p.credential_key!,
                              secret: secretInput.trim(),
                            })
                          }
                        >
                          Save
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            setEditingKey(null);
                            setSecretInput("");
                          }}
                        >
                          Cancel
                        </Button>
                      </div>
                    ) : (
                      <div className="flex items-center gap-2">
                        <Badge tone={p.credential_configured ? "success" : "warning"}>
                          <KeyRound className="h-3 w-3" />
                          {p.credential_key}:{" "}
                          {p.credential_configured ? "Configured" : "Not Set"}
                        </Badge>
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => {
                            setEditingKey(p.credential_key);
                            setSecretInput("");
                          }}
                        >
                          {p.credential_configured ? "Update" : "Set Key"}
                        </Button>
                        {p.credential_configured && (
                          <Button
                            size="icon"
                            variant="ghost"
                            title="Delete credential"
                            onClick={() =>
                              deleteCredMutation.mutate(p.credential_key!)
                            }
                          >
                            <Trash2 className="h-3.5 w-3.5 text-red-400" />
                          </Button>
                        )}
                      </div>
                    )}
                  </div>
                )}
              </div>
            ))
          )}
        </CardContent>
      </Card>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Layers className="h-4 w-4 text-primary" />
              Scheduled Tasks ({tasks.length})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            {tasks.length === 0 ? (
              <p className="text-muted-foreground">
                No tasks scheduled yet. Click <strong>Run Diagnostic DAG</strong>{" "}
                above to verify dependency-aware GPU/CPU scheduling.
              </p>
            ) : (
              tasks.slice(0, 12).map((t) => (
                <div
                  key={t.id}
                  className="flex items-center justify-between gap-2 rounded border border-border bg-surface-elevated/40 px-2.5 py-2"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-mono font-medium text-foreground">
                        {t.task_type}
                      </span>
                      <Badge tone={statusTone(t.status)}>{t.status}</Badge>
                      <span className="font-mono text-[10px] text-muted-foreground">
                        {t.resource_class}
                      </span>
                    </div>
                    <div className="truncate text-muted-foreground">
                      {t.error_message || t.stage_message}
                    </div>
                  </div>

                  <div className="flex items-center gap-1 shrink-0">
                    {(t.status === "queued" || t.status === "running") && (
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Cancel task"
                        onClick={() => cancelTaskMutation.mutate(t.id)}
                      >
                        <XCircle className="h-3.5 w-3.5 text-red-400" />
                      </Button>
                    )}
                    {(t.status === "failed" ||
                      t.status === "cancelled" ||
                      t.status === "interrupted") && (
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Retry task"
                        onClick={() => retryTaskMutation.mutate(t.id)}
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                      </Button>
                    )}
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Download className="h-4 w-4 text-primary" />
              Asset Downloads ({downloads.length})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            {downloads.length === 0 ? (
              <p className="text-muted-foreground">
                No model or font downloads queued. Model downloads will use HTTP
                Range resume and SHA-256 verification.
              </p>
            ) : (
              downloads.map((d) => (
                <div
                  key={d.id}
                  className="flex items-center justify-between gap-2 rounded border border-border bg-surface-elevated/40 px-2.5 py-2"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="truncate font-mono font-medium">
                        {d.resource_id}
                      </span>
                      <Badge tone={statusTone(d.status)}>{d.status}</Badge>
                    </div>
                    <div className="truncate text-muted-foreground">
                      {d.downloaded_bytes}
                      {d.total_bytes ? ` / ${d.total_bytes} bytes` : " bytes"}
                      {d.error_message ? ` · ${d.error_message}` : ""}
                    </div>
                  </div>
                  <div className="flex items-center gap-1 shrink-0">
                    {d.status === "downloading" && (
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Pause download"
                        onClick={() => pauseDlMutation.mutate(d.id)}
                      >
                        <Pause className="h-3.5 w-3.5" />
                      </Button>
                    )}
                    {(d.status === "paused" || d.status === "failed") && (
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Resume download"
                        onClick={() => resumeDlMutation.mutate(d.id)}
                      >
                        <Play className="h-3.5 w-3.5" />
                      </Button>
                    )}
                    {d.status !== "completed" && d.status !== "cancelled" && (
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Cancel download"
                        onClick={() => cancelDlMutation.mutate(d.id)}
                      >
                        <XCircle className="h-3.5 w-3.5 text-red-400" />
                      </Button>
                    )}
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
