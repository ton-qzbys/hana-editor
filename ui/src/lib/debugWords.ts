import { createT } from "../hana-ui/lib/i18n";
import { DEBUG_TH, type DebugKey } from "../i18n/parts/debug.th";
import { DEBUG_EN } from "../i18n/parts/debug.en";
/** `t` for Debug (lane B5). Its words are a separate catalog that only the Debug views and the store load, so the first paint stays small. */
export const dt = createT<DebugKey>(DEBUG_TH as Record<DebugKey, string>, DEBUG_EN);
export type { DebugKey };
