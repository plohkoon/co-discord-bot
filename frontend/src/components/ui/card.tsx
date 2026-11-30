import type { ReactNode } from "react";

/** Port of Ui::CardComponent. */
export function Card({ children, className = "p-4" }: { children: ReactNode; className?: string }) {
  return <div className={`rounded-xl border border-border bg-card ${className}`}>{children}</div>;
}
