import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { SubtitleRecord, SubtitleStyleRecord } from "@xakustudio/shared";
import {
  Captions,
  Download,
  Plus,
  RefreshCw,
  Save,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import {
  deleteSubtitleCue,
  exportSubtitles,
  isTauriRuntime,
  listProjects,
  listSubtitles,
  listSubtitleStyles,
  syncSubtitlesFromSegments,
  upsertSubtitleCue,
  upsertSubtitleStyle,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

function msToClock(ms: number): string {
  const safe = Math.max(0, Math.round(ms));
  const m = Math.floor(safe / 60_000);
  const s = Math.floor((safe % 60_000) / 1_000);
  const rem = safe % 1_000;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}.${String(
    rem
  ).padStart(3, "0")}`;
}

export function SubtitleStudioView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveProjectId = useAppStore((s) => s.setActiveProjectId);

  const [aspectMode, setAspectMode] = useState<"16:9" | "9:16">("9:16");
  const [selectedCueId, setSelectedCueId] = useState<string | null>(null);
  const [exportPreview, setExportPreview] = useState<{
    format: string;
    filePath: string;
    content: string;
  } | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);

  const [styleDraft, setStyleDraft] = useState<SubtitleStyleRecord>({
    id: "default-khmer",
    project_id: null,
    name: "Khmer Drama Default",
    font_family: "Noto Sans Khmer",
    font_size: 24,
    font_weight: 600,
    text_color: "#FFFFFF",
    outline_color: "#000000",
    outline_width: 2.0,
    shadow_color: "#000000",
    shadow_depth: 1.0,
    bg_opacity: 0.45,
    alignment: 2,
    margin_v: 36,
    is_default: 1,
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
    if (stylesQuery.data && stylesQuery.data.length > 0) {
      setStyleDraft(stylesQuery.data[0]);
    }
  }, [stylesQuery.data]);

  const cues = useMemo(() => cuesQuery.data ?? [], [cuesQuery.data]);

  const [cueDrafts, setCueDrafts] = useState<Record<string, SubtitleRecord>>({});
  const selectedCue = cues.find((cue) => cue.id === selectedCueId) ?? cues[0];
  const previewText = selectedCue
    ? (cueDrafts[selectedCue.id] ?? selectedCue).text
    : "សួស្តី! នេះជាការសាកល្បងអក្សរខ្មែរ។";

  const syncCuesMutation = useMutation({
    mutationFn: () =>
      syncSubtitlesFromSegments({
        projectId: activeProjectId!,
        styleId: styleDraft.id,
        preferTranslated: true,
      }),
    onSuccess: (items) => {
      setFeedback(`Synced ${items.length} subtitle cues from dialogue segments.`);
      queryClient.invalidateQueries({
        queryKey: ["subtitles", "list", activeProjectId],
      });
      queryClient.invalidateQueries({
        queryKey: ["studio", "mix", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const saveStyleMutation = useMutation({
    mutationFn: () => upsertSubtitleStyle(styleDraft),
    onSuccess: () => {
      setFeedback(`Saved subtitle style "${styleDraft.name}".`);
      queryClient.invalidateQueries({
        queryKey: ["subtitles", "styles", activeProjectId],
      });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const saveCueMutation = useMutation({
    mutationFn: (cue: SubtitleRecord) =>
      upsertSubtitleCue({
        id: cue.id,
        projectId: cue.project_id,
        segmentId: cue.segment_id,
        startMs: cue.start_ms,
        endMs: cue.end_ms,
        text: cue.text,
        styleId: cue.style_id ?? styleDraft.id,
      }),
    onSuccess: async (saved, submitted) => {
      setFeedback("Saved subtitle cue.");
      const key = ["subtitles", "list", saved.project_id];
      queryClient.setQueryData<SubtitleRecord[]>(key, (list) =>
        list?.map((cue) => cue.id === saved.id ? saved : cue)
      );
      setCueDrafts((drafts) => {
        if (drafts[saved.id] !== submitted) return drafts;
        const next = { ...drafts };
        delete next[saved.id];
        return next;
      });
      await queryClient.invalidateQueries({ queryKey: key });
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  const addCueMutation = useMutation({
    mutationFn: () => {
      const lastEnd = cues.reduce((m, c) => Math.max(m, c.end_ms), 0);
      return upsertSubtitleCue({
        projectId: activeProjectId!,
        startMs: lastEnd,
        endMs: lastEnd + 2000,
        text: "បន្ថែមអក្សររត់ថ្មី...",
        styleId: styleDraft.id,
      });
    },
    onSuccess: (created) => {
      setSelectedCueId(created.id);
      queryClient.invalidateQueries({
        queryKey: ["subtitles", "list", activeProjectId],
      });
    },
  });

  const deleteCueMutation = useMutation({
    mutationFn: (id: string) => deleteSubtitleCue(activeProjectId!, id),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: ["subtitles", "list", activeProjectId],
      });
    },
  });

  const exportMutation = useMutation({
    mutationFn: (format: "srt" | "vtt" | "ass") =>
      exportSubtitles({
        projectId: activeProjectId!,
        format,
        styleId: styleDraft.id,
      }),
    onSuccess: (res) => {
      setExportPreview({
        format: res.format,
        filePath: res.file_path,
        content: res.content,
      });
      setFeedback(
        `Exported ${res.cue_count} cues to ${res.format.toUpperCase()}: ${res.file_path}`
      );
    },
    onError: (e: unknown) => {
      setFeedback(e instanceof Error ? e.message : String(e));
    },
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Subtitle Studio"
        description={
          <>
            Customize Khmer typography (
            <code className="font-mono text-xs text-foreground">
              Noto Sans Khmer
            </code>
            ), edit cue timing, and export SRT, WebVTT, and ASS files.
          </>
        }
        actions={
          <>
            <select
              aria-label="Subtitle Project"
              className="rounded-lg border border-border bg-surface-elevated px-2.5 py-1.5 text-xs text-foreground"
              value={activeProjectId ?? ""}
              onChange={(e) => setActiveProjectId(e.target.value || null)}
            >
              {projectsQuery.data?.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
              {(!projectsQuery.data || projectsQuery.data.length === 0) && (
                <option value="">No project selected</option>
              )}
            </select>

            <Button
              size="sm"
              variant="secondary"
              onClick={() => syncCuesMutation.mutate()}
              disabled={!inTauri || !activeProjectId || syncCuesMutation.isPending}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Sync Cues from Dialogue
            </Button>
          </>
        }
      />

      {feedback && (
        <div className="rounded-md border border-border bg-surface-elevated px-3 py-2 text-xs text-foreground">
          {feedback}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {/* Style Editor */}
        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <Captions className="h-4 w-4 text-primary" />
              Khmer Style Settings
            </CardTitle>
            <Button
              size="sm"
              onClick={() => saveStyleMutation.mutate()}
              disabled={!inTauri || saveStyleMutation.isPending}
            >
              <Save className="h-3.5 w-3.5" />
              Save Style
            </Button>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Font Family
                </label>
                <input
                  type="text"
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={styleDraft.font_family}
                  onChange={(e) =>
                    setStyleDraft((s) => ({ ...s, font_family: e.target.value }))
                  }
                />
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Alignment (ASS Numpad)
                </label>
                <select
                  className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-foreground"
                  value={styleDraft.alignment}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      alignment: Number(e.target.value),
                    }))
                  }
                >
                  <option value={2}>Bottom Center (2)</option>
                  <option value={5}>Middle Center (5)</option>
                  <option value={8}>Top Center (8)</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Font Size ({styleDraft.font_size}px)
                </label>
                <input
                  type="range"
                  min={14}
                  max={64}
                  value={styleDraft.font_size}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      font_size: Number(e.target.value),
                    }))
                  }
                  className="w-full accent-primary"
                />
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Outline ({styleDraft.outline_width.toFixed(1)}px)
                </label>
                <input
                  type="range"
                  min={0}
                  max={6}
                  step={0.5}
                  value={styleDraft.outline_width}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      outline_width: parseFloat(e.target.value),
                    }))
                  }
                  className="w-full accent-primary"
                />
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Bottom Margin ({styleDraft.margin_v}px)
                </label>
                <input
                  type="range"
                  min={8}
                  max={180}
                  step={4}
                  value={styleDraft.margin_v}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      margin_v: Number(e.target.value),
                    }))
                  }
                  className="w-full accent-primary"
                />
              </div>
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Text Color
                </label>
                <input
                  type="color"
                  className="h-8 w-full rounded border border-border bg-surface p-0.5 cursor-pointer"
                  value={styleDraft.text_color}
                  onChange={(e) =>
                    setStyleDraft((s) => ({ ...s, text_color: e.target.value }))
                  }
                />
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Outline Color
                </label>
                <input
                  type="color"
                  className="h-8 w-full rounded border border-border bg-surface p-0.5 cursor-pointer"
                  value={styleDraft.outline_color}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      outline_color: e.target.value,
                    }))
                  }
                />
              </div>
              <div>
                <label className="mb-1 block text-muted-foreground">
                  Box Opacity ({Math.round(styleDraft.bg_opacity * 100)}%)
                </label>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={styleDraft.bg_opacity}
                  onChange={(e) =>
                    setStyleDraft((s) => ({
                      ...s,
                      bg_opacity: parseFloat(e.target.value),
                    }))
                  }
                  className="w-full accent-primary"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-2">
              {(["srt", "vtt", "ass"] as const).map((fmt) => (
                <Button
                  key={fmt}
                  size="sm"
                  variant="secondary"
                  onClick={() => exportMutation.mutate(fmt)}
                  disabled={!inTauri || !activeProjectId || exportMutation.isPending}
                >
                  <Download className="h-3.5 w-3.5" />
                  Export {fmt.toUpperCase()}
                </Button>
              ))}
            </div>
          </CardContent>
        </Card>

        {/* Visual Frame Preview */}
        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-base">Khmer Subtitle Preview</CardTitle>
            <div className="flex items-center gap-1">
              {(["9:16", "16:9"] as const).map((ratio) => (
                <button
                  key={ratio}
                  type="button"
                  onClick={() => setAspectMode(ratio)}
                  className={`rounded px-2 py-0.5 text-xs cursor-pointer ${
                    aspectMode === ratio
                      ? "bg-primary text-primary-foreground"
                      : "border border-border bg-surface text-muted-foreground"
                  }`}
                >
                  {ratio}
                </button>
              ))}
            </div>
          </CardHeader>
          <CardContent className="flex flex-col items-center">
            <div
              className={`relative flex w-full items-center justify-center overflow-hidden rounded-lg border border-border bg-gradient-to-b from-slate-900 to-slate-950 ${
                aspectMode === "9:16" ? "max-w-[240px] aspect-[9/16]" : "aspect-video"
              }`}
            >
              <span className="text-[11px] uppercase tracking-widest text-slate-600">
                Drama Frame ({aspectMode})
              </span>
              <div
                className="absolute inset-x-3 flex justify-center text-center"
                style={{
                  bottom:
                    styleDraft.alignment >= 7
                      ? "auto"
                      : styleDraft.alignment === 5
                      ? "50%"
                      : `${Math.max(8, styleDraft.margin_v * 0.6)}px`,
                  top:
                    styleDraft.alignment >= 7
                      ? `${Math.max(8, styleDraft.margin_v * 0.6)}px`
                      : "auto",
                  transform:
                    styleDraft.alignment === 5 ? "translateY(50%)" : undefined,
                }}
              >
                <span
                  className="rounded px-2.5 py-1 leading-snug"
                  style={{
                    fontFamily: styleDraft.font_family,
                    fontSize: `${Math.max(12, styleDraft.font_size * 0.72)}px`,
                    fontWeight: styleDraft.font_weight,
                    color: styleDraft.text_color,
                    backgroundColor: `rgba(0, 0, 0, ${styleDraft.bg_opacity})`,
                    textShadow: `0 1px ${styleDraft.outline_width}px ${styleDraft.outline_color}`,
                  }}
                >
                  {previewText}
                </span>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Cue List Editor */}
      <Card>
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <CardTitle className="text-base">
            Subtitle Cues ({cues.length})
          </CardTitle>
          <Button
            size="sm"
            variant="secondary"
            onClick={() => addCueMutation.mutate()}
            disabled={!inTauri || !activeProjectId || addCueMutation.isPending}
          >
            <Plus className="h-3.5 w-3.5" />
            Add Cue
          </Button>
        </CardHeader>
        <CardContent className="space-y-2">
          {cues.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No cues yet. Click &ldquo;Sync Cues from Dialogue&rdquo; to
              generate Khmer cues from your translated segments.
            </p>
          ) : (
            <div className="space-y-2">
              {cues.map((cue, idx) => {
                const draft = cueDrafts[cue.id] ?? cue;
                const durSec = Math.max(0.1, (draft.end_ms - draft.start_ms) / 1000);
                const cps = draft.text.trim().length / durSec;
                return (
                  <div
                    key={cue.id}
                    onClick={() => setSelectedCueId(cue.id)}
                    onFocus={() => setSelectedCueId(cue.id)}
                    className={`grid grid-cols-1 gap-2 rounded-md border p-2.5 text-xs md:grid-cols-12 items-center ${
                      selectedCue?.id === cue.id
                        ? "border-primary bg-primary/5"
                        : "border-border bg-surface"
                    }`}
                  >
                    <div className="md:col-span-2 flex items-center gap-2 font-mono text-muted-foreground">
                      <span>#{idx + 1}</span>
                      <span>{msToClock(draft.start_ms)}</span>
                    </div>
                    <div className="md:col-span-2 flex items-center gap-1">
                      <input
                        type="number"
                        aria-label={`Cue ${idx + 1} start`}
                        className="w-20 rounded border border-border bg-background px-1.5 py-1 font-mono"
                        value={draft.start_ms}
                        onChange={(e) =>
                          setCueDrafts((m) => ({
                            ...m,
                            [cue.id]: {
                              ...draft,
                              start_ms: Math.max(0, Number(e.target.value)),
                            },
                          }))
                        }
                      />
                      <input
                        type="number"
                        aria-label={`Cue ${idx + 1} end`}
                        className="w-20 rounded border border-border bg-background px-1.5 py-1 font-mono"
                        value={draft.end_ms}
                        onChange={(e) =>
                          setCueDrafts((m) => ({
                            ...m,
                            [cue.id]: {
                              ...draft,
                              end_ms: Math.max(
                                draft.start_ms + 100,
                                Number(e.target.value)
                              ),
                            },
                          }))
                        }
                      />
                    </div>
                    <div className="md:col-span-6">
                      <input
                        type="text"
                        className="w-full rounded border border-border bg-background px-2.5 py-1 text-sm text-foreground"
                        aria-label={`Cue ${idx + 1} text`}
                        value={draft.text}
                        onChange={(e) =>
                          setCueDrafts((m) => ({
                            ...m,
                            [cue.id]: { ...draft, text: e.target.value },
                          }))
                        }
                      />
                    </div>
                    <div className="md:col-span-2 flex items-center justify-end gap-1.5">
                      <Badge tone={cps > 22 ? "warning" : "neutral"}>
                        {cps.toFixed(0)} c/s
                      </Badge>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label="Save cue"
                        disabled={saveCueMutation.isPending || !cueDrafts[cue.id]}
                        onClick={(e) => {
                          e.stopPropagation();
                          saveCueMutation.mutate(draft);
                        }}
                      >
                        <Save className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label="Delete cue"
                        onClick={(e) => {
                          e.stopPropagation();
                          deleteCueMutation.mutate(cue.id);
                        }}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-destructive" />
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </CardContent>
      </Card>

      {exportPreview && (
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">
              Exported {exportPreview.format.toUpperCase()} —{" "}
              <span className="font-mono text-xs text-muted-foreground">
                {exportPreview.filePath}
              </span>
            </CardTitle>
          </CardHeader>
          <CardContent>
            <pre className="max-h-52 overflow-auto rounded border border-border bg-background p-3 font-mono text-xs text-muted-foreground">
              {exportPreview.content}
            </pre>
          </CardContent>
        </Card>
      )}
    </div>
  );
}
