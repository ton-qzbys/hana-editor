import type { TerminalCommandState } from "./terminalTypes";
/** The "Ask for help" chip of a tab after a command event: on for a non-zero exit, off when the next command starts or ends well. */
export function failedAfter(state: TerminalCommandState | null | undefined): number | null {
  if (!state || state.running || state.exitCode === null || state.exitCode === 0) return null;
  return state.exitCode;
}
