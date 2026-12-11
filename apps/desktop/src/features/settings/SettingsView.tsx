import { type MouseEvent, useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { ArchiveRestore, HardDrive, Save, ShieldCheck, Trash2 } from "lucide-react";
import type { AppSettings } from "@xakustudio/shared";
import { triggerThemeViewTransition } from "@/components/ui/animated-theme-toggler";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { PageHeader } from "@/components/ui/page-header";
import {
  clearCacheAndTemp,
  exportSettingsAndProfilesBackup,
  getAppSettings,
  getStorageUsage,
  importSettingsAndProfilesBackup,
  isTauriRuntime,
  saveAppSettings,
} from "@/lib/tauri";
import { useAppStore, type ThemeMode } from "@/stores/appStore";

function formatSize(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(2)} GB (${mb.toFixed(1)} MB)`;
  }
  return `${mb.toFixed(2)} MB`;
}

export function SettingsView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const pushToast = useAppStore((s) => s.pushToast);

  const settingsQuery = useQuery({
    queryKey: ["settings", "app"],
    queryFn: getAppSettings,
    enabled: inTauri,
  });

  const storageQuery = useQuery({
    queryKey: ["settings", "storage"],
    queryFn: getStorageUsage,
    enabled: inTauri,
  });

  const [draft, setDraft] = useState<AppSettings | null>(null);
  const [confirmCleanupOpen, setConfirmCleanupOpen] = useState(false);

  useEffect(() => {
    if (settingsQuery.data && !draft) {
      setDraft(settingsQuery.data);
    }
  }, [settingsQuery.data, draft]);

  const saveMutation = useMutation({
    mutationFn: (next: AppSettings) => saveAppSettings(next),
    onSuccess: (saved) => {
      setDraft(saved);
      queryClient.invalidateQueries({ queryKey: ["settings", "app"] });
      pushToast({ tone: "success", title: "Settings saved" });
    },
    onError: (e) => {
      pushToast({ tone: "error", title: "Save failed", message: String(e) });
    },
  });

  const cleanupMutation = useMutation({
    mutationFn: clearCacheAndTemp,
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["settings", "storage"] });
      pushToast({
        tone: "success",
        title: `Cleared ${res.removed_files} temp/cache files`,
        message: `Freed ${formatSize(res.freed_bytes)} (projects and models untouched)`,
      });
    },
    onError: (e) => {
      pushToast({ tone: "error", title: "Cleanup failed", message: String(e) });
    },
  });

  const switchTheme = (next: ThemeMode, event: MouseEvent<HTMLButtonElement>) => {
    if (theme === next) return;
    triggerThemeViewTransition(
      event.currentTarget,
      () => {
        document.documentElement.classList.toggle("dark", next === "dark");
        setTheme(next);
        if (draft) {
          const updated = { ...draft, theme: next };
          setDraft(updated);
          if (inTauri) void saveAppSettings(updated);
        }
      },
      { duration: 420, variant: "circle" }
    );
  };

  const handleBackupExport = async () => {
    const dest = await saveDialog({
      defaultPath: "xakustudio_settings_voices_backup.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (typeof dest !== "string") return;
    const res = await exportSettingsAndProfilesBackup(dest);
    pushToast({
      tone: "success",
      title: "Backup exported (no API keys included)",
      message: `${String(res.voice_profiles ?? 0)} voice profiles, ${String(res.characters ?? 0)} characters`,
    });
  };

  const handleBackupImport = async () => {
    const src = await openDialog({
      multiple: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (typeof src !== "string") return;
    const res = await importSettingsAndProfilesBackup(src);
    await queryClient.invalidateQueries({ queryKey: ["settings", "app"] });
    await queryClient.invalidateQueries({ queryKey: ["voices", "profiles"] });
    await queryClient.invalidateQueries({ queryKey: ["characters", "list"] });
    pushToast({
      tone: "success",
      title: "Backup restored",
      message: `Restored ${String(res.restored_voice_profiles ?? 0)} voices & ${String(res.restored_characters ?? 0)} characters`,
    });
  };

  const s = draft;
  const storage = storageQuery.data;

  return (
    <div className="space-y-6">
      <PageHeader
        title="Settings"
        description="General workspace defaults, AI providers, cloud privacy consent, performance tuning, and safe storage cleanup."
        actions={
          s && (
            <Button
              size="sm"
              disabled={!inTauri || saveMutation.isPending}
              onClick={() => saveMutation.mutate(s)}
            >
              <Save className="h-3.5 w-3.5" />
              {saveMutation.isPending ? "Saving…" : "Save Settings"}
            </Button>
          )
        }
      />

      <Card>
        <CardHeader>
          <CardTitle>Appearance</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <div className="text-sm font-medium">Color Theme</div>
            <div className="text-xs text-muted-foreground">
              Dark mode is recommended for extended timeline and subtitle editing.
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant={theme === "dark" ? "default" : "secondary"}
              onClick={(e) => switchTheme("dark", e)}
            >
              Dark
            </Button>
            <Button
              size="sm"
              variant={theme === "light" ? "default" : "secondary"}
              onClick={(e) => switchTheme("light", e)}
            >
              Light
            </Button>
          </div>
        </CardContent>
      </Card>

      {s && (
        <>
          <div className="grid gap-6 lg:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle>General & Locations</CardTitle>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <label className="block space-y-1">
                  <span className="text-muted-foreground">Default Projects Directory</span>
                  <input
                    value={s.default_projects_dir}
                    onChange={(e) => setDraft({ ...s, default_projects_dir: e.target.value })}
                    className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 font-mono"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="text-muted-foreground">AI Model Storage Directory</span>
                  <input
                    value={s.model_storage_dir}
                    onChange={(e) => setDraft({ ...s, model_storage_dir: e.target.value })}
                    className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 font-mono"
                  />
                </label>
                <label className="block space-y-1">
                  <span className="text-muted-foreground">Temporary Working Directory</span>
                  <input
                    value={s.temp_storage_dir}
                    onChange={(e) => setDraft({ ...s, temp_storage_dir: e.target.value })}
                    className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5 font-mono"
                  />
                </label>
                <div className="flex flex-wrap gap-4 pt-1">
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={s.autosave_enabled}
                      onChange={(e) => setDraft({ ...s, autosave_enabled: e.target.checked })}
                    />
                    <span>Enable project autosave</span>
                  </label>
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={s.notifications_enabled}
                      onChange={(e) => setDraft({ ...s, notifications_enabled: e.target.checked })}
                    />
                    <span>Show non-blocking notifications</span>
                  </label>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle className="flex items-center gap-2">
                  <ShieldCheck className="h-4 w-4 text-primary" />
                  AI Defaults & Cloud Privacy
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="space-y-1">
                    <span className="text-muted-foreground">Preferred Khmer TTS</span>
                    <select
                      value={s.default_tts_provider}
                      onChange={(e) => setDraft({ ...s, default_tts_provider: e.target.value })}
                      className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5"
                    >
                      <option value="voxpocket-v6.3">VoxPocket v6.3 (Local Khmer)</option>
                      <option value="edge-neural-tts">Edge Neural TTS (Fallback)</option>
                    </select>
                  </label>
                  <label className="space-y-1">
                    <span className="text-muted-foreground">Default Translation Engine</span>
                    <select
                      value={s.default_translation_provider}
                      onChange={(e) => setDraft({ ...s, default_translation_provider: e.target.value })}
                      className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5"
                    >
                      <option value="gemini-translation">Gemini Cloud (context-aware)</option>
                      <option value="local-nmt-nllb200">Local NLLB-200 (100% offline)</option>
                    </select>
                  </label>
                  <label className="space-y-1">
                    <span className="text-muted-foreground">Inference Device Policy</span>
                    <select
                      value={s.device_preference}
                      onChange={(e) => setDraft({ ...s, device_preference: e.target.value })}
                      className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5"
                    >
                      <option value="auto">Auto (CUDA with CPU fallback)</option>
                      <option value="cuda">CUDA GPU Preferred</option>
                      <option value="cpu">CPU Only</option>
                    </select>
                  </label>
                  <label className="space-y-1">
                    <span className="text-muted-foreground">Performance Mode</span>
                    <select
                      value={s.performance_preset}
                      onChange={(e) => setDraft({ ...s, performance_preset: e.target.value })}
                      className="w-full rounded-md border border-border bg-surface-elevated px-2.5 py-1.5"
                    >
                      <option value="performance">Performance</option>
                      <option value="balanced">Balanced (4 GB VRAM safe)</option>
                      <option value="quality">Quality</option>
                      <option value="custom">Custom</option>
                    </select>
                  </label>
                </div>
                <label className="flex items-center gap-2 pt-1 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={s.require_cloud_consent}
                    onChange={(e) => setDraft({ ...s, require_cloud_consent: e.target.checked })}
                  />
                  <span>Require explicit user consent before sending dialogue to cloud APIs</span>
                </label>
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={s.prefer_hw_encoding}
                    onChange={(e) => setDraft({ ...s, prefer_hw_encoding: e.target.checked })}
                  />
                  <span>Prefer NVENC hardware video encoding with libx264 fallback</span>
                </label>
              </CardContent>
            </Card>
          </div>

          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <HardDrive className="h-4 w-4 text-primary" />
                Storage Usage & Safe Maintenance
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-4 text-xs">
              {storage && (
                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
                  {[
                    { label: "Projects", val: storage.projects },
                    { label: "AI Models", val: storage.models },
                    { label: "Voice Profiles", val: storage.voices },
                    { label: "Cache", val: storage.cache },
                    { label: "Temp", val: storage.temp },
                  ].map((b) => (
                    <div
                      key={b.label}
                      className="rounded-lg border border-border bg-surface-elevated/60 p-3 space-y-1"
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-medium">{b.label}</span>
                        <Badge tone="neutral">{b.val.file_count} files</Badge>
                      </div>
                      <div className="text-sm font-semibold text-foreground">
                        {formatSize(b.val.size_bytes)}
                      </div>
                      <div className="truncate font-mono text-[10px] text-muted-foreground" title={b.val.path}>
                        {b.val.path}
                      </div>
                    </div>
                  ))}
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2 pt-1">
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri || cleanupMutation.isPending}
                  onClick={() => setConfirmCleanupOpen(true)}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Clear Cache & Temp Only
                </Button>
                <Button size="sm" variant="secondary" disabled={!inTauri} onClick={handleBackupExport}>
                  <Save className="h-3.5 w-3.5" />
                  Backup Settings & Voices (JSON)
                </Button>
                <Button size="sm" variant="secondary" disabled={!inTauri} onClick={handleBackupImport}>
                  <ArchiveRestore className="h-3.5 w-3.5" />
                  Restore Settings & Voices
                </Button>
              </div>
            </CardContent>
          </Card>
        </>
      )}

      <ConfirmDialog
        open={confirmCleanupOpen}
        title="Clear Cache and Temporary Files?"
        description="Deletes disposable preview WAVs and temporary files in cache/temp folders. Your projects, imported videos, AI models, and saved voice profiles are never deleted."
        confirmLabel="Clear Cache & Temp"
        danger={false}
        busy={cleanupMutation.isPending}
        onCancel={() => setConfirmCleanupOpen(false)}
        onConfirm={async () => {
          await cleanupMutation.mutateAsync();
          setConfirmCleanupOpen(false);
        }}
      />
    </div>
  );
}
