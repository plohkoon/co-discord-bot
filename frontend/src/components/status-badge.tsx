const STYLES: Record<string, string> = {
  pending: "bg-gold/15 text-gold",
  active: "bg-emerald-500/15 text-emerald-300",
  accepted: "bg-emerald-500/15 text-emerald-300",
  archived: "bg-white/10 text-muted-foreground",
  rejected: "bg-light-red/15 text-light-red",
};

/** Port of StatusBadgeComponent: a colored pill for a membership or application status. */
export function StatusBadge({ status }: { status: string }) {
  return (
    <span
      className={`inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium whitespace-nowrap ${
        STYLES[status] ?? "bg-secondary text-muted-foreground"
      }`}
    >
      {status.charAt(0).toUpperCase() + status.slice(1)}
    </span>
  );
}
