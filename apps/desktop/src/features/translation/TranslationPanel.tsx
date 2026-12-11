import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { DialogueSegmentRecord, SpeakerRecord } from "@xakustudio/shared";
import {
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  Database,
  History,
  Languages,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { VirtualList } from "@/components/ui/VirtualList";
import {
  approveSegmentTranslation,
  deleteGlossaryEntry,
  isTauriRuntime,
  listGlossary,
  listProvidersStatus,
  listTranslationHistory,
  lookupTranslationMemory,
  startTranslationWithOptions,
  updateSegmentTranslation,
  upsertGlossaryEntry,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

interface TranslationPanelProps {
  projectId: string | null;
  segments: DialogueSegmentRecord[];
  speakers: SpeakerRecord[];
  isRunning: boolean;
}

export function TranslationPanel({
  projectId,
  segments,
  speakers,
  isRunning,
}: TranslationPanelProps) {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const setActiveSection = useAppStore((s) => s.setActiveSection);

  const [sceneContext, setSceneContext] = useState("");
  const [providerId, setProviderId] = useState("gemini");
  const [model, setModel] = useState("gemini-4-hydrogen");
  const [customInstructions, setCustomInstructions] = useState("");
  const [cloudConsent, setCloudConsent] = useState(true);
  const [sourceTerm, setSourceTerm] = useState("");
  const [targetTerm, setTargetTerm] = useState("");
  const [termNotes, setTermNotes] = useState("");
  const [draftTranslations, setDraftTranslations] = useState<
    Record<string, string>
  >({});
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [missingOnly, setMissingOnly] = useState(false);
  const [tmSearch, setTmSearch] = useState("");
  const [historySegId, setHistorySegId] = useState<string | null>(null);
  const visibleLines = useMemo(() => {
    const term = query.trim().normalize().toLowerCase();
    return segments.filter((line) =>
      (!missingOnly || !line.translated_text.trim()) &&
      (!term || [line.source_text, line.translated_text].some((text) =>
        text.normalize().toLowerCase().includes(term)))
    );
  }, [segments, query, missingOnly]);

  const providersQuery = useQuery({
    queryKey: ["providers", "catalog"],
    queryFn: listProvidersStatus,
    enabled: inTauri,
  });

  const glossaryQuery = useQuery({
    queryKey: ["glossary", projectId],
    queryFn: () => listGlossary(projectId ?? undefined),
    enabled: inTauri,
  });

  const tmQuery = useQuery({
    queryKey: ["translation", "tm", tmSearch],
    queryFn: () => lookupTranslationMemory("zh", "km", tmSearch || undefined),
    enabled: inTauri,
  });

  const historyQuery = useQuery({
    queryKey: ["translation", "history", historySegId],
    queryFn: () => listTranslationHistory(historySegId!),
    enabled: inTauri && Boolean(historySegId),
  });

  const translateMutation = useMutation({
    mutationFn: (segmentIds?: string[]) =>
      startTranslationWithOptions({
        projectId: projectId!,
        segmentIds,
        sceneContext,
        model: providerId === "local-nllb" ? "facebook/nllb-200-distilled-600M" : model,
        options: {
          provider_id: providerId,
          custom_instructions: customInstructions || undefined,
          cloud_consent: providerId === "gemini" ? cloudConsent : false,
        },
      }),
    onSuccess: () => {
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["transcript", projectId] });
      queryClient.invalidateQueries({ queryKey: ["translation", "tm"] });
    },
    onError: (err) => setErrorMsg(String(err)),
  });

  const approveMutation = useMutation({
    mutationFn: ({ id, approved }: { id: string; approved: boolean }) =>
      approveSegmentTranslation(id, approved),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["transcript", projectId] }),
    onError: (err) => setErrorMsg(String(err)),
  });

  const saveLineMutation = useMutation({
    mutationKey: ["translation", "save", projectId],
    mutationFn: ({ id, text }: { id: string; text: string }) =>
      updateSegmentTranslation(id, text),
    onSuccess: async (line, { id, text }) => {
      setErrorMsg(null);
      await queryClient.invalidateQueries({ queryKey: ["transcript", line.project_id] });
      setDraftTranslations((drafts) => {
        if (drafts[id] !== text) return drafts;
        const next = { ...drafts };
        delete next[id];
        return next;
      });
    },
    onError: (err) => setErrorMsg(String(err)),
  });

  const addGlossaryMutation = useMutation({
    mutationFn: () =>
      upsertGlossaryEntry({
        projectId,
        sourceTerm,
        targetTerm,
        notes: termNotes,
      }),
    onSuccess: () => {
      setSourceTerm("");
      setTargetTerm("");
      setTermNotes("");
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["glossary", projectId] });
    },
    onError: (err) => setErrorMsg(String(err)),
  });

  const deleteGlossaryMutation = useMutation({
    mutationFn: deleteGlossaryEntry,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["glossary", projectId] }),
  });

  const geminiProvider = providersQuery.data?.find(
    (p) => p.provider_id === "gemini-translation"
  );
  const geminiMissing = geminiProvider
    ? !geminiProvider.credential_configured
    : false;
  const speakerById = new Map(speakers.map((s) => [s.id, s.display_name]));
  const glossary = glossaryQuery.data ?? [];

  return (
    <div className="space-y-4">
      {geminiMissing && (
        <Card className="border-amber-500/40 bg-amber-500/5">
          <CardContent className="flex flex-wrap items-center justify-between gap-3 pt-4 text-xs text-amber-200">
            <div className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 shrink-0 text-amber-400" />
              <span>
                <strong>GEMINI_API_KEY</strong> is not configured. Add your
                Gemini key in Windows Credential Manager to run automated
                Chinese → Khmer translation, or edit lines manually below.
              </span>
            </div>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => setActiveSection("models")}
            >
              Configure GEMINI_API_KEY
            </Button>
          </CardContent>
        </Card>
      )}

      {errorMsg && (
        <Card className="border-red-500/40 bg-red-500/10">
          <CardContent className="pt-4 text-xs text-red-400">
            {errorMsg}
          </CardContent>
        </Card>
      )}

      <div className="grid gap-6 lg:grid-cols-12">
        <Card className="lg:col-span-4">
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <BookOpen className="h-4 w-4 text-primary" />
              Context & Glossary ({glossary.length})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            <div className="space-y-1.5">
              <label htmlFor="trans-provider" className="text-muted-foreground">
                Translation Provider
              </label>
              <select
                id="trans-provider"
                value={providerId}
                onChange={(e) => setProviderId(e.target.value)}
                className="w-full rounded border border-border bg-surface-elevated px-2 py-1.5"
              >
                <option value="gemini">Gemini Cloud (Context-Aware)</option>
                <option value="local-nllb">Local NLLB-200 (Offline)</option>
              </select>
            </div>

            {providerId === "gemini" && (
              <>
                <div className="space-y-1.5">
                  <label htmlFor="trans-model" className="text-muted-foreground">
                    Translation Model
                  </label>
                  <select
                    id="trans-model"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    className="w-full rounded border border-border bg-surface-elevated px-2 py-1.5"
                  >
                    <option value="gemini-4-hydrogen">Gemini 4 Hydrogen (Default)</option>
                    <option value="gemini-4-argon">Gemini 4 Argon</option>
                    <option value="gemini-3.5-flash-lite">Gemini 3.5 Flash-Lite</option>
                  </select>
                </div>
                <label className="flex items-center gap-2 text-[11px] text-muted-foreground cursor-pointer">
                  <input
                    type="checkbox"
                    checked={cloudConsent}
                    onChange={(e) => setCloudConsent(e.target.checked)}
                    className="accent-primary"
                  />
                  Consent to send dialogue lines &amp; scene notes to Gemini Cloud
                </label>
              </>
            )}

            <div className="space-y-1.5">
              <label htmlFor="custom-instr" className="text-muted-foreground">
                Custom Localization Rules
              </label>
              <input
                id="custom-instr"
                type="text"
                value={customInstructions}
                onChange={(e) => setCustomInstructions(e.target.value)}
                placeholder="e.g. Keep Khmer colloquial phrasing, short punchy lines"
                className="w-full rounded border border-border bg-surface-elevated px-2.5 py-1.5 text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <label htmlFor="scene-ctx" className="text-muted-foreground">
                Scene & Relationship Context
              </label>
              <textarea
                id="scene-ctx"
                rows={3}
                value={sceneContext}
                onChange={(e) => setSceneContext(e.target.value)}
                placeholder="e.g. Modern CEO drama; Speaker 1 is the younger sister speaking respectfully to her brother."
                className="w-full rounded border border-border bg-surface-elevated px-2.5 py-1.5 text-xs"
              />
            </div>

            <Button
              className="w-full"
              size="sm"
              disabled={
                !inTauri ||
                !projectId ||
                segments.length === 0 ||
                isRunning ||
                translateMutation.isPending ||
                (providerId === "gemini" && !cloudConsent)
              }
              onClick={() => translateMutation.mutate(undefined)}
            >
              <Languages className="h-3.5 w-3.5" />
              {isRunning ? "Translating..." : "Translate All Dialogue"}
            </Button>

            <div className="space-y-2 border-t border-border pt-3">
              <div className="font-medium text-foreground">
                Character & Term Glossary
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <input
                  type="text"
                  value={sourceTerm}
                  onChange={(e) => setSourceTerm(e.target.value)}
                  placeholder="Source (e.g. 总裁)"
                  className="rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <input
                  type="text"
                  value={targetTerm}
                  onChange={(e) => setTargetTerm(e.target.value)}
                  placeholder="Target (e.g. លោកប្រធាន)"
                  className="rounded border border-border bg-surface-elevated px-2 py-1"
                />
              </div>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={termNotes}
                  onChange={(e) => setTermNotes(e.target.value)}
                  placeholder="Notes (optional)"
                  className="min-w-0 flex-1 rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={
                    !inTauri ||
                    !sourceTerm.trim() ||
                    !targetTerm.trim() ||
                    addGlossaryMutation.isPending
                  }
                  onClick={() => addGlossaryMutation.mutate()}
                >
                  <Plus className="h-3.5 w-3.5" />
                  Add
                </Button>
              </div>

              <div className="max-h-56 space-y-1.5 overflow-y-auto pt-1">
                {glossary.map((g) => (
                  <div
                    key={g.id}
                    className="flex items-center justify-between gap-2 rounded border border-border bg-surface-elevated/40 px-2 py-1.5"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-medium">
                        {g.source_term} → {g.target_term}
                      </div>
                      {g.notes && (
                        <div className="truncate text-[10px] text-muted-foreground">
                          {g.notes}
                        </div>
                      )}
                    </div>
                    <Button
                      size="icon"
                      variant="ghost"
                      onClick={() => deleteGlossaryMutation.mutate(g.id)}
                    >
                      <Trash2 className="h-3 w-3 text-red-400" />
                    </Button>
                  </div>
                ))}
              </div>

              <div className="space-y-2 border-t border-border pt-3">
                <div className="flex items-center gap-1.5 font-medium text-foreground">
                  <Database className="h-3.5 w-3.5 text-primary" />
                  Translation Memory ({tmQuery.data?.length ?? 0})
                </div>
                <input
                  type="search"
                  value={tmSearch}
                  onChange={(e) => setTmSearch(e.target.value)}
                  placeholder="Search saved TM pairs..."
                  className="w-full rounded border border-border bg-surface-elevated px-2 py-1 text-xs"
                />
                <div className="max-h-40 space-y-1 overflow-y-auto">
                  {(tmQuery.data ?? []).slice(0, 12).map((tm) => (
                    <div
                      key={tm.id}
                      className="rounded border border-border bg-surface px-2 py-1 text-[11px]"
                    >
                      <div className="truncate font-medium">{tm.source_text}</div>
                      <div className="truncate text-primary">{tm.target_text}</div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card className="lg:col-span-8">
          <CardHeader>
            <CardTitle>Localized Dialogue ({segments.length} lines)</CardTitle>
            {segments.length > 0 && (
              <div className="mt-2 flex flex-wrap items-center gap-3 text-xs">
                <input type="search" aria-label="Search dialogue" placeholder="Search source or translation"
                  value={query} onChange={(event) => setQuery(event.target.value)}
                  className="min-w-0 flex-1 rounded-md border border-border bg-background px-3 py-2" />
                <label className="flex items-center gap-2">
                  <input type="checkbox" className="accent-primary" checked={missingOnly}
                    onChange={(event) => setMissingOnly(event.target.checked)} />
                  Missing translations
                </label>
              </div>
            )}
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            {segments.length === 0 ? (
              <div className="rounded-md border border-dashed border-border py-12 text-center text-muted-foreground">
                Transcribe dialogue first in the <strong>Transcript & Speakers</strong>{" "}
                tab before translating.
              </div>
            ) : visibleLines.length === 0 ? (
              <p role="status" className="p-3 text-muted-foreground">No dialogue matches these filters.</p>
            ) : (
              <VirtualList
                items={visibleLines}
                itemHeight={165}
                containerHeight={560}
                className="space-y-3"
                getKey={(seg) => seg.id}
                renderItem={(seg) => {
                  const draft = draftTranslations[seg.id] ?? seg.translated_text;
                  const speakerName = seg.speaker_id
                    ? speakerById.get(seg.speaker_id) ?? "Speaker"
                    : "Unassigned";
                  const effEmotion =
                    seg.emotion_override && seg.emotion_override.trim()
                      ? seg.emotion_override
                      : seg.emotion_est;
                  const isApproved = seg.translation_status === "approved";
                  const showingHistory = historySegId === seg.id;
                  return (
                    <div className="space-y-2 rounded-md border border-border bg-surface-elevated/40 p-3">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-mono text-[11px] text-muted-foreground">
                            #{seg.segment_index + 1}
                          </span>
                          <Badge tone="neutral">{speakerName}</Badge>
                          {effEmotion && effEmotion !== "unestimated" && (
                            <Badge tone="primary">{effEmotion}</Badge>
                          )}
                          <Badge
                            tone={
                              isApproved
                                ? "success"
                                : seg.translation_status === "edited"
                                  ? "primary"
                                  : seg.translation_status === "auto"
                                    ? "success"
                                    : "neutral"
                            }
                          >
                            {seg.translation_status}
                          </Badge>
                        </div>

                        <div className="flex items-center gap-1">
                          <Button
                            size="sm"
                            variant={isApproved ? "default" : "ghost"}
                            disabled={!inTauri || approveMutation.isPending}
                            onClick={() =>
                              approveMutation.mutate({
                                id: seg.id,
                                approved: !isApproved,
                              })
                            }
                          >
                            <CheckCircle2 className="h-3 w-3" />
                            {isApproved ? "Approved" : "Approve"}
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            disabled={!inTauri}
                            onClick={() =>
                              setHistorySegId(showingHistory ? null : seg.id)
                            }
                          >
                            <History className="h-3 w-3" />
                            History
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            disabled={!inTauri || isRunning || translateMutation.isPending}
                            onClick={() => translateMutation.mutate([seg.id])}
                          >
                            <RefreshCw className="h-3 w-3" />
                            Regenerate Line
                          </Button>
                        </div>
                      </div>

                      <div className="rounded bg-surface px-2.5 py-1.5 text-muted-foreground">
                        {seg.source_text}
                      </div>

                      <textarea
                        aria-label={`Translation for line ${seg.segment_index + 1}`}
                        disabled={isRunning}
                        rows={2}
                        value={draft}
                        placeholder="Enter or generate Khmer translation..."
                        onChange={(e) =>
                          setDraftTranslations((prev) => ({
                            ...prev,
                            [seg.id]: e.target.value,
                          }))
                        }
                        onBlur={() => {
                          if (draft !== seg.translated_text) {
                            saveLineMutation.mutate({ id: seg.id, text: draft });
                          }
                        }}
                        className="w-full rounded border border-border bg-surface px-2.5 py-1.5 text-sm text-foreground focus:border-primary focus:outline-none"
                      />

                      {showingHistory && (
                        <div className="space-y-1 rounded border border-border bg-surface p-2 text-[11px]">
                          <div className="font-medium text-muted-foreground">
                            Previous revisions
                          </div>
                          {(historyQuery.data ?? []).length === 0 ? (
                            <div className="text-muted-foreground">
                              No saved revisions for this segment yet.
                            </div>
                          ) : (
                            (historyQuery.data ?? []).map((h) => (
                              <div
                                key={h.id}
                                className="flex items-center justify-between gap-2 border-b border-border/50 pb-1 last:border-0"
                              >
                                <span className="truncate">{h.translated_text}</span>
                                <Button
                                  size="sm"
                                  variant="ghost"
                                  onClick={() => {
                                    setDraftTranslations((prev) => ({
                                      ...prev,
                                      [seg.id]: h.translated_text,
                                    }));
                                    saveLineMutation.mutate({
                                      id: seg.id,
                                      text: h.translated_text,
                                    });
                                  }}
                                >
                                  Use
                                </Button>
                              </div>
                            ))
                          )}
                        </div>
                      )}
                    </div>
                  );
                }}
              />
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
