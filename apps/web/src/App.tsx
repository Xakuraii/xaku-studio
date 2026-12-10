import { useState } from "react";
import {
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  FileAudio,
  Film,
  Layers,
  Menu,
  ShieldCheck,
  Terminal,
  X,
} from "lucide-react";
import { AnimatedThemeToggler } from "@/components/AnimatedThemeToggler";

const RELEASES_URL = "https://github.com/Xakuraii/xaku-studio/releases/latest";
const ALL_RELEASES_URL = "https://github.com/Xakuraii/xaku-studio/releases";
const GITHUB_URL = "https://github.com/Xakuraii/xaku-studio";

interface DemoSegment {
  id: number;
  zh: string;
  km: string;
  pct: number;
  timeLabel: string;
}

const DEMO_SEGMENTS: DemoSegment[] = [
  {
    id: 1,
    zh: "今晚必须离开这里，别回头。",
    km: "យប់នេះត្រូវតែចាកចេញពីទីនេះ កុំងាកក្រោយ។",
    pct: 14,
    timeLabel: "00:02.4",
  },
  {
    id: 2,
    zh: "我回来看见灯还亮着。",
    km: "ពេលខ្ញុំត្រឡប់មកវិញ ភ្លើងនៅតែបើកដដែល។",
    pct: 38,
    timeLabel: "00:06.8",
  },
  {
    id: 3,
    zh: "别担心，我已经安排好了。",
    km: "កុំបារម្ភអី ខ្ញុំបានរៀបចំរួចរាល់ហើយ។",
    pct: 64,
    timeLabel: "00:11.5",
  },
  {
    id: 4,
    zh: "这一次绝不能再错过。",
    km: "លើកនេះមិនអាចខកខានម្តងទៀតបានទេ។",
    pct: 86,
    timeLabel: "00:15.2",
  },
];

const BGM_WAVE = [
  24, 38, 32, 46, 52, 40, 34, 48, 56, 44, 30, 38, 45, 58, 49, 36, 42, 54, 46,
  33, 28, 41, 50, 44, 37, 45, 53, 39, 31, 40, 47, 36, 29, 35, 42, 30,
];

const DIALOGUE_WAVE = [
  8, 12, 74, 88, 92, 68, 82, 42, 10, 14, 78, 95, 84, 62, 18, 86, 90, 72, 12, 8,
  70, 88, 94, 76, 48, 14, 82, 96, 80, 58, 16, 72, 85, 64, 18, 10,
];

const WORKFLOW_STAGES = [
  {
    num: "01",
    title: "Transcribe & Diarize",
    summary: "Faster-Whisper STT + Silero VAD + pyannote speaker turns",
    detail:
      "Extracts 16 kHz mono WAV for AI inference and transcribes Mandarin/English dialogue with word-level timestamps. Clusters speakers via pyannote.audio and estimates fundamental pitch (Hz) for character voice matching.",
    specs: [
      "Model: faster-whisper (small / medium / large-v3-turbo)",
      "Compute: int8_float16 on CUDA with CPU fallback",
      "Editable transcript split, merge speakers & timestamp nudge",
    ],
  },
  {
    num: "02",
    title: "Glossary & Khmer TTS",
    summary: "Gemini drama translation + Edge Neural Khmer voices",
    detail:
      "Translates Chinese lines into spoken Khmer using scene context plus project and global glossaries for character names and honorifics, then synthesizes neural dialogue via km-KH-PisethNeural and km-KH-SreymomNeural.",
    specs: [
      "Glossary consistency for recurring cast & drama terminology",
      "Rate & pitch delta auditioning per character profile",
      "Dub saved translations with existing timing and speaker assignments",
    ],
  },
  {
    num: "03",
    title: "HDemucs BGM Stem",
    summary: "Separated music & SFX without source Mandarin bleed",
    detail:
      "Runs torchaudio HDEMUCS_HIGH_MUSDB_PLUS in 7-second overlap-add chunks within a 4 GB VRAM ceiling to split clean BGM/SFX from original vocals, then mixes dubbed Khmer dialogue with FFmpeg sidechaincompress ducking and EBU R128 loudnorm.",
    specs: [
      "Zero Python dependency conflict (torch 2.9.1+cu128 native)",
      "Clean BGM vs. Original Vocals monitor switching in Manual Studio",
      "Rubberband or FFmpeg atempo dialogue timing fit",
    ],
  },
  {
    num: "04",
    title: "FFmpeg Burn-in & QA",
    summary: "Khmer ASS subtitles, NVENC/x264 encode & automated checks",
    detail:
      "Renders final H.264 MP4 output with Noto Sans Khmer burned-in ASS captions, optional soft mov_text tracks, and bottom subtitle bar masking—then validates streams, duration sync, silence, and clipping via ffprobe and volumedetect.",
    specs: [
      "Hardware h264_nvenc acceleration or deterministic libx264",
      "Mandatory post-export QA gate before status marks completed",
      "Non-destructive project workspace preserving source media",
    ],
  },
];

