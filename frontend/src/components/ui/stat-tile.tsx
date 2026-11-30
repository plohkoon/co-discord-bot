/** Port of Ui::StatTileComponent. */
export function StatTile({ value, label, accent = false }: { value: number; label: string; accent?: boolean }) {
  return (
    <div className="rounded-xl border border-border bg-card px-4 py-3">
      <div className={`text-2xl font-semibold ${accent ? "text-gold" : "text-foreground"}`}>{value}</div>
      <div className="text-xs text-muted-foreground uppercase tracking-wide mt-0.5">{label}</div>
    </div>
  );
}
