// The one list of words the Editor's Thai text uses for the same thing (ต้นอ่อน, review 1 on 2026-12-13: "คำที่ใช้ในแอพดูมีความเป็นมนุษย์น้อยมาก").
// `humanThai.test.ts` scans every Thai line of the UI and of the engine's words, so an old spelling cannot come back.
// Rule: a word people type in Latin letters when they talk about software stays in Latin letters (Editor, Terminal, Git, commit, branch,
// merge, rebase, stash, push, pull, session, Debug, Breakpoint, Language server). Words that became plain Thai (ไฟล์, โฟลเดอร์, ตั้งค่า) stay Thai.
// Shared rule for every Hana app: hana-ui `docs/thai-wording.md`.

/** Everyday Thai words that stay Thai (ต้นอ่อน, planner 2026-12-14): ดาวน์โหลด, อัปเดต, ติดตั้ง, ไฟล์, โฟลเดอร์, ตั้งค่า, โปรเจกต์, แท็บ. The list below never pushes them to English. */
/** A Thai spelling of the sound of an English word, with the way to write it. */
export const BANNED: { re: RegExp; say: string }[] = [
  { re: /เอดิเตอร์|เอดิเทอร์|เอดิเต/, say: "Editor" },
  { re: /เทอร์มินัล|เทอร์มินอล|ทอร์มินัล/, say: "Terminal" },
  { re: /กิต(?![ก-๛])|กิท(?![ก-๛])/, say: "Git" },
  { re: /คอมมิต|คอมมิท/, say: "commit" },
  { re: /บรานช์|แบรนช์|บรานซ์/, say: "branch" },
  { re: /เมิร์จ|เมิร์ช|เมอร์จ/, say: "merge" },
  { re: /รีเบส/, say: "rebase" },
  { re: /สแตช/, say: "stash" },
  { re: /พุช/, say: "push" },
  { re: /พูล(?!ล)/, say: "pull" },
  { re: /เซสชัน|เซสชั่น/, say: "session" },
  { re: /ดีบัก|ดีบั๊ก|ดีบัค/, say: "Debug" },
  { re: /เบรกพอยต์|เบรกพอยท์|เบรคพอยต์/, say: "Breakpoint" },
  { re: /แลงเกวจ|แลงเกจเซิร์ฟเวอร์|เซิร์ฟเวอร์ภาษา/, say: "Language server" },
  { re: /เธรด/, say: "thread" },
  { re: /เทสต์|เทส(?![ก-๛])/, say: "test" },
  { re: /โมเดล/, say: "model" },
  { re: /เซิร์ฟเวอร์|เซิฟเวอร์/, say: "server" },
  { re: /เบราว์เซอร์|เบราเซอร์/, say: "browser" },
  { re: /รีโพ(?![ก-๛])|รีโปซิทอรี/, say: "repository" },
  { re: /อัพเดต|อัพเดท/, say: "อัปเดต (the settled spelling)" },
  { re: /ลิงก์|ลิงค์/, say: "link" },
];
