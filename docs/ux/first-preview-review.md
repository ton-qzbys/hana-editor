# UX play and design review before the first preview

Done in the cloud on the browser mock (`npm run mock`-style build, dark, Thai), at 1280 and 1024 wide, as a developer who moves from VS Code: open the demo project, find a file, read a Harness edit, open the AI chat, run view, Git view, bottom panel, every Settings page. Thai typography checked by eye on those screens (tone marks, line breaks, clipping). Not a real-user test and not on Windows.

## Found and fixed in this PR
1. **Harness banner at 1024 with the right panel open** turned into a column with one word per line. The banner now wraps its buttons under the message and keeps the message readable.
2. **Status bar at 1024** pushed the cursor, encoding and line ending out of the window. The blame line and the AI completion chip go away under 75rem, and long thread titles and blame summaries are cut with a Thai-safe ellipsis (`lib/ellipsize.ts`, counts graphemes so a tone mark never loses its consonant).
3. **Keymap page**: "no keys changed" was said twice and clipped at the right edge (the greyed Reset all button also printed its reason). The button is now quiet; the count beside it says it once.
4. **Settings pages Java, Git, Terminal, AI** still said "this arrives with the … part" although those parts exist. They now say what is true today; Java has a button that opens the Java card.

## Not fixed, for ต้นอ่อน or later
- App icon: the installer icon is still a copy of Hana Base's; the site uses a placeholder in the same style (pink tile, cream brackets, sakura). Needs a pick.
- Status bar under 45rem (very narrow) shows only dots and numbers, by hana-ui design; not looked at here.
- Contrast and focus were checked only by the existing axe tests (search, AI, MCP, settings); no new pass.
- Nothing here says how it feels on the work PC: speed, memory, Thai input in the editor (IME) and the Windows title bar are untried.

## Pictures
Dark 1280 e2e screenshots stay in `ui/e2e/screens/` (gitignored); the three used on the download page are in hana-site.