const ARCHITECTURE_LAYERS = [
  {
    layer: "Rust Core (Tauri 2)",
    path: "apps/desktop/src-tauri",
    responsibility:
      "SQLite WAL persistence, resumable DAG task scheduler with 1 GPU-heavy concurrency slot default, FFmpeg supervision, HTTP Range media preview, and Windows Credential Manager secrets.",
  },
  {
    layer: "Python 3.12.10 AI Engine",
    path: "engine/python/src/xakustudio",
    responsibility:
      "Persistent NDJSON JSON-RPC 2.0 worker over stdin/stdout running Faster-Whisper, pyannote diarization, voice pitch analysis, HDemucs separation, Gemini translation, and Edge TTS.",
  },
  {
    layer: "FFmpeg & FFprobe Engine",
    path: "System / Sidecar Binary",
    responsibility:
      "Deterministic media stream inspection, 48 kHz WAV extraction, tempo time-alignment, sidechaincompress ducking, EBU R128 loudness normalization, and MP4 + ASS rendering.",
  },
  {
    layer: "React Workstation UI",
    path: "apps/desktop/src",
    responsibility:
      "Keyboard-friendly dark studio shell with Auto-Dubbing DAG runner, multi-track Manual Studio timeline, Character Voice Studio, Khmer Subtitle Editor, and Export QA inspector.",
  },
];

