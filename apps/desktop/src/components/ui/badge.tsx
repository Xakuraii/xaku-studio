import type { HTMLAttributes } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium tabular-nums whitespace-nowrap",
  {
    variants: {
      tone: {
        neutral: "border-border bg-surface-elevated text-muted-foreground",
        primary: "border-primary/30 bg-primary/12 text-primary",
        success:
          "border-emerald-600/25 dark:border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
        warning:
          "border-amber-600/25 dark:border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300",
        danger:
          "border-red-600/25 dark:border-red-500/30 bg-red-500/10 text-red-700 dark:text-red-300",
      },
    },
    defaultVariants: {
      tone: "neutral",
    },
  }
);

export interface BadgeProps
  extends HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, tone, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ tone, className }))} {...props} />;
}
