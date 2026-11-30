// Port of Rails' `time_ago_in_words` (ActionView distance_of_time_in_words,
// English locale, include_seconds: false), so "updated … ago" reads the same
// on both apps. Measured against the viewer's clock.

const MINUTES_IN_YEAR = 525_600;
const MINUTES_IN_QUARTER_YEAR = 131_400;
const MINUTES_IN_THREE_QUARTERS_YEAR = 394_200;

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many.replace("%d", String(n)));

function isLeapYear(year: number): boolean {
  return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
}

export function distanceOfTimeInWords(from: Date, to: Date): string {
  if (from > to) [from, to] = [to, from];
  const minutes = Math.round((to.getTime() - from.getTime()) / 60_000);

  if (minutes <= 1) return minutes === 0 ? "less than a minute" : "1 minute";
  if (minutes < 45) return `${minutes} minutes`;
  if (minutes < 90) return "about 1 hour";
  if (minutes < 1440) return `about ${Math.round(minutes / 60)} hours`;
  if (minutes < 2520) return "1 day";
  if (minutes < 43_200) return `${Math.round(minutes / 1440)} days`;
  if (minutes < 86_400) return plural(Math.round(minutes / 43_200), "about 1 month", "about %d months");
  if (minutes < MINUTES_IN_YEAR) return plural(Math.round(minutes / 43_200), "1 month", "%d months");

  // Rails discounts the leap days in between, counting from March so a
  // range that starts after Feb 29 doesn't count that year's.
  let fromYear = from.getUTCFullYear();
  if (from.getUTCMonth() >= 2) fromYear += 1;
  let toYear = to.getUTCFullYear();
  if (to.getUTCMonth() < 2) toYear -= 1;
  let leapYears = 0;
  for (let y = fromYear; y <= toYear; y++) if (isLeapYear(y)) leapYears++;

  const offsetMinutes = minutes - leapYears * 1440;
  const years = Math.floor(offsetMinutes / MINUTES_IN_YEAR);
  const remainder = offsetMinutes % MINUTES_IN_YEAR;
  if (remainder < MINUTES_IN_QUARTER_YEAR) return plural(years, "about 1 year", "about %d years");
  if (remainder < MINUTES_IN_THREE_QUARTERS_YEAR) return plural(years, "over 1 year", "over %d years");
  return plural(years + 1, "almost 1 year", "almost %d years");
}

export function timeAgoInWords(iso: string, now: Date = new Date()): string {
  return distanceOfTimeInWords(new Date(iso), now);
}
