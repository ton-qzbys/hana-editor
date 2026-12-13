/** A commit time as a person says it, in Bangkok time: "today 22:41", "yesterday 17:52", "12 Dec 16:30" (and the year when it is not this one). */
export interface GraphTime { day: "today" | "yesterday" | "date"; time: string; date: string }

const BKK = 7 * 3600;
const dayNumber = (secs: number) => Math.floor((secs + BKK) / 86_400);

export function graphTime(at: number, now: number, locale: string): GraphTime {
  const time = new Intl.DateTimeFormat(locale, { timeZone: "Asia/Bangkok", hour: "2-digit", minute: "2-digit", hour12: false }).format(new Date(at * 1000));
  const diff = dayNumber(now) - dayNumber(at);
  const sameYear = new Date((at + BKK) * 1000).getUTCFullYear() === new Date((now + BKK) * 1000).getUTCFullYear();
  const date = new Intl.DateTimeFormat(locale, { timeZone: "Asia/Bangkok", day: "numeric", month: "short", ...(sameYear ? {} : { year: "numeric" }) }).format(new Date(at * 1000));
  return { day: diff <= 0 ? "today" : diff === 1 ? "yesterday" : "date", time, date };
}
