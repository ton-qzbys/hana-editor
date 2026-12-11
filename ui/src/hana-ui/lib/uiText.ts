import { createT } from "./i18n";
import { modName } from "./keys";
import { TH, type UiKey } from "../i18n/th";
import { EN } from "../i18n/en";
/** hana-ui's own `t`. `{mod}` is filled with Ctrl or ⌘. */
const base = createT<UiKey>(TH, EN);
export const tx = (key: UiKey, params?: Record<string, unknown>): string => base(key, { mod: modName(), ...params });
export type { UiKey };
