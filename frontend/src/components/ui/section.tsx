import type { ReactNode } from "react";

/** Port of Ui::SectionComponent: an uppercase label over its content. */
export function Section({
  title,
  meta,
  className,
  children,
}: {
  title: string;
  meta?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={className}>
      <h2 className="text-xs font-medium text-muted-foreground uppercase tracking-wide mb-3">
        {title}
        {meta && <span className="text-muted-foreground/60"> {meta}</span>}
      </h2>
      {children}
    </section>
  );
}
