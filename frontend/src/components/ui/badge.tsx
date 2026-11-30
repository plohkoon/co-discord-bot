import type { ReactNode } from "react";

const VARIANTS = {
  muted: "bg-secondary text-muted-foreground",
  gold: "bg-gold/15 text-gold",
  blue: "bg-light-blue/15 text-light-blue",
};

/** Port of Ui::BadgeComponent. */
export function Badge({ variant = "muted", children }: { variant?: keyof typeof VARIANTS; children: ReactNode }) {
  return (
    <span
      className={`inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium whitespace-nowrap ${VARIANTS[variant]}`}
    >
      {children}
    </span>
  );
}
