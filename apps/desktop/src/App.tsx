import { lazy, Suspense, useEffect, useState } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Sidebar } from "@/components/Sidebar";
import { TopBar } from "@/components/TopBar";
import { KeyboardShortcutsModal } from "@/components/ui/KeyboardShortcutsModal";
import { ToastContainer } from "@/components/ui/ToastContainer";
import { HomeDashboard } from "@/features/home/HomeDashboard";
import { useWorker } from "@/hooks/useWorker";
import { createProjectSnapshot, isTauriRuntime } from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";
import { useHistoryStore } from "@/stores/historyStore";

const editors = {
  "projects": lazy(() => import("@/features/projects/ProjectsView").then((m) => ({ default: m.ProjectsView }))),
  "auto-dubbing": lazy(() => import("@/features/transcription/TranscriptionView").then((m) => ({ default: m.TranscriptionView }))),
  "manual-studio": lazy(() => import("@/features/studio/ManualStudioView").then((m) => ({ default: m.ManualStudioView }))),
  "characters": lazy(() => import("@/features/voices/CharactersVoicesView").then((m) => ({ default: m.CharactersVoicesView }))),
  "subtitles": lazy(() => import("@/features/subtitles/SubtitleStudioView").then((m) => ({ default: m.SubtitleStudioView }))),
  "batch": lazy(() => import("@/features/batch/BatchProcessingView").then((m) => ({ default: m.BatchProcessingView }))),
  "export": lazy(() => import("@/features/export/ExportQaView").then((m) => ({ default: m.ExportQaView }))),
  "models": lazy(() => import("@/features/models/ModelsProvidersView").then((m) => ({ default: m.ModelsProvidersView }))),
  "settings": lazy(() => import("@/features/settings/SettingsView").then((m) => ({ default: m.SettingsView }))),
};

const queryClient = new QueryClient();

function AppContent() {
  const activeSection = useAppStore((s) => s.activeSection);
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const pushToast = useAppStore((s) => s.pushToast);
  const setShortcutsOpen = useAppStore((s) => s.setShortcutsOpen);
  const shortcutsOpen = useAppStore((s) => s.shortcutsOpen);
  const Editor = activeSection === "home" ? null : editors[activeSection];
  const worker = useWorker();
  const theme = useAppStore((s) => s.theme);
  const [mobileNavOpen, setMobileNavOpen] = useState(false);

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") {
      root.classList.add("dark");
    } else {
      root.classList.remove("dark");
    }
  }, [theme]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT" ||
        Boolean(target?.isContentEditable);

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        if (!inInput) {
          e.preventDefault();
          if (e.shiftKey) {
            void useHistoryStore.getState().redo().then((lbl) => {
              if (lbl) pushToast({ tone: "info", title: `Redid: ${lbl}` });
            });
          } else {
            void useHistoryStore.getState().undo().then((lbl) => {
              if (lbl) pushToast({ tone: "info", title: `Undid: ${lbl}` });
            });
          }
        }
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        if (isTauriRuntime() && activeProjectId) {
          e.preventDefault();
          void createProjectSnapshot(activeProjectId, `Manual save (${new Date().toLocaleTimeString()})`)
            .then(() => {
              queryClient.invalidateQueries({ queryKey: ["projects", "snapshots", activeProjectId] });
              pushToast({ tone: "success", title: "Project snapshot saved" });
            })
            .catch((err) => {
              pushToast({ tone: "error", title: "Snapshot save failed", message: String(err) });
            });
        }
        return;
      }

      if (!inInput && e.key === "?") {
        e.preventDefault();
        setShortcutsOpen(!shortcutsOpen);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeProjectId, pushToast, setShortcutsOpen, shortcutsOpen]);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <Sidebar
        mobileOpen={mobileNavOpen}
        onCloseMobile={() => setMobileNavOpen(false)}
      />
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <TopBar status={worker.statusQuery.data} onOpenMobileNav={() => setMobileNavOpen(true)} />
        <main key={activeSection} className="flex-1 overflow-y-auto px-4 py-6 lg:px-8">
          <div className="mx-auto max-w-6xl">
            <Suspense fallback={<p role="status" className="text-sm text-muted-foreground">Opening workspace…</p>}>
              {Editor ? <Editor /> : <HomeDashboard worker={worker} />}
            </Suspense>
          </div>
        </main>
      </div>
      <ToastContainer />
      <KeyboardShortcutsModal />
    </div>
  );
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppContent />
    </QueryClientProvider>
  );
}

export default App;
