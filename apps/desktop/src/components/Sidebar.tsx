import {
  Captions,
  Cpu,
  Film,
  FolderKanban,
  Home,
  Layers,
  Settings,
  Sliders,
  Sparkles,
  Users,
  X,
} from "lucide-react";
import { AnimatedThemeToggler } from "@/components/ui/animated-theme-toggler";
import { cn } from "@/lib/utils";
import { useAppStore, type NavSection } from "@/stores/appStore";

export interface NavItem {
  id: NavSection;
  label: string;
  icon: typeof Home;
  group: "overview" | "production" | "system";
}

export const NAV_ITEMS: NavItem[] = [
  { id: "home", label: "Home / Dashboard", icon: Home, group: "overview" },
  { id: "projects", label: "Projects", icon: FolderKanban, group: "production" },
  {
    id: "auto-dubbing",
    label: "Auto-Dubbing",
    icon: Sparkles,
    group: "production",
  },
  {
    id: "manual-studio",
    label: "Manual Studio",
    icon: Sliders,
    group: "production",
  },
  {
    id: "characters",
    label: "Characters & Voices",
    icon: Users,
    group: "production",
  },
  { id: "subtitles", label: "Subtitle Studio", icon: Captions, group: "production" },
  { id: "batch", label: "Batch Queue", icon: Layers, group: "production" },
  { id: "export", label: "Export & QA", icon: Film, group: "production" },
  {
    id: "models",
    label: "Models & Providers",
    icon: Cpu,
    group: "system",
  },
  { id: "settings", label: "Settings", icon: Settings, group: "system" },
];

const GROUP_LABELS: Record<NavItem["group"], string> = {
  overview: "Overview",
  production: "Production",
  system: "System",
};

interface SidebarProps {
  mobileOpen?: boolean;
  onCloseMobile?: () => void;
}

export function Sidebar({ mobileOpen = false, onCloseMobile }: SidebarProps) {
  const activeSection = useAppStore((s) => s.activeSection);
  const setActiveSection = useAppStore((s) => s.setActiveSection);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);

  const handleSelect = (section: NavSection) => {
    setActiveSection(section);
    onCloseMobile?.();
  };

  const groups: NavItem["group"][] = ["overview", "production", "system"];

  return (
    <>
      {mobileOpen && (
        <div
          className="fixed inset-0 z-30 bg-black/60 lg:hidden"
          onClick={onCloseMobile}
          aria-hidden="true"
        />
      )}

      <aside
        className={cn(
          "fixed inset-y-0 left-0 z-40 flex h-full w-60 shrink-0 flex-col border-r border-border bg-surface transition-transform duration-150 ease-out lg:static lg:translate-x-0",
          mobileOpen ? "visible translate-x-0" : "invisible -translate-x-full lg:visible"
        )}
      >
        <div className="flex h-14 items-center justify-between border-b border-border px-4">
          <div className="flex items-center gap-2.5 min-w-0">
            <img
              src="/XakuStudio.svg"
              alt="XakuStudio logo"
              className="h-9 w-9 shrink-0 rounded-[22.5%] object-contain"
            />
            <div className="min-w-0">
              <div className="truncate text-sm font-semibold tracking-tight text-foreground">
                Xaku<span className="text-primary">Studio</span>
              </div>
              <div className="truncate text-[11px] text-muted-foreground">
                Video Localization
              </div>
            </div>
          </div>

          {mobileOpen && (
            <button
              type="button"
              onClick={onCloseMobile}
              aria-label="Close navigation"
              className="rounded-md p-1 text-muted-foreground hover:bg-muted hover:text-foreground lg:hidden cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>

        <nav
          className="flex-1 space-y-5 overflow-y-auto px-3 py-4"
          aria-label="Primary"
        >
          {groups.map((groupKey) => {
            const items = NAV_ITEMS.filter((item) => item.group === groupKey);
            return (
              <div key={groupKey} className="space-y-1">
                <div className="px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground/80">
                  {GROUP_LABELS[groupKey]}
                </div>
                {items.map((item) => {
                  const Icon = item.icon;
                  const active = activeSection === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => handleSelect(item.id)}
                      aria-current={active ? "page" : undefined}
                      className={cn(
                        "flex w-full items-center gap-2.5 rounded-lg border px-2.5 py-2 text-left text-[13px] font-medium transition-colors cursor-pointer",
                        active
                          ? "border-primary/25 bg-primary/12 text-primary"
                          : "border-transparent text-muted-foreground hover:bg-muted/70 hover:text-foreground"
                      )}
                    >
                      <Icon className="h-4 w-4 shrink-0" />
                      <span className="truncate">{item.label}</span>
                    </button>
                  );
                })}
              </div>
            );
          })}
        </nav>

        <div className="flex items-center justify-between border-t border-border px-3.5 py-3">
          <AnimatedThemeToggler
            variant="circle"
            duration={420}
            theme={theme}
            onThemeChange={setTheme}
            showLabel
            aria-label="Toggle color theme"
            title={
              theme === "dark" ? "Switch to light mode" : "Switch to dark mode"
            }
            className="inline-flex items-center gap-1.5 rounded-full border border-border bg-surface-elevated px-2.5 py-1 text-[11px] font-medium text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
          />
          <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
            v0.1.0
          </span>
        </div>
      </aside>
    </>
  );
}
