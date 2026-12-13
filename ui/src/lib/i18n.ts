import { createT, i18n } from "../hana-ui/lib/i18n";
import { TH, type MsgKey } from "../i18n/th";
import { EN } from "../i18n/en";
/** The app's `t`: Thai and English catalogs side by side (`i18n/th.ts`, `i18n/en.ts`). Thai is the first-start language. */
i18n.configure({ storageKey: "editor.locale", fallback: "th" });
export const t = createT<MsgKey>(TH as Record<MsgKey, string>, EN as Partial<Record<MsgKey, string>>);
export { i18n };
export type { MsgKey };
