import { t, type MsgKey } from "./i18n";
/** A words key the core sent (`engine.*`) in the chosen language, or `fallback` when it is something else. */
export const words = (key: string | null | undefined, fallback: MsgKey): string => (key && key.startsWith("engine.") ? t(key as MsgKey) : t(fallback));