export function App() {
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [selectedSegId, setSelectedSegId] = useState<number>(2);
  const [activeStageIdx, setActiveStageIdx] = useState<number>(0);
  const [routingMode, setRoutingMode] = useState<"separated" | "original">(
    "separated"
  );

  const selectedSegment =
    DEMO_SEGMENTS.find((s) => s.id === selectedSegId) ?? DEMO_SEGMENTS[0];
  const activeStage = WORKFLOW_STAGES[activeStageIdx] ?? WORKFLOW_STAGES[0];

  const handleStageSelect = (idx: number) => {
    setActiveStageIdx(idx);
    const target = document.getElementById("workflow");
    if (target) {
      target.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  };

  return (
    <div className="min-h-screen bg-background text-foreground">
      {/* Top Navbar */}
      <header className="sticky top-0 z-40 border-b border-border bg-background/95">
        <div className="mx-auto flex h-16 max-w-7xl items-center justify-between gap-4 px-5 lg:px-8">
          <a
            href="#top"
            className="flex items-center gap-2.5 text-[15px] font-semibold tracking-tight text-foreground"
          >
            <img
              src="/XakuStudio.svg"
              alt="XakuStudio logo"
              className="h-9 w-9 shrink-0 rounded-[22.5%] object-contain"
            />
            <span>
              Xaku<span className="text-primary">Studio</span>
            </span>
          </a>

          <nav
            aria-label="Primary"
            className="hidden items-center gap-7 text-sm text-muted-foreground md:flex"
          >
            <a href="#workflow" className="transition-colors hover:text-foreground">
              Workflow
            </a>
            <a
              href="#audio-engine"
              className="transition-colors hover:text-foreground"
            >
              Audio Engine
            </a>
            <a
              href="#architecture"
              className="transition-colors hover:text-foreground"
            >
              Architecture
            </a>
            <a
              href="#system-specs"
              className="transition-colors hover:text-foreground"
            >
              System Specs
            </a>
          </nav>

          <div className="hidden items-center gap-3 md:flex">
            <a
              href={GITHUB_URL}
              target="_blank"
              rel="noreferrer noopener"
              className="px-1 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground"
            >
              GitHub
            </a>
            <AnimatedThemeToggler
              variant="circle"
              duration={420}
              aria-label="Toggle color theme"
              className="inline-flex h-9 w-9 items-center justify-center rounded-full border border-border bg-surface text-muted-foreground transition-colors hover:bg-surface-elevated hover:text-foreground cursor-pointer"
            />
            <a
              href="#download"
              className="inline-flex h-9 items-center gap-2 rounded-lg bg-primary px-4 text-sm font-medium text-primary-foreground shadow-xs transition-colors hover:bg-primary/90"
            >
              <Download className="h-4 w-4" />
              <span>Download for Windows</span>
            </a>
          </div>

          <div className="flex items-center gap-2 md:hidden">
            <AnimatedThemeToggler
              variant="circle"
              duration={420}
              aria-label="Toggle color theme"
              className="inline-flex h-9 w-9 items-center justify-center rounded-full border border-border bg-surface text-muted-foreground hover:text-foreground cursor-pointer"
            />
            <button
              type="button"
              aria-label={mobileMenuOpen ? "Close menu" : "Open menu"}
              onClick={() => setMobileMenuOpen((v) => !v)}
              className="inline-flex h-9 w-9 items-center justify-center rounded-lg border border-border bg-surface text-muted-foreground hover:text-foreground cursor-pointer"
            >
              {mobileMenuOpen ? (
                <X className="h-4 w-4" />
              ) : (
                <Menu className="h-4 w-4" />
              )}
            </button>
          </div>
        </div>

        {mobileMenuOpen && (
          <div className="border-t border-border bg-surface px-5 py-4 md:hidden">
            <div className="flex flex-col gap-3 text-sm">
              <a
                href="#workflow"
                onClick={() => setMobileMenuOpen(false)}
                className="text-muted-foreground hover:text-foreground"
              >
                Workflow
              </a>
              <a
                href="#audio-engine"
                onClick={() => setMobileMenuOpen(false)}
                className="text-muted-foreground hover:text-foreground"
              >
                Audio Engine
              </a>
              <a
                href="#architecture"
                onClick={() => setMobileMenuOpen(false)}
                className="text-muted-foreground hover:text-foreground"
              >
                Architecture
              </a>
              <a
                href="#system-specs"
                onClick={() => setMobileMenuOpen(false)}
                className="text-muted-foreground hover:text-foreground"
              >
                System Specs
              </a>
              <div className="mt-2 flex flex-col gap-2 border-t border-border pt-3">
                <a
                  href="#download"
                  onClick={() => setMobileMenuOpen(false)}
                  className="inline-flex h-10 items-center justify-center gap-2 rounded-lg bg-primary px-4 text-sm font-medium text-primary-foreground"
                >
                  <Download className="h-4 w-4" />
                  <span>Download for Windows</span>
                </a>
                <a
                  href={GITHUB_URL}
                  target="_blank"
                  rel="noreferrer noopener"
                  className="inline-flex h-10 items-center justify-center gap-2 rounded-lg border border-border bg-surface-elevated px-4 text-sm font-medium text-foreground"
                >
                  <span>View on GitHub</span>
                </a>
              </div>
            </div>
          </div>
        )}
      </header>

      {/* First Viewport Hero + Anchored 4-Step Rail */}
      <main id="top">
        <div className="lg:flex lg:min-h-[calc(100vh-4rem)] lg:flex-col lg:justify-between">
          <section className="mx-auto flex w-full max-w-7xl flex-1 items-center px-5 py-10 lg:px-8 lg:py-10">
            <div className="grid w-full grid-cols-1 items-center gap-10 lg:grid-cols-12 lg:gap-10">
              {/* Left Copy & Download Actions */}
              <div className="space-y-6 lg:col-span-6">
                <div className="font-mono text-xs uppercase tracking-[0.16em] text-muted-foreground">
                  WINDOWS 11 DESKTOP · LOCAL-FIRST
                </div>

                <h1 className="text-4xl font-bold leading-[1.08] tracking-[-0.03em] text-foreground sm:text-[42px] xl:text-[46px]">
                  Chinese Drama to Natural Khmer Dubbing.
                </h1>

              <p className="max-w-xl text-base leading-relaxed text-muted-foreground sm:text-lg">
                Offline Whisper STT, Gemini glossary translation, HDemucs BGM
                stem separation, and FFmpeg QA export.
              </p>

              <div className="flex flex-wrap items-center gap-3 pt-1">
                <a
                  href={RELEASES_URL}
                  target="_blank"
                  rel="noreferrer noopener"
                  className="inline-flex h-11 items-center gap-2.5 rounded-lg bg-primary px-5 text-sm font-semibold text-primary-foreground shadow-xs transition-colors hover:bg-primary/90"
                >
                  <Download className="h-4 w-4" />
                  <span>Download for Windows (x64)</span>
                </a>

                <a
                  href={GITHUB_URL}
                  target="_blank"
                  rel="noreferrer noopener"
                  className="inline-flex h-11 items-center gap-2 rounded-lg border border-border bg-surface px-5 text-sm font-semibold text-foreground transition-colors hover:bg-surface-elevated"
                >
                  <span>View on GitHub</span>
                  <ExternalLink className="h-3.5 w-3.5 text-muted-foreground" />
                </a>
              </div>

              <div className="font-mono text-xs text-muted-foreground tabular-nums">
                4 GB VRAM CUDA Ready · FFmpeg + Python 3.12
              </div>
            </div>

            {/* Right Interactive Workstation Preview */}
            <div className="lg:col-span-6">
              <div className="overflow-hidden rounded-xl border border-border bg-surface shadow-sm">
                {/* Window Header */}
                <div className="flex items-center justify-between border-b border-border bg-surface-elevated/70 px-4 py-2.5">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold tracking-tight text-foreground">
                      Subtitles &amp; Stem Bus
                    </span>
                    <span className="hidden font-mono text-[11px] text-muted-foreground sm:inline">
                      ep01_zh_km.xaku
                    </span>
                  </div>
                  <div className="inline-flex items-center gap-2 rounded-full border border-border bg-background px-2.5 py-0.5 text-[11px] font-medium text-foreground">
                    <span className="h-2 w-2 rounded-full bg-primary" />
                    <span>Auto-Dubbing: Ready</span>
                  </div>
                </div>

                {/* Interior Shell */}
                <div className="grid grid-cols-[44px_1fr]">
                  {/* Mini Icon Rail */}
                  <div className="flex flex-col items-center gap-3 border-r border-border bg-background/60 py-3 text-muted-foreground">
                    <span className="flex h-7 w-7 items-center justify-center rounded-md border border-primary/30 bg-primary/12 text-primary">
                      <FileAudio className="h-3.5 w-3.5" />
                    </span>
                    <span className="flex h-7 w-7 items-center justify-center rounded-md">
                      <Layers className="h-3.5 w-3.5" />
                    </span>
                    <span className="flex h-7 w-7 items-center justify-center rounded-md">
                      <Film className="h-3.5 w-3.5" />
                    </span>
                  </div>

                  {/* Interactive Dialogue Table + Multi-track Waveform */}
                  <div className="divide-y divide-border">
                    <div className="p-3">
                      <div className="mb-2 grid grid-cols-[24px_1fr_1fr] gap-2 px-2 text-[11px] font-medium text-muted-foreground">
                        <span>#</span>
                        <span>Chinese</span>
                        <span>Khmer</span>
                      </div>
                      <div className="divide-y divide-border/70">
                        {DEMO_SEGMENTS.map((seg) => {
                          const selected = seg.id === selectedSegment.id;
                          return (
                            <button
                              key={seg.id}
                              type="button"
                              onClick={() => setSelectedSegId(seg.id)}
                              className={`grid w-full grid-cols-[24px_1fr_1fr] items-center gap-2 rounded-md px-2 py-2 text-left text-xs transition-colors cursor-pointer ${
                                selected
                                  ? "bg-primary/12 text-foreground"
                                  : "text-muted-foreground hover:bg-surface-elevated/70 hover:text-foreground"
                              }`}
                            >
                              <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
                                {seg.id}
                              </span>
                              <span className="truncate">{seg.zh}</span>
                              <span className="truncate font-medium text-foreground">
                                {seg.km}
                              </span>
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    {/* Multi-Track Waveform Preview */}
                    <div className="relative space-y-2 bg-background/50 p-3">
                      <div className="flex items-center justify-between text-[11px] text-muted-foreground">
                        <span>Timeline Stems (click line above to scrub)</span>
                        <span className="font-mono tabular-nums text-foreground">
                          {selectedSegment.timeLabel}
                        </span>
                      </div>

                      <div className="relative space-y-1.5 rounded-lg border border-border bg-surface p-2">
                        {/* Interactive playhead indicator */}
                        <div
                          className="pointer-events-none absolute top-0 bottom-0 z-10 w-0.5 bg-primary transition-all duration-150"
                          style={{ left: `${selectedSegment.pct}%` }}
                        >
                          <div className="-ml-1 -mt-1 h-2.5 w-2.5 rounded-xs bg-primary" />
                        </div>

                        {/* Clean BGM Stem */}
                        <div className="grid grid-cols-[120px_1fr] items-center gap-2">
                          <span className="truncate px-1 text-[11px] text-muted-foreground">
                            Clean BGM Stem
                          </span>
                          <div className="flex h-8 items-center gap-0.5 rounded bg-background/70 px-1.5">
                            {BGM_WAVE.map((amp, i) => (
                              <div
                                key={i}
                                className="flex-1 rounded-xs bg-slate-400 dark:bg-slate-500/75"
                                style={{ height: `${amp}%` }}
                              />
                            ))}
                          </div>
                        </div>

                        {/* Khmer Dialogue Bus */}
                        <div className="grid grid-cols-[120px_1fr] items-center gap-2">
                          <span className="truncate px-1 text-[11px] font-medium text-foreground">
                            Khmer Dialogue Bus
                          </span>
                          <div className="flex h-9 items-center gap-0.5 rounded border border-primary/35 bg-primary/10 px-1.5">
                            {DIALOGUE_WAVE.map((amp, i) => (
                              <div
                                key={i}
                                className="flex-1 rounded-xs bg-primary"
                                style={{ height: `${amp}%` }}
                              />
                            ))}
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            </div>
          </section>

          {/* Bottom-Anchored 4-Step Workflow Rail */}
          <section className="border-y border-border bg-surface/65">
            <div className="mx-auto grid max-w-7xl grid-cols-1 divide-y divide-border sm:grid-cols-2 sm:divide-y-0 lg:grid-cols-4 lg:divide-x">
              {WORKFLOW_STAGES.map((stage, idx) => {
                const active = idx === activeStageIdx;
                return (
                  <button
                    key={stage.num}
                    type="button"
                    onClick={() => handleStageSelect(idx)}
                    className={`flex items-center gap-3 px-6 py-4 text-left transition-colors cursor-pointer ${
                      active
                        ? "bg-primary/10 text-foreground"
                        : "text-muted-foreground hover:bg-surface-elevated/60 hover:text-foreground"
                    }`}
                  >
                    <span
                      className={`font-mono text-sm font-semibold tabular-nums ${
                        active ? "text-primary" : "text-muted-foreground"
                      }`}
                    >
                      {stage.num}
                    </span>
                    <span className="text-sm font-medium text-foreground">
                      {stage.title}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
        </div>

        {/* Interactive Pipeline Stage Breakdown */}
        <section id="workflow" className="mx-auto max-w-7xl px-5 py-16 lg:px-8">
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
            <div className="space-y-3 lg:col-span-5">
              <div className="font-mono text-xs uppercase tracking-wider text-primary">
                RESUMABLE DAG WORKFLOW
              </div>
              <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl">
                End-to-end auto-dubbing or frame-level manual control.
              </h2>
              <p className="text-sm leading-relaxed text-muted-foreground">
                Every stage runs inside a crash-resumable SQLite DAG scheduler.
                Edit any speaker turn, Khmer glossary term, line timing, or
                synthesized WAV clip without re-running completed AI stages.
              </p>

              <div className="space-y-1.5 pt-2">
                {WORKFLOW_STAGES.map((stage, idx) => {
                  const selected = idx === activeStageIdx;
                  return (
                    <button
                      key={stage.num}
                      type="button"
                      onClick={() => setActiveStageIdx(idx)}
                      className={`flex w-full items-center justify-between rounded-lg border px-3.5 py-2.5 text-left text-sm transition-colors cursor-pointer ${
                        selected
                          ? "border-primary/40 bg-primary/10 text-foreground"
                          : "border-border bg-surface text-muted-foreground hover:text-foreground"
                      }`}
                    >
                      <span className="flex items-center gap-3">
                        <span className="font-mono text-xs text-primary tabular-nums">
                          {stage.num}
                        </span>
                        <span className="font-medium text-foreground">
                          {stage.title}
                        </span>
                      </span>
                      <span className="hidden text-xs text-muted-foreground sm:inline">
                        {selected ? "Selected" : "Inspect"}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="lg:col-span-7">
              <div className="h-full rounded-xl border border-border bg-surface p-6 sm:p-8">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-4">
                  <div>
                    <div className="font-mono text-xs text-primary tabular-nums">
                      STAGE {activeStage.num}
                    </div>
                    <h3 className="mt-1 text-xl font-semibold tracking-tight">
                      {activeStage.title}
                    </h3>
                  </div>
                  <span className="rounded-full border border-border bg-surface-elevated px-3 py-1 text-xs font-medium text-muted-foreground">
                    {activeStage.summary}
                  </span>
                </div>

                <p className="mt-5 text-sm leading-relaxed text-muted-foreground">
                  {activeStage.detail}
                </p>

                <ul className="mt-6 space-y-2.5 border-t border-border pt-5">
                  {activeStage.specs.map((spec) => (
                    <li
                      key={spec}
                      className="flex items-start gap-2.5 text-sm text-foreground"
                    >
                      <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                      <span>{spec}</span>
                    </li>
                  ))}
                </ul>
              </div>
            </div>
          </div>
        </section>

        {/* Audio Engine Showcase */}
        <section
          id="audio-engine"
          className="border-y border-border bg-surface/40 py-16"
        >
          <div className="mx-auto max-w-7xl px-5 lg:px-8">
            <div className="flex flex-wrap items-end justify-between gap-4">
              <div className="max-w-2xl">
                <div className="font-mono text-xs uppercase tracking-wider text-primary">
                  BACKGROUND AUDIO ENGINE
                </div>
                <h2 className="mt-2 text-2xl font-semibold tracking-tight sm:text-3xl">
                  Keep the drama soundtrack. Replace the speech cleanly.
                </h2>
                <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
                  Traditional dubbing lowers the whole original audio track and
                  leaks Mandarin voices underneath Khmer speech. XakuStudio
                  extracts dedicated BGM/SFX stems via HDemucs before FFmpeg
                  sidechain ducking.
                </p>
              </div>

              <div className="inline-flex rounded-lg border border-border bg-surface p-1 text-xs">
                <button
                  type="button"
                  onClick={() => setRoutingMode("separated")}
                  className={`rounded-md px-3 py-1.5 font-medium transition-colors cursor-pointer ${
                    routingMode === "separated"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground"
                  }`}
                >
                  Separated Clean BGM
                </button>
                <button
                  type="button"
                  onClick={() => setRoutingMode("original")}
                  className={`rounded-md px-3 py-1.5 font-medium transition-colors cursor-pointer ${
                    routingMode === "original"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground"
                  }`}
                >
                  Direct Original Mix
                </button>
              </div>
            </div>

            <div className="mt-8 grid grid-cols-1 gap-4 md:grid-cols-3">
              <div className="rounded-xl border border-border bg-surface p-5">
                <div className="font-mono text-xs text-muted-foreground">
                  SOURCE ROUTING
                </div>
                <div className="mt-2 text-base font-semibold text-foreground">
                  {routingMode === "separated"
                    ? "bgm_48k.wav (Vocals Removed)"
                    : "extracted_audio_mix.wav"}
                </div>
                <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
                  {routingMode === "separated"
                    ? "HDEMUCS_HIGH_MUSDB_PLUS sums drums + bass + other into the BGM/SFX stem while saving vocals_48k.wav for reference auditioning."
                    : "Routes the raw 48 kHz stereo mix directly through FFmpeg sidechaincompress ducking when full original ambience is preferred."}
                </p>
              </div>

              <div className="rounded-xl border border-border bg-surface p-5">
                <div className="font-mono text-xs text-muted-foreground">
                  VRAM &amp; CANCELLATION
                </div>
                <div className="mt-2 text-base font-semibold text-foreground">
                  7s Chunk Overlap-Add (4 GB VRAM Safe)
                </div>
                <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
                  Processes stereo audio in 7-second segments with 0.8s linear
                  crossfades and checks cooperative task cancellation between
                  chunks.
                </p>
              </div>

              <div className="rounded-xl border border-border bg-surface p-5">
                <div className="font-mono text-xs text-muted-foreground">
                  BROADCAST LOUDNESS
                </div>
                <div className="mt-2 text-base font-semibold text-foreground">
                  EBU R128 (-16 LUFS) + Rubberband
                </div>
                <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
                  Time-aligns Khmer TTS dialogue per segment slot without
                  distorting pitch and normalizes final mix loudness via FFmpeg.
                </p>
              </div>
            </div>
          </div>
        </section>

        {/* Architecture & Security */}
        <section id="architecture" className="mx-auto max-w-7xl px-5 py-16 lg:px-8">
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-4">
              <div className="font-mono text-xs uppercase tracking-wider text-primary">
                SYSTEM ARCHITECTURE
              </div>
              <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl">
                Strict 4-layer local workstation boundaries.
              </h2>
              <p className="text-sm leading-relaxed text-muted-foreground">
                No cloud lock-in, no hidden telemetry, and no plaintext API keys
                in SQLite or <code className="font-mono text-foreground">.xaku</code> project files.
              </p>

              <div className="rounded-xl border border-border bg-surface p-4 text-xs leading-relaxed text-muted-foreground">
                <div className="mb-1.5 flex items-center gap-2 font-semibold text-foreground">
                  <ShieldCheck className="h-4 w-4 text-primary" />
                  Windows Credential Manager Storage
                </div>
                User keys (<code className="font-mono">GEMINI_API_KEY</code>,{" "}
                <code className="font-mono">HF_TOKEN</code>) stay in Win32{" "}
                <code className="font-mono">CredWriteW</code> and are injected
                only when a task executes.
              </div>
            </div>

            <div className="overflow-hidden rounded-xl border border-border bg-surface lg:col-span-8">
              <div className="divide-y divide-border">
                {ARCHITECTURE_LAYERS.map((item) => (
                  <div
                    key={item.layer}
                    className="grid grid-cols-1 gap-2 p-5 sm:grid-cols-12 sm:gap-4"
                  >
                    <div className="sm:col-span-4">
                      <div className="text-sm font-semibold text-foreground">
                        {item.layer}
                      </div>
                      <div className="mt-1 font-mono text-[11px] text-muted-foreground">
                        {item.path}
                      </div>
                    </div>
                    <p className="text-xs leading-relaxed text-muted-foreground sm:col-span-8 sm:text-sm">
                      {item.responsibility}
                    </p>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </section>

        {/* Download + System Specs Band */}
        <section
          id="download"
          className="border-t border-border bg-surface/50 py-16"
        >
          <div
            id="system-specs"
            className="mx-auto grid max-w-7xl grid-cols-1 gap-8 px-5 lg:grid-cols-12 lg:px-8"
          >
            <div className="rounded-xl border border-border bg-surface p-6 sm:p-8 lg:col-span-7">
              <div className="font-mono text-xs uppercase tracking-wider text-primary">
                DESKTOP RELEASE
              </div>
              <h2 className="mt-2 text-2xl font-semibold tracking-tight sm:text-3xl">
                Download XakuStudio for Windows 11
              </h2>
              <p className="mt-2 max-w-xl text-sm leading-relaxed text-muted-foreground">
                Pre-built Windows 64-bit workstation bundle packaged from GitHub
                Releases, including the Tauri Rust desktop binary and Python
                worker runtime.
              </p>

              <div className="mt-6 flex flex-wrap items-center gap-3">
                <a
                  href={RELEASES_URL}
                  target="_blank"
                  rel="noreferrer noopener"
                  className="inline-flex h-11 items-center gap-2.5 rounded-lg bg-primary px-5 text-sm font-semibold text-primary-foreground shadow-xs transition-colors hover:bg-primary/90"
                >
                  <Download className="h-4 w-4" />
                  <span>Download Latest Release (win64)</span>
                </a>
                <a
                  href={ALL_RELEASES_URL}
                  target="_blank"
                  rel="noreferrer noopener"
                  className="inline-flex h-11 items-center gap-2 rounded-lg border border-border bg-surface-elevated px-4 text-sm font-medium text-foreground transition-colors hover:bg-muted"
                >
                  <span>All GitHub Releases</span>
                  <ExternalLink className="h-3.5 w-3.5 text-muted-foreground" />
                </a>
              </div>

              <div className="mt-6 rounded-lg border border-border bg-background p-4">
                <div className="mb-1.5 flex items-center gap-2 font-mono text-[11px] uppercase tracking-wider text-muted-foreground">
                  <Terminal className="h-3.5 w-3.5 text-primary" />
                  Run From Source (PowerShell)
                </div>
                <pre className="overflow-x-auto font-mono text-xs leading-relaxed text-foreground">
                  {`git clone https://github.com/Xakuraii/xaku-studio.git\nuv sync --locked --python 3.12.10 && npm install\npowershell -ExecutionPolicy Bypass -File scripts/dev.ps1`}
                </pre>
              </div>
            </div>

            <div className="rounded-xl border border-border bg-surface p-6 sm:p-8 lg:col-span-5">
              <div className="flex items-center gap-2 text-base font-semibold text-foreground">
                <Cpu className="h-4 w-4 text-primary" />
                <span>Windows System Requirements</span>
              </div>
              <dl className="mt-4 divide-y divide-border/80 text-xs sm:text-sm">
                <div className="flex justify-between gap-4 py-3">
                  <dt className="text-muted-foreground">Operating System</dt>
                  <dd className="font-mono text-right text-foreground">
                    Windows 11 (x64)
                  </dd>
                </div>
                <div className="flex justify-between gap-4 py-3">
                  <dt className="text-muted-foreground">GPU Acceleration</dt>
                  <dd className="font-mono text-right text-foreground">
                    NVIDIA CUDA 4 GB+ VRAM (or CPU)
                  </dd>
                </div>
                <div className="flex justify-between gap-4 py-3">
                  <dt className="text-muted-foreground">AI Runtime</dt>
                  <dd className="font-mono text-right text-foreground">
                    Python 3.12.10 · Torch cu128
                  </dd>
                </div>
                <div className="flex justify-between gap-4 py-3">
                  <dt className="text-muted-foreground">Media Engine</dt>
                  <dd className="font-mono text-right text-foreground">
                    FFmpeg &amp; FFprobe (PATH)
                  </dd>
                </div>
                <div className="flex justify-between gap-4 py-3">
                  <dt className="text-muted-foreground">Desktop Shell</dt>
                  <dd className="font-mono text-right text-foreground">
                    Tauri 2 + Edge WebView2
                  </dd>
                </div>
              </dl>
            </div>
          </div>
        </section>
      </main>

      {/* Footer */}
      <footer className="border-t border-border bg-background py-8">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 px-5 text-xs text-muted-foreground lg:px-8">
          <div className="flex items-center gap-2.5">
            <img
              src="/XakuStudio.svg"
              alt="XakuStudio"
              className="h-6 w-6 shrink-0 rounded-[22.5%] object-contain"
            />
            <span className="font-semibold text-foreground">
              Xaku<span className="text-primary">Studio</span>
            </span>
            <span>·</span>
            <span>Local-First AI Video Localization Studio</span>
          </div>
          <div className="flex items-center gap-5">
            <a href={GITHUB_URL} target="_blank" rel="noreferrer noopener" className="hover:text-foreground">
              Repository
            </a>
            <a href={RELEASES_URL} target="_blank" rel="noreferrer noopener" className="hover:text-foreground">
              Releases
            </a>
            <a href="#workflow" className="hover:text-foreground">
              Workflow
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}

export default App;
