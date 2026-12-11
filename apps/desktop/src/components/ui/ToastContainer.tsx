import { X } from "lucide-react";
import { useAppStore } from "@/stores/appStore";

export function ToastContainer() {
  const toasts = useAppStore((s) => s.toasts);
  const dismissToast = useAppStore((s) => s.dismissToast);

  if (toasts.length === 0) return null;

  const toneBorder = (tone: string) => {
    switch (tone) {
      case "success":
        return "border-emerald-500/40 bg-emerald-950/90 text-emerald-100";
      case "warning":
        return "border-amber-500/40 bg-amber-950/90 text-amber-100";
      case "error":
        return "border-red-500/40 bg-red-950/90 text-red-100";
      default:
        return "border-primary/40 bg-surface-elevated text-foreground";
    }
  };

  return (
    <div
      aria-live="polite"
      className="pointer-events-none fixed bottom-4 right-4 z-50 flex max-w-sm flex-col gap-2"
    >
      {toasts.map((t) => (
        <div
          key={t.id}
          className={`pointer-events-auto flex items-start justify-between gap-3 rounded-lg border px-3.5 py-2.5 shadow-xl backdrop-blur ${toneBorder(t.tone)}`}
        >
          <div className="min-w-0 text-xs">
            <p className="font-semibold">{t.title}</p>
            {t.message && <p className="mt-0.5 opacity-85">{t.message}</p>}
          </div>
          <button
            type="button"
            aria-label="Dismiss notification"
            onClick={() => dismissToast(t.id)}
            className="shrink-0 opacity-70 hover:opacity-100 cursor-pointer"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
}
