import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { FolderKanban, Menu, Sparkles } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useWorker } from "@/hooks/useWorker";
import { isTauriRuntime, listProjects } from "@/lib/tauri";
import { useAppStore } from "@/stores/appStore";

interface TopBarProps {
  onOpenMobileNav: () => void;
}

export function TopBar({ onOpenMobileNav }: TopBarProps) {
  const inTauri = isTauriRuntime();
  const activeSection = useAppStore((s) => s.activeSection);
  const setActiveSection = useAppStore((s) => s.setActiveSection);
  const activeProjectId = useAppStore((s) => s.activeProjectId);
  const setActiveProjectId = useAppStore((s) => s.setActiveProjectId);

  const { statusQuery } = useWorker();

  const projectsQuery = useQuery({
    queryKey: ["projects", "list"],
    queryFn: listProjects,
    enabled: inTauri,
  });

  useEffect(() => {
    if (
      !activeProjectId &&
      projectsQuery.data &&
      projectsQuery.data.length > 0
    ) {
      setActiveProjectId(projectsQuery.data[0].id);
    }
  }, [activeProjectId, projectsQuery.data, setActiveProjectId]);

  const status = statusQuery.data;
  const caps = status?.capabilities;
  const projects = projectsQuery.data ?? [];

  const runtimeLabel = !inTauri
    ? "Web Preview Mode"
    : status?.state === "ready"
      ? `Worker Ready${
          caps?.cuda_available && caps.gpu_name
            ? ` · ${caps.gpu_name.replace("NVIDIA GeForce ", "")}`
            : caps?.cpu_count
              ? ` · ${caps.cpu_count} Threads`
              : ""
        }`
      : status?.state === "starting"
        ? "Worker Starting..."
        : status?.state === "error"
          ? "Worker Error"
          : "Connecting Worker...";

  const dotClass = !inTauri
    ? "bg-muted-foreground"
    : status?.state === "ready"
      ? "bg-emerald-500"
      : status?.state === "error"
        ? "bg-red-500"
        : "bg-amber-500";

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border bg-surface/90 px-4 lg:px-6">
      <div className="flex min-w-0 items-center gap-2.5">
        <button
          type="button"
          onClick={onOpenMobileNav}
          aria-label="Open navigation"
          className="rounded-lg border border-border bg-surface-elevated p-1.5 text-muted-foreground hover:text-foreground lg:hidden cursor-pointer"
        >
          <Menu className="h-4 w-4" />
        </button>

        <div className="flex min-w-0 items-center gap-2">
          <FolderKanban className="hidden h-3.5 w-3.5 shrink-0 text-muted-foreground sm:block" />
          <select
            aria-label="Workspace Project"
            className="max-w-[260px] truncate rounded-lg border border-border bg-surface-elevated px-2.5 py-1.5 text-xs font-medium text-foreground focus:outline-none focus:ring-2 focus:ring-primary/50"
            value={activeProjectId ?? ""}
            onChange={(e) => setActiveProjectId(e.target.value || null)}
          >
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} ({p.source_lang} → {p.target_lang})
              </option>
            ))}
            {projects.length === 0 && (
              <option value="">
                {inTauri ? "No projects yet" : "Preview workspace"}
              </option>
            )}
          </select>
        </div>
      </div>

      <div className="flex items-center gap-2.5">
        <div className="hidden items-center gap-2 rounded-full border border-border bg-surface-elevated px-3 py-1 text-xs text-muted-foreground md:inline-flex">
          <span className={`h-2 w-2 rounded-full ${dotClass}`} />
          <span className="max-w-[240px] truncate font-medium text-foreground/90">
            {runtimeLabel}
          </span>
        </div>

        {activeSection !== "auto-dubbing" && (
          <Button
            size="sm"
            onClick={() => setActiveSection("auto-dubbing")}
          >
            <Sparkles className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">Open Auto-Dubbing</span>
            <span className="sm:hidden">Dub</span>
          </Button>
        )}
      </div>
    </header>
  );
}
