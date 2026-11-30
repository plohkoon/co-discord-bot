const SIZES = { sm: "w-8 h-8 text-xs", md: "w-10 h-10 text-sm", lg: "w-11 h-11 text-base" };

/** Port of Ui::AvatarComponent: a round letter avatar from a name. */
export function Avatar({ name, size = "sm" }: { name: string; size?: keyof typeof SIZES }) {
  // Array.from splits by code point, so an emoji-led name keeps its emoji whole.
  const letter = Array.from(name)[0]?.toUpperCase() ?? "?";
  return (
    <div
      className={`rounded-full bg-secondary flex items-center justify-center text-muted-foreground font-semibold shrink-0 ${SIZES[size]}`}
    >
      {letter}
    </div>
  );
}
