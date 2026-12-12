import type { PaletteItem } from "../organisms/CommandPalette.svelte";
import { tx } from "./uiText";

/** The Ctrl K row of "Report a problem" (words ui.report.*). The app adds it to its palette rows (it matches a query like any row)
 *  and calls `report.open()` when `isReportRow(row)`. There is no shortcut key for it (owner, 2026-12-12). */
export const REPORT_ROW_ID = "report-problem";
export function reportRow(): PaletteItem {
  return { id: REPORT_ROW_ID, label: tx("ui.report.row"), hint: tx("ui.report.rowHint"), icon: "flag" };
}
export const isReportRow = (row: { id: string }): boolean => row.id === REPORT_ROW_ID;
