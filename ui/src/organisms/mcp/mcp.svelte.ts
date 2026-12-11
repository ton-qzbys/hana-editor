import type { McpLogLine, McpStatus } from "../../lib/contract";
import { app } from "../../lib/state.svelte";

/** The log keeps 30 days (editor-core `mcp_log.rs`); the card shows the newest 50. */
export const LOG_DAYS = 30;

/** The text "Copy settings for Claude" puts on the clipboard: an `mcpServers` entry (Claude Code `.mcp.json`, Claude Desktop,
 *  Hana Harness). The same shape Hana Draw, Base and Lens give. */
export function claudeConfig(address: string, key: string): string {
  return JSON.stringify({ mcpServers: { "hana-editor": { type: "http", url: address, headers: { Authorization: `Bearer ${key}` } } } }, null, 2);
}

/** `port_busy:47645` → its kind and detail (editor-core `McpHost::status`). */
export function problemOf(p: string | null): { kind: "port_busy" | "key_store" | "other"; detail: string } | null {
  if (!p) return null;
  const at = p.indexOf(":");
  const kind = at < 0 ? p : p.slice(0, at);
  const detail = at < 0 ? "" : p.slice(at + 1);
  return { kind: kind === "port_busy" || kind === "key_store" ? kind : "other", detail };
}

/** The key with its middle hidden: `hek_` + dots + the last 4. */
export const masked = (key: string) => `${key.slice(0, 4)}${"•".repeat(20)}${key.slice(-4)}`;

/** AI over MCP: the server's state (the switch is the `mcp_enabled` setting, saved by the core) and the call log. */
class McpAccess {
  status = $state<McpStatus | null>(null);
  log = $state<McpLogLine[]>([]);
  busy = $state(false);

  async refresh() {
    try { this.status = await app.api.mcpStatus(); } catch { this.status = null; }
    try { this.log = await app.api.mcpReadLog(LOG_DAYS); } catch { this.log = []; }
  }

  async setEnabled(on: boolean) {
    this.busy = true;
    try {
      this.status = await app.api.mcpSetEnabled(on);
      app.settings = await app.api.getSettings();
      await this.refresh();
    } finally { this.busy = false; }
  }

  async newKey() {
    this.busy = true;
    try { await app.api.mcpNewKey(); } finally { await this.refresh(); this.busy = false; }
  }
}
export const mcp = new McpAccess();
