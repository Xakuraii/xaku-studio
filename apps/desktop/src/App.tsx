import { lazy, Suspense, useEffect, useState } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Sidebar } from "@/components/Sidebar";
import { TopBar } from "@/components/TopBar";
import { HomeDashboard } from "@/features/home/HomeDashboard";
import { useWorker } from "@/hooks/useWorker";
import { useAppStore } from "@/stores/appStore";

const editors = {
  "projects": lazy(() => import("@/features/projects/ProjectsView").then((m) => ({ default: m.ProjectsView }))),
  "auto-dubbing": lazy(() => import("@/features/transcription/TranscriptionView").then((m) => ({ default: m.TranscriptionView }))),
  "manual-studio": lazy(() => import("@/features/studio/ManualStudioView").then((m) => ({ default: m.ManualStudioView }))),
  "characters": lazy(() => import("@/features/voices/CharactersVoicesView").then((m) => ({ default: m.CharactersVoicesView }))),
  "subtitles": lazy(() => import("@/features/subtitles/SubtitleStudioView").then((m) => ({ default: m.SubtitleStudioView }))),
  "export": lazy(() => import("@/features/export/ExportQaView").then((m) => ({ default: m.ExportQaView }))),
  "models": lazy(() => import("@/features/models/ModelsProvidersView").then((m) => ({ default: m.ModelsProvidersView }))),
  "settings": lazy(() => import("@/features/settings/SettingsView").then((m) => ({ default: m.SettingsView }))),
};

const queryClient = new QueryClient();

function AppContent() {
  const activeSection = useAppStore((s) => s.activeSection);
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
