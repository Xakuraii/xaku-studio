import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  SpeakerRecord,
  VoicePreset,
  VoiceProfileRecord,
} from "@xakustudio/shared";
import {
  BookMarked,
  Download,
  HeartHandshake,
  Mic,
  Play,
  Plus,
  RefreshCw,
  ShieldAlert,
  Sparkles,
  Trash2,
  Upload,
  UserPlus,
  Users,
  Volume2,
  Wand2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { PageHeader } from "@/components/ui/page-header";
import {
  analyzeProjectEmotions,
  assignSpeakerVoice,
  deletePronunciationEntry,
  deleteVoiceProfile,
  exportVoiceProfile,
  getSegmentAudioUrls,
  getTranscript,
  importVoiceProfile,
  inspectVoiceReference,
  isTauriRuntime,
  linkSpeakerToCharacter,
  listCharacters,
  listEmotionStyles,
  listProjects,
  listPronunciationEntries,
  listTtsVoices,
  listVoiceProfiles,
  prepareVoiceReference,
  previewTtsVoice,
  previewVoxpocketVoice,
  subscribeSchedulerEvents,
  suggestCharacterMatches,
  synthesizeProjectTts,
  synthesizeSegmentTts,
  updateSegmentEmotion,
  upsertCharacter,
  upsertPronunciationEntry,
  upsertVoiceProfile,
} from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

interface VoiceDraft {
  providerId: string;
  voiceId: string;
  speedRatio: number;
  pitchHzDelta: number;
  preferredStyle: string;
}

function parseVoiceDraft(
  sp: SpeakerRecord,
  voices: VoicePreset[],
  targetLang: string
): VoiceDraft {
  let speedRatio = 1.0;
  let pitchHzDelta = 0;
  let preferredStyle = "neutral";
  try {
    const parsed = JSON.parse(sp.voice_settings_json || "{}");
    if (typeof parsed.speed_ratio === "number") speedRatio = parsed.speed_ratio;
    if (typeof parsed.pitch_hz_delta === "number")
      pitchHzDelta = parsed.pitch_hz_delta;
    if (typeof parsed.preferred_style === "string")
      preferredStyle = parsed.preferred_style;
  } catch {
    // ignore malformed json
  }

  let defaultVoice = sp.voice_id ?? "";
  if (!defaultVoice && voices.length > 0) {
    const preferredGender =
      sp.voice_gender_est === "masculine" ? "masculine" : "feminine";
    defaultVoice =
      voices.find(
        (v) =>
          v.language === targetLang && v.gender_presentation === preferredGender
      )?.voice_id ??
      voices.find((v) => v.language === targetLang)?.voice_id ??
      voices[0].voice_id;
  }

  return {
    providerId: sp.voice_provider_id ?? "edge-neural-tts",
    voiceId: defaultVoice,
    speedRatio,
    pitchHzDelta,
    preferredStyle,
  };
}

export function CharactersVoicesView() {
  const inTauri = isTauriRuntime();
  const queryClient = useQueryClient();
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveProjectId = useAppStore((s) => s.setActiveProjectId);

  const [drafts, setDrafts] = useState<Record<string, VoiceDraft>>({});
  const [previewAudioUrl, setPreviewAudioUrl] = useState<string | null>(null);
  const [sampleText, setSampleText] = useState(
    "សួស្តី! នេះជាការសាកល្បងសំឡេងតួអង្គ។"
  );
  const [feedback, setFeedback] = useState<string | null>(null);
  const [cloneName, setCloneName] = useState("");
  const [cloneMode, setCloneMode] = useState<"voice_clone" | "voice_design">("voice_clone");
  const [refPath, setRefPath] = useState("");
  const [refTranscript, setRefTranscript] = useState("");
  const [trimStartSec, setTrimStartSec] = useState(0);
  const [trimEndSec, setTrimEndSec] = useState(8);
  const [authConfirmed, setAuthConfirmed] = useState(false);
  const [selectedStyle, setSelectedStyle] = useState("neutral");
  const [styleInstruction, setStyleInstruction] = useState("");
  const [cfgValue, setCfgValue] = useState(2.0);
  const [inferSteps, setInferSteps] = useState(10);
  const [seedVal, setSeedVal] = useState<string>("");
  const [refInspection, setRefInspection] = useState<Record<string, unknown> | null>(null);
  const [newCharName, setNewCharName] = useState("");
  const [newCharNotes, setNewCharNotes] = useState("");
  const [dictTerm, setDictTerm] = useState("");
  const [dictReplacement, setDictReplacement] = useState("");

  useEffect(() => {
    let unsub: (() => void) | undefined;
    subscribeSchedulerEvents(
      () => {
        if (activeProjectId) {
          queryClient.invalidateQueries({
            queryKey: ["transcript", activeProjectId],
          });
          queryClient.invalidateQueries({
            queryKey: ["tts-urls", activeProjectId],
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

  useEffect(() => {
    if (!activeProjectId && projectsQuery.data && projectsQuery.data.length > 0) {
      setActiveProjectId(projectsQuery.data[0].id);
    }
  }, [activeProjectId, projectsQuery.data, setActiveProjectId]);

  const voicesQuery = useQuery({
    queryKey: ["tts", "voices"],
    queryFn: listTtsVoices,
    enabled: inTauri,
  });

  const transcriptQuery = useQuery({
    queryKey: ["transcript", activeProjectId],
    queryFn: () => getTranscript(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
    refetchInterval: (q) => {
      const hasActive = q.state.data?.latest_run_tasks.some(
        (t) => t.status === "queued" || t.status === "running"
      );
      return hasActive ? 2_000 : false;
    },
  });

  const audioUrlsQuery = useQuery({
    queryKey: ["tts-urls", activeProjectId],
    queryFn: () => getSegmentAudioUrls(activeProjectId!),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const profilesQuery = useQuery({
    queryKey: ["voices", "profiles"],
    queryFn: listVoiceProfiles,
    enabled: inTauri,
  });

  const emotionStylesQuery = useQuery({
    queryKey: ["voices", "emotion-styles"],
    queryFn: listEmotionStyles,
    enabled: inTauri,
  });

  const charactersQuery = useQuery({
    queryKey: ["characters", "list"],
    queryFn: listCharacters,
    enabled: inTauri,
  });

  const matchSuggestionsQuery = useQuery({
    queryKey: ["characters", "matches", activeProjectId],
    queryFn: () => suggestCharacterMatches(activeProjectId!, 0.72),
    enabled: inTauri && Boolean(activeProjectId),
  });

  const dictQuery = useQuery({
    queryKey: ["pronunciation", activeProjectId],
    queryFn: () => listPronunciationEntries(activeProjectId ?? undefined),
    enabled: inTauri,
  });

  const projects = projectsQuery.data ?? [];
  const activeProject = projects.find((p) => p.id === activeProjectId);
  const targetLang = activeProject?.target_lang ?? "km";
  const voices = voicesQuery.data ?? [];
  const profiles = profilesQuery.data ?? [];
  const emotionStyles = emotionStylesQuery.data ?? [];
  const characters = charactersQuery.data ?? [];
  const matches = matchSuggestionsQuery.data ?? [];
  const dictEntries = dictQuery.data ?? [];
  const speakers = transcriptQuery.data?.speakers ?? [];
  const segments = transcriptQuery.data?.segments ?? [];
  const audioUrls = audioUrlsQuery.data ?? {};

  const assignMutation = useMutation({
    mutationFn: ({
      speakerId,
      draft,
    }: {
      speakerId: string;
      draft: VoiceDraft;
    }) =>
      assignSpeakerVoice({
        speakerId,
        voiceProviderId: draft.providerId,
        voiceId: draft.voiceId,
        voiceSettingsJson: JSON.stringify({
          speed_ratio: draft.speedRatio,
          pitch_hz_delta: draft.pitchHzDelta,
          preferred_style: draft.preferredStyle,
        }),
      }),
    onSuccess: () => {
      setFeedback("Character voice assignment saved.");
      queryClient.invalidateQueries({
        queryKey: ["transcript", activeProjectId],
      });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const previewMutation = useMutation({
    mutationFn: (draft: VoiceDraft) => {
      if (draft.providerId === "voxpocket-v6.3") {
        const prof = profiles.find((p) => p.id === draft.voiceId);
        return previewVoxpocketVoice({
          text: sampleText,
          language: targetLang,
          voiceId: draft.voiceId,
          referenceWavPath: prof?.reference_audio_path ?? undefined,
          referenceTranscript: prof?.reference_transcript || undefined,
          authorizationConfirmed: Boolean(prof?.authorization_confirmed),
          style: draft.preferredStyle || prof?.preferred_style || "neutral",
          pronunciationEntries: dictEntries.map((d) => ({
            term: d.term,
            replacement: d.replacement,
            enabled: d.enabled === 1,
          })),
        });
      }
      return previewTtsVoice({
        text: sampleText,
        voiceId: draft.voiceId,
        speedRatio: draft.speedRatio,
        pitchHzDelta: draft.pitchHzDelta,
      });
    },
    onSuccess: (res) => {
      setFeedback(null);
      setPreviewAudioUrl(res.preview_url);
    },
    onError: (err) => setFeedback(String(err)),
  });

  const voxPreviewMutation = useMutation({
    mutationFn: () =>
      previewVoxpocketVoice({
        text: sampleText,
        language: targetLang,
        referenceWavPath: cloneMode === "voice_clone" ? refPath || undefined : undefined,
        referenceTranscript: refTranscript || undefined,
        authorizationConfirmed: cloneMode === "voice_clone" ? authConfirmed : true,
        style: selectedStyle,
        styleInstruction: styleInstruction || undefined,
        cfgValue,
        inferenceTimesteps: inferSteps,
        seed: seedVal.trim() ? Number(seedVal) : undefined,
        pronunciationEntries: dictEntries.map((d) => ({
          term: d.term,
          replacement: d.replacement,
          enabled: d.enabled === 1,
        })),
      }),
    onSuccess: (res) => {
      setPreviewAudioUrl(res.preview_url);
      setFeedback("Generated VoxPocket v6.3 audition audio.");
    },
    onError: (err) => setFeedback(String(err)),
  });

  const saveProfileMutation = useMutation({
    mutationFn: () => {
      const now = new Date().toISOString();
      const record: VoiceProfileRecord = {
        id: `vp-${Date.now()}`,
        display_name: cloneName.trim() || "VoxPocket Voice",
        provider_id: "voxpocket-v6.3",
        voice_mode: cloneMode,
        reference_audio_path: cloneMode === "voice_clone" ? refPath || null : null,
        reference_transcript: refTranscript,
        language: targetLang,
        characteristics_json: JSON.stringify(refInspection ?? {}),
        preferred_style: selectedStyle,
        model_id: "voxpocket-v6.3",
        model_revision: "868806e0ef2b268511984b7b9b4b30d6aa39d49f",
        generation_settings_json: JSON.stringify({
          style_instruction: styleInstruction,
          cfg_value: cfgValue,
          inference_timesteps: inferSteps,
          seed: seedVal.trim() ? Number(seedVal) : null,
        }),
        authorization_note: "User confirmed authorized voice profile usage",
        authorization_confirmed: cloneMode === "voice_clone" && authConfirmed ? 1 : cloneMode === "voice_design" ? 1 : 0,
        preview_audio_path: null,
        duration_ms: typeof refInspection?.duration_sec === "number" ? Math.round((refInspection.duration_sec as number) * 1000) : null,
        quality_report_json: JSON.stringify(refInspection ?? {}),
        created_at: now,
        updated_at: now,
      };
      return upsertVoiceProfile(record);
    },
    onSuccess: (p) => {
      setCloneName("");
      setFeedback(`Saved reusable voice profile "${p.display_name}".`);
      queryClient.invalidateQueries({ queryKey: ["voices", "profiles"] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const createCharMutation = useMutation({
    mutationFn: () => {
      const now = new Date().toISOString();
      return upsertCharacter({
        id: `char-${Date.now()}`,
        name: newCharName.trim(),
        avatar_path: null,
        voice_profile_id: profiles[0]?.id ?? null,
        preferred_language: targetLang,
        speaking_style: selectedStyle,
        pronunciation_prefs_json: "{}",
        translation_prefs_json: "{}",
        embedding_json: null,
        notes: newCharNotes.trim(),
        created_at: now,
        updated_at: now,
      });
    },
    onSuccess: (c) => {
      setNewCharName("");
      setNewCharNotes("");
      setFeedback(`Created persistent character "${c.name}".`);
      queryClient.invalidateQueries({ queryKey: ["characters", "list"] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const analyzeEmotionsMutation = useMutation({
    mutationFn: () => analyzeProjectEmotions(activeProjectId!),
    onSuccess: () => {
      setFeedback("Queued automatic emotion detection for project segments.");
      queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const segEmotionMutation = useMutation({
    mutationFn: ({ id, emotion }: { id: string; emotion: string | null }) =>
      updateSegmentEmotion(id, emotion),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] }),
  });

  const addDictMutation = useMutation({
    mutationFn: () => {
      const now = new Date().toISOString();
      return upsertPronunciationEntry({
        id: `pron-${Date.now()}`,
        project_id: activeProjectId,
        language: targetLang,
        term: dictTerm.trim(),
        replacement: dictReplacement.trim(),
        phoneme_hint: "",
        notes: "",
        enabled: 1,
        created_at: now,
        updated_at: now,
      });
    },
    onSuccess: () => {
      setDictTerm("");
      setDictReplacement("");
      queryClient.invalidateQueries({ queryKey: ["pronunciation", activeProjectId] });
    },
  });

  async function handleBrowseRefAudio() {
    if (!inTauri) return;
    const picked = await open({
      multiple: false,
      title: "Select Reference Voice Recording (4-10s recommended)",
      filters: [{ name: "Audio", extensions: ["wav", "mp3", "flac", "m4a", "ogg"] }],
    });
    if (typeof picked !== "string") return;
    setRefPath(picked);
    try {
      const info = await inspectVoiceReference(picked);
      setRefInspection(info);
    } catch (err) {
      setFeedback(String(err));
    }
  }

  async function handlePrepareTrimmedRef() {
    if (!inTauri || !refPath) return;
    try {
      const res = await prepareVoiceReference({
        sourcePath: refPath,
        trimStartSec,
        trimEndSec,
        targetName: cloneName.trim() || "voice_ref",
      });
      if (typeof res.output_path === "string") {
        setRefPath(res.output_path);
        const info = await inspectVoiceReference(res.output_path);
        setRefInspection(info);
        setFeedback(`Trimmed & normalized reference saved: ${res.output_path}`);
      }
    } catch (err) {
      setFeedback(String(err));
    }
  }

  const synthAllMutation = useMutation({
    mutationFn: () => synthesizeProjectTts(activeProjectId!),
    onSuccess: () => {
      setFeedback("Queued batch Khmer speech generation.");
      queryClient.invalidateQueries({
        queryKey: ["transcript", activeProjectId],
      });
    },
    onError: (err) => setFeedback(String(err)),
  });

  const synthLineMutation = useMutation({
    mutationFn: synthesizeSegmentTts,
    onSuccess: () => {
      setFeedback(null);
      queryClient.invalidateQueries({
        queryKey: ["transcript", activeProjectId],
      });
      queryClient.invalidateQueries({
        queryKey: ["tts-urls", activeProjectId],
      });
    },
    onError: (err) => setFeedback(String(err)),
  });

  function getDraft(sp: SpeakerRecord): VoiceDraft {
    return drafts[sp.id] ?? parseVoiceDraft(sp, voices, targetLang);
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Characters & Voices"
        description="Assign distinct Khmer neural voices to characters, audition speaking speed & pitch, and synthesize dialogue per character or line."
        actions={
          <>
            <select
              aria-label="Active project"
              value={activeProjectId ?? ""}
              onChange={(e) => setActiveProjectId(e.target.value || null)}
              className="rounded-lg border border-border bg-surface-elevated px-2.5 py-1.5 text-xs text-foreground"
            >
              {projects.length === 0 ? (
                <option value="">No projects</option>
              ) : (
                projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.source_lang} → {p.target_lang})
                  </option>
                ))
              )}
            </select>

            <Button
              size="sm"
              disabled={
                !inTauri ||
                !activeProjectId ||
                segments.length === 0 ||
                synthAllMutation.isPending
              }
              onClick={() => synthAllMutation.mutate()}
            >
              <Wand2 className="h-3.5 w-3.5" />
              Generate All Dialogue
            </Button>
          </>
        }
      />

      {feedback && (
        <Card className="border-primary/40 bg-primary/5">
          <CardContent className="pt-4 text-xs text-foreground">
            {feedback}
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader className="flex-row flex-wrap items-center justify-between gap-3">
          <CardTitle className="flex items-center gap-2">
            <Volume2 className="h-4 w-4 text-primary" />
            Voice Audition Sample
          </CardTitle>
          {previewAudioUrl && (
            <audio key={previewAudioUrl} src={previewAudioUrl} controls autoPlay className="h-8" />
          )}
        </CardHeader>
        <CardContent className="text-xs">
          <input
            type="text"
            value={sampleText}
            onChange={(e) => setSampleText(e.target.value)}
            className="w-full rounded border border-border bg-surface-elevated px-2.5 py-1.5 text-sm"
            placeholder="Enter sample Khmer or English phrase to preview character voices"
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Users className="h-4 w-4 text-primary" />
            Character Voice Profiles ({speakers.length})
          </CardTitle>
        </CardHeader>
        <CardContent className="grid gap-4 md:grid-cols-2">
          {speakers.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No speakers found for this project. Run transcription + diarization
              or add speakers under <strong>Auto-Dubbing</strong>.
            </p>
          ) : (
            speakers.map((sp) => {
              const draft = getDraft(sp);
              return (
                <div
                  key={sp.id}
                  className="space-y-3 rounded-md border border-border bg-surface-elevated/40 p-3 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <div className="text-sm font-semibold">
                        {sp.display_name}
                      </div>
                      <div className="text-[11px] text-muted-foreground">
                        Presentation: {sp.voice_gender_est}
                        {sp.pitch_hz_avg != null
                          ? ` · ${sp.pitch_hz_avg.toFixed(0)} Hz`
                          : ""}
                      </div>
                    </div>
                    <Badge tone={sp.voice_id ? "success" : "warning"}>
                      {sp.voice_id ?? "Unassigned"}
                    </Badge>
                  </div>

                  <div className="grid grid-cols-2 gap-2">
                    <div className="space-y-1">
                      <label className="text-muted-foreground">TTS Provider</label>
                      <select
                        value={draft.providerId}
                        onChange={(e) => {
                          const nextProv = e.target.value;
                          const nextId =
                            nextProv === "voxpocket-v6.3"
                              ? profiles[0]?.id ?? "voxpocket-default"
                              : voices[0]?.voice_id ?? "";
                          setDrafts((prev) => ({
                            ...prev,
                            [sp.id]: { ...draft, providerId: nextProv, voiceId: nextId },
                          }));
                        }}
                        className="w-full rounded border border-border bg-surface px-2 py-1.5"
                      >
                        <option value="voxpocket-v6.3">VoxPocket v6.3 (Local Khmer)</option>
                        <option value="edge-neural-tts">Edge Neural TTS</option>
                      </select>
                    </div>
                    <div className="space-y-1">
                      <label className="text-muted-foreground">Target Voice / Profile</label>
                      <select
                        value={draft.voiceId}
                        onChange={(e) =>
                          setDrafts((prev) => ({
                            ...prev,
                            [sp.id]: { ...draft, voiceId: e.target.value },
                          }))
                        }
                        className="w-full rounded border border-border bg-surface px-2 py-1.5"
                      >
                        {draft.providerId === "voxpocket-v6.3" ? (
                          <>
                            <option value="voxpocket-default">VoxPocket Default Khmer</option>
                            {profiles.map((p) => (
                              <option key={p.id} value={p.id}>
                                {p.display_name} ({p.voice_mode})
                              </option>
                            ))}
                          </>
                        ) : (
                          voices.map((v) => (
                            <option key={v.voice_id} value={v.voice_id}>
                              {v.display_name} ({v.language})
                            </option>
                          ))
                        )}
                      </select>
                    </div>
                  </div>

                  <div className="grid grid-cols-2 gap-2">
                    <div className="space-y-1">
                      <label className="text-muted-foreground">Emotion / Style</label>
                      <select
                        value={draft.preferredStyle}
                        onChange={(e) =>
                          setDrafts((prev) => ({
                            ...prev,
                            [sp.id]: { ...draft, preferredStyle: e.target.value },
                          }))
                        }
                        className="w-full rounded border border-border bg-surface px-2 py-1.5"
                      >
                        {(emotionStyles.length > 0
                          ? emotionStyles
                          : [{ id: "neutral", label: "Neutral", description: "" }]
                        ).map((st) => (
                          <option key={st.id} value={st.id}>
                            {st.label}
                          </option>
                        ))}
                      </select>
                    </div>
                    <div className="space-y-1">
                      <label className="text-muted-foreground">Persistent Character</label>
                      <select
                        value={sp.character_id ?? ""}
                        onChange={(e) =>
                          linkSpeakerToCharacter(sp.id, e.target.value || null).then(() =>
                            queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] })
                          )
                        }
                        className="w-full rounded border border-border bg-surface px-2 py-1.5"
                      >
                        <option value="">None linked</option>
                        {characters.map((c) => (
                          <option key={c.character.id} value={c.character.id}>
                            {c.character.name}
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>

                  <div className="grid grid-cols-2 gap-3">
                    <div>
                      <div className="flex justify-between text-muted-foreground">
                        <span>Speed</span>
                        <span className="font-mono">
                          {draft.speedRatio.toFixed(2)}x
                        </span>
                      </div>
                      <input
                        type="range"
                        min={0.75}
                        max={1.4}
                        step={0.05}
                        value={draft.speedRatio}
                        onChange={(e) =>
                          setDrafts((prev) => ({
                            ...prev,
                            [sp.id]: {
                              ...draft,
                              speedRatio: parseFloat(e.target.value),
                            },
                          }))
                        }
                        className="w-full accent-primary"
                      />
                    </div>

                    <div>
                      <div className="flex justify-between text-muted-foreground">
                        <span>Pitch</span>
                        <span className="font-mono">
                          {draft.pitchHzDelta >= 0 ? "+" : ""}
                          {draft.pitchHzDelta} Hz
                        </span>
                      </div>
                      <input
                        type="range"
                        min={-25}
                        max={25}
                        step={1}
                        value={draft.pitchHzDelta}
                        onChange={(e) =>
                          setDrafts((prev) => ({
                            ...prev,
                            [sp.id]: {
                              ...draft,
                              pitchHzDelta: parseInt(e.target.value, 10),
                            },
                          }))
                        }
                        className="w-full accent-primary"
                      />
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    <Button
                      size="sm"
                      disabled={!inTauri || !draft.voiceId || assignMutation.isPending}
                      onClick={() =>
                        assignMutation.mutate({ speakerId: sp.id, draft })
                      }
                    >
                      Save Voice
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={
                        !inTauri ||
                        !draft.voiceId ||
                        !sampleText.trim() ||
                        previewMutation.isPending
                      }
                      onClick={() => previewMutation.mutate(draft)}
                    >
                      <Play className="h-3 w-3" />
                      Preview Voice
                    </Button>
                  </div>
                </div>
              );
            })
          )}
        </CardContent>
      </Card>

      {/* VoxPocket v6.3 Voice Cloning, Voice Design & Reusable Profiles */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Mic className="h-4 w-4 text-primary" />
              VoxPocket v6.3 Voice Cloning &amp; Design
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-2">
              <input
                type="text"
                value={cloneName}
                onChange={(e) => setCloneName(e.target.value)}
                placeholder="Profile display name (e.g. Lin Mei)"
                className="rounded border border-border bg-surface-elevated px-2.5 py-1.5"
              />
              <select
                value={cloneMode}
                onChange={(e) =>
                  setCloneMode(e.target.value as "voice_clone" | "voice_design")
                }
                className="rounded border border-border bg-surface-elevated px-2 py-1.5"
              >
                <option value="voice_clone">Reference Voice Cloning</option>
                <option value="voice_design">Natural-Language Voice Design</option>
              </select>
            </div>

            {cloneMode === "voice_clone" ? (
              <div className="space-y-2 rounded border border-border bg-surface-elevated/40 p-2.5">
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={refPath}
                    onChange={(e) => setRefPath(e.target.value)}
                    placeholder="Authorized reference audio WAV/MP3 (4-10s recommended)"
                    className="min-w-0 flex-1 rounded border border-border bg-surface px-2 py-1 font-mono text-[11px]"
                  />
                  <Button size="sm" variant="secondary" onClick={handleBrowseRefAudio}>
                    <Upload className="h-3.5 w-3.5" />
                    Browse
                  </Button>
                </div>
                <div className="grid grid-cols-3 gap-2">
                  <input
                    type="number"
                    min={0}
                    step={0.5}
                    value={trimStartSec}
                    onChange={(e) => setTrimStartSec(Number(e.target.value))}
                    placeholder="Start (s)"
                    className="rounded border border-border bg-surface px-2 py-1"
                  />
                  <input
                    type="number"
                    min={1}
                    step={0.5}
                    value={trimEndSec}
                    onChange={(e) => setTrimEndSec(Number(e.target.value))}
                    placeholder="End (s)"
                    className="rounded border border-border bg-surface px-2 py-1"
                  />
                  <Button size="sm" variant="secondary" disabled={!refPath} onClick={handlePrepareTrimmedRef}>
                    Trim &amp; Inspect
                  </Button>
                </div>
                <input
                  type="text"
                  value={refTranscript}
                  onChange={(e) => setRefTranscript(e.target.value)}
                  placeholder="Optional reference transcript (not mandatory for patched VoxCPM)"
                  className="w-full rounded border border-border bg-surface px-2 py-1"
                />
                {refInspection && (
                  <div className="rounded bg-surface px-2 py-1 font-mono text-[11px] text-muted-foreground">
                    Inspection: {JSON.stringify(refInspection)}
                  </div>
                )}
                <label className="flex items-start gap-2 text-[11px] text-amber-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={authConfirmed}
                    onChange={(e) => setAuthConfirmed(e.target.checked)}
                    className="mt-0.5 accent-primary"
                  />
                  <span>
                    <ShieldAlert className="mr-1 inline h-3 w-3" />
                    I confirm I have explicit authorization to clone this voice for lawful creative dubbing.
                  </span>
                </label>
              </div>
            ) : (
              <textarea
                rows={2}
                value={styleInstruction}
                onChange={(e) => setStyleInstruction(e.target.value)}
                placeholder="Describe target voice characteristics (e.g. warm gentle female narrator, calm pace)"
                className="w-full rounded border border-border bg-surface-elevated px-2.5 py-1.5"
              />
            )}

            <div className="grid grid-cols-4 gap-2">
              <select
                value={selectedStyle}
                onChange={(e) => setSelectedStyle(e.target.value)}
                className="rounded border border-border bg-surface-elevated px-2 py-1"
              >
                {(emotionStyles.length > 0
                  ? emotionStyles
                  : [{ id: "neutral", label: "Neutral", description: "" }]
                ).map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.label}
                  </option>
                ))}
              </select>
              <input
                type="number"
                step={0.1}
                min={1}
                max={4}
                value={cfgValue}
                onChange={(e) => setCfgValue(Number(e.target.value))}
                title="CFG scale"
                className="rounded border border-border bg-surface-elevated px-2 py-1"
              />
              <input
                type="number"
                min={4}
                max={30}
                value={inferSteps}
                onChange={(e) => setInferSteps(Number(e.target.value))}
                title="Inference steps"
                className="rounded border border-border bg-surface-elevated px-2 py-1"
              />
              <input
                type="text"
                value={seedVal}
                onChange={(e) => setSeedVal(e.target.value)}
                placeholder="Seed (opt)"
                className="rounded border border-border bg-surface-elevated px-2 py-1"
              />
            </div>

            <div className="flex flex-wrap gap-2">
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || voxPreviewMutation.isPending}
                onClick={() => voxPreviewMutation.mutate()}
              >
                <Play className="h-3.5 w-3.5" />
                Audition VoxPocket
              </Button>
              <Button
                size="sm"
                disabled={
                  !inTauri ||
                  saveProfileMutation.isPending ||
                  (cloneMode === "voice_clone" && (!refPath || !authConfirmed))
                }
                onClick={() => saveProfileMutation.mutate()}
              >
                Save Voice Profile
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={async () => {
                  const picked = await open({
                    multiple: false,
                    filters: [{ name: "Voice Profile JSON", extensions: ["json"] }],
                  });
                  if (typeof picked === "string") {
                    await importVoiceProfile(picked);
                    queryClient.invalidateQueries({ queryKey: ["voices", "profiles"] });
                  }
                }}
              >
                <Upload className="h-3.5 w-3.5" />
                Import
              </Button>
            </div>

            {profiles.length > 0 && (
              <div className="max-h-40 space-y-1.5 overflow-y-auto pt-1">
                {profiles.map((p) => (
                  <div
                    key={p.id}
                    className="flex items-center justify-between gap-2 rounded border border-border bg-surface px-2.5 py-1.5"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-medium">{p.display_name}</div>
                      <div className="text-[10px] text-muted-foreground">
                        {p.voice_mode} · {p.preferred_style}
                      </div>
                    </div>
                    <div className="flex items-center gap-1">
                      <Button
                        size="icon"
                        variant="ghost"
                        title="Export profile JSON"
                        onClick={async () => {
                          const dest = await save({
                            defaultPath: `${p.display_name}.xakuvoice.json`,
                            filters: [{ name: "JSON", extensions: ["json"] }],
                          });
                          if (dest) await exportVoiceProfile(p.id, dest);
                        }}
                      >
                        <Download className="h-3 w-3" />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        onClick={() =>
                          deleteVoiceProfile(p.id).then(() =>
                            queryClient.invalidateQueries({ queryKey: ["voices", "profiles"] })
                          )
                        }
                      >
                        <Trash2 className="h-3 w-3 text-red-400" />
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        <div className="space-y-4">
          <Card>
            <CardHeader className="flex-row items-center justify-between">
              <CardTitle className="flex items-center gap-2">
                <HeartHandshake className="h-4 w-4 text-primary" />
                Cross-Episode Characters ({characters.length})
              </CardTitle>
              <Button
                size="sm"
                variant="secondary"
                disabled={!inTauri || !activeProjectId || analyzeEmotionsMutation.isPending}
                onClick={() => analyzeEmotionsMutation.mutate()}
              >
                <Sparkles className="h-3.5 w-3.5" />
                Analyze Emotions
              </Button>
            </CardHeader>
            <CardContent className="space-y-2.5 text-xs">
              <div className="flex gap-2">
                <input
                  type="text"
                  value={newCharName}
                  onChange={(e) => setNewCharName(e.target.value)}
                  placeholder="Character name (shared across episodes)"
                  className="min-w-0 flex-1 rounded border border-border bg-surface-elevated px-2.5 py-1.5"
                />
                <input
                  type="text"
                  value={newCharNotes}
                  onChange={(e) => setNewCharNotes(e.target.value)}
                  placeholder="Role notes"
                  className="w-36 rounded border border-border bg-surface-elevated px-2 py-1.5"
                />
                <Button
                  size="sm"
                  disabled={!newCharName.trim() || createCharMutation.isPending}
                  onClick={() => createCharMutation.mutate()}
                >
                  <UserPlus className="h-3.5 w-3.5" />
                  Add
                </Button>
              </div>
              {matches.length > 0 && (
                <div className="space-y-1 rounded border border-primary/30 bg-primary/5 p-2">
                  <div className="font-medium">Suggested Character Matches (Manual Confirm):</div>
                  {matches.map((m) => (
                    <div key={`${m.speaker_id}-${m.character_id}`} className="flex items-center justify-between gap-2">
                      <span>
                        {m.speaker_name} → <strong>{m.character_name}</strong> ({Math.round(m.similarity * 100)}%)
                      </span>
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() =>
                          linkSpeakerToCharacter(m.speaker_id, m.character_id).then(() =>
                            queryClient.invalidateQueries({ queryKey: ["transcript", activeProjectId] })
                          )
                        }
                      >
                        Confirm Match
                      </Button>
                    </div>
                  ))}
                </div>
              )}
              <div className="max-h-28 space-y-1 overflow-y-auto">
                {characters.map((c) => (
                  <div key={c.character.id} className="flex items-center justify-between rounded border border-border bg-surface px-2 py-1">
                    <span>
                      <strong>{c.character.name}</strong> · {c.dialogue_count} lines
                    </span>
                    <Badge tone="neutral">{c.character.speaking_style}</Badge>
                  </div>
                ))}
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <BookMarked className="h-4 w-4 text-primary" />
                Khmer Pronunciation Dictionary ({dictEntries.length})
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-2 text-xs">
              <div className="flex gap-1.5">
                <input
                  type="text"
                  value={dictTerm}
                  onChange={(e) => setDictTerm(e.target.value)}
                  placeholder="Word / Abbreviation (e.g. CEO)"
                  className="w-36 rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <input
                  type="text"
                  value={dictReplacement}
                  onChange={(e) => setDictReplacement(e.target.value)}
                  placeholder="Spoken Khmer reading"
                  className="min-w-0 flex-1 rounded border border-border bg-surface-elevated px-2 py-1"
                />
                <Button
                  size="sm"
                  disabled={!dictTerm.trim() || !dictReplacement.trim()}
                  onClick={() => addDictMutation.mutate()}
                >
                  <Plus className="h-3.5 w-3.5" />
                  Add
                </Button>
              </div>
              <div className="max-h-28 space-y-1 overflow-y-auto">
                {dictEntries.map((d) => (
                  <div key={d.id} className="flex items-center justify-between rounded border border-border bg-surface px-2 py-1">
                    <span>{d.term} → {d.replacement}</span>
                    <Button
                      size="icon"
                      variant="ghost"
                      onClick={() =>
                        deletePronunciationEntry(d.id).then(() =>
                          queryClient.invalidateQueries({ queryKey: ["pronunciation", activeProjectId] })
                        )
                      }
                    >
                      <Trash2 className="h-3 w-3 text-red-400" />
                    </Button>
                  </div>
                ))}
              </div>
            </CardContent>
          </Card>
        </div>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Synthesized Dialogue Lines ({segments.length})</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2.5 text-xs">
          {segments.length === 0 ? (
            <p className="text-muted-foreground">
              No dialogue lines yet. Transcribe and translate lines first.
            </p>
          ) : (
            segments.map((seg) => {
              const targetDur = Math.max(1, seg.end_ms - seg.start_ms);
              const url = audioUrls[seg.id];
              const speaker = speakers.find((s) => s.id === seg.speaker_id);
              const ratio =
                seg.tts_duration_ms != null
                  ? seg.tts_duration_ms / targetDur
                  : null;
              return (
                <div
                  key={seg.id}
                  className="flex flex-col gap-2 rounded border border-border bg-surface-elevated/40 p-3 md:flex-row md:items-center md:justify-between"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-mono text-[11px] text-muted-foreground">
                        #{seg.segment_index + 1}
                      </span>
                      <Badge tone="neutral">
                        {speaker?.display_name ?? "Unassigned"}
                      </Badge>
                      {seg.tts_voice_id && (
                        <Badge tone="success">{seg.tts_voice_id}</Badge>
                      )}
                      {ratio != null && (
                        <Badge tone={ratio > 1.35 ? "warning" : "neutral"}>
                          TTS {(seg.tts_duration_ms! / 1000).toFixed(2)}s / Slot{" "}
                          {(targetDur / 1000).toFixed(2)}s
                        </Badge>
                      )}
                    </div>
                    <div className="text-sm text-foreground">
                      {seg.translated_text || (
                        <span className="italic text-muted-foreground">
                          Not translated yet
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    <select
                      aria-label={`Emotion for segment ${seg.segment_index + 1}`}
                      value={seg.emotion_override ?? seg.emotion_est ?? "neutral"}
                      onChange={(e) =>
                        segEmotionMutation.mutate({ id: seg.id, emotion: e.target.value })
                      }
                      className="rounded border border-border bg-surface px-2 py-1 text-[11px]"
                    >
                      <option value="unestimated">unestimated</option>
                      {(emotionStyles.length > 0
                        ? emotionStyles
                        : [{ id: "neutral", label: "Neutral", description: "" }]
                      ).map((st) => (
                        <option key={st.id} value={st.id}>
                          {st.label}
                        </option>
                      ))}
                    </select>
                    {url && <audio key={url} src={url} controls className="h-8" />}
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={
                        !inTauri ||
                        !seg.translated_text.trim() ||
                        !speaker?.voice_id ||
                        synthLineMutation.isPending
                      }
                      onClick={() => synthLineMutation.mutate(seg.id)}
                    >
                      <RefreshCw className="h-3 w-3" />
                      {url ? "Regenerate" : "Synthesize"}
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
