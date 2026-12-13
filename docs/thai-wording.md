# Thai wording (Hana Editor)

Shared rule: hana-ui `docs/thai-wording.md`. Set by ต้นอ่อน in review 1 (2026-12-13): the words in the app must sound human; developer words stay in Latin letters (Editor, Terminal, Git, commit, branch, merge, rebase, stash, push, pull, session, test, Debug, Breakpoint, Language server, model, server, link), never "เอดิเตอร์" or "เทอร์มินัล".

- The word list is `ui/src/lib/glossary.ts` (`BANNED`: a Thai spelling of a sound → the Latin word). `ui/src/lib/humanThai.test.ts` reads every Thai line of `ui/src` (not hana-ui, mock) and `crates/editor-core/src/words.rs` and fails on a banned spelling, stiff phrases (ทำการ, สามารถ, ดำเนินการ …), Thai glued to a Latin word, more than three " · " in one line and one long sentence repeated on two screens. To allow a line on purpose write `human-ok` in a comment on the same line.
- One space between Thai and a Latin word ("รัน test ทั้งหมด").
- Plain Thai stays Thai (the test never pushes these to English): ดาวน์โหลด, อัปเดต, ติดตั้ง, ไฟล์, โฟลเดอร์, ตั้งค่า, โปรเจกต์, แท็บ, ค้นหา, แทนที่.
- Not settled (decide one by one): เวอร์ชัน, ธีม, เมนู, โปรไฟล์, โหมด, คลิก.
