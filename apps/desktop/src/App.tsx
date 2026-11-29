import { useEffect } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Sidebar } from "@/components/Sidebar";
import { ExportQaView } from "@/features/export/ExportQaView";
import { HomeDashboard } from "@/features/home/HomeDashboard";
import { ModelsProvidersView } from "@/features/models/ModelsProvidersView";
import { ProjectsView } from "@/features/projects/ProjectsView";
import { SettingsView } from "@/features/settings/SettingsView";
import { ManualStudioView } from "@/features/studio/ManualStudioView";
import { SubtitleStudioView } from "@/features/subtitles/SubtitleStudioView";
import { TranscriptionView } from "@/features/transcription/TranscriptionView";
import { CharactersVoicesView } from "@/features/voices/CharactersVoicesView";
import { useAppStore } from "@/stores/appStore";

const queryClient = new QueryClient();

function AppContent() {
  const activeSection = useAppStore((s) => s.activeSection);
  const theme = useAppStore((s) => s.theme);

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
      <Sidebar />
      <main className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-6xl">
          {activeSection === "home" ? (
            <HomeDashboard />
          ) : activeSection === "projects" ? (
            <ProjectsView />
          ) : activeSection === "auto-dubbing" ? (
            <TranscriptionView />
          ) : activeSection === "manual-studio" ? (
            <ManualStudioView />
          ) : activeSection === "characters" ? (
            <CharactersVoicesView />
          ) : activeSection === "subtitles" ? (
            <SubtitleStudioView />
          ) : activeSection === "export" ? (
            <ExportQaView />
          ) : activeSection === "models" ? (
            <ModelsProvidersView />
          ) : (
            <SettingsView />
          )}
        </div>
      </main>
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
