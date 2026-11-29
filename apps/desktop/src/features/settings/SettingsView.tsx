import type { MouseEvent } from "react";
import { triggerThemeViewTransition } from "@/components/ui/animated-theme-toggler";
import { PageHeader } from "@/components/ui/page-header";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { useAppStore, type ThemeMode } from "@/stores/appStore";

export function SettingsView() {
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);

  const switchTheme = (
    next: ThemeMode,
    event: MouseEvent<HTMLButtonElement>
  ) => {
    if (theme === next) return;
    triggerThemeViewTransition(
      event.currentTarget,
      () => {
        document.documentElement.classList.toggle("dark", next === "dark");
        setTheme(next);
      },
      { duration: 420, variant: "circle" }
    );
  };

  return (
    <div className="space-y-6">
      <PageHeader
        title="Settings"
        description="Application appearance and runtime preferences."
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
    </div>
  );
}
