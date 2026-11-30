// Custom Discord emotes are stored in mention form (<:name:id> / <a:name:id>),
// which only renders inside Discord. On the web each one becomes its image
// from Discord's public CDN; everything else is plain text (React escapes it).
// Port of ApplicationHelper#discord_emotes / #discord_emote_tag.

const CUSTOM_EMOTE = /^<(a?):([a-zA-Z0-9_~]+):(\d+)>$/;
// Capturing group: String#split keeps the mentions between the text parts.
const INLINE_EMOTE = /(<a?:[a-zA-Z0-9_~]+:\d+>)/;

function EmoteImage({ match, className }: { match: RegExpMatchArray; className: string }) {
  const [, animated, name, id] = match;
  const shortcode = `:${name}:`;
  return (
    <img
      src={`https://cdn.discordapp.com/emojis/${id}.${animated === "a" ? "gif" : "png"}?size=32`}
      alt={shortcode}
      title={shortcode}
      loading="lazy"
      className={className}
    />
  );
}

/** Free text with inline custom emotes, sized to ride along with the text. */
export function DiscordText({ text }: { text: string }) {
  return (
    <>
      {text.split(INLINE_EMOTE).map((part, i) => {
        const match = part.match(CUSTOM_EMOTE);
        return match ? (
          <EmoteImage key={i} match={match} className="inline-block h-[1.25em] w-[1.25em] align-middle" />
        ) : (
          part
        );
      })}
    </>
  );
}

/** A standalone emote field: one custom emote as an image, or unicode as-is. */
export function DiscordEmote({ emote }: { emote: string }) {
  const match = emote.match(CUSTOM_EMOTE);
  return match ? <EmoteImage match={match} className="inline-block w-5 h-5" /> : <>{emote}</>;
}
