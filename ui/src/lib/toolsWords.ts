import { createT } from "../hana-ui/lib/i18n";
import { TOOLS_TH, type ToolsKey } from "../i18n/parts/tools.th";
import { TOOLS_EN } from "../i18n/parts/tools.en";
/** `t` for the project tools (lane B6). Their words are a separate catalog that only the lazy tool views load, so the first paint stays small. */
export const tt = createT<ToolsKey>(TOOLS_TH, TOOLS_EN);
export type { ToolsKey };
