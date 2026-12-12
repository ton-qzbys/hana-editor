import { report } from "../hana-ui/lib/report.svelte";
import { app } from "./state.svelte";
import { inTauri } from "./api";
import { t } from "./i18n";
import { installErrorCollector, makeFacts, makeSend, mockTransport, reportReady, tauriTransport, type ReportSetup } from "./reportApp";

/** Report a problem in Editor (lib/reportApp.ts has the shared parts; docs/areas/report-problem.md). The page is the page name only
 *  (never a project, file or branch name); the errors are the uncaught ones of the window. */
export const reportSetup: ReportSetup = {
  app: "editor",
  version: () => app.version,
  page: () => String(app.page),
  labels: () => ({ app: t("report.factApp"), version: t("report.factVersion"), os: t("report.factOs"), page: t("report.factPage"), errors: t("report.factErrors") }),
};
export const reportFacts = makeFacts(reportSetup);
export const reportSend = makeSend(reportSetup, inTauri() ? tauriTransport : mockTransport);

/** The dialog and its outbox load this long after the start, so they are not part of the first paint's script (the editor's 400 kB budget,
 *  e2e/editor-core.spec.ts). The flag shows at once; a click before the dialog is loaded opens it as soon as it is. */
const HOST_DELAY_MS = 4000;

class ReportOn {
  on = $state(false);
  host = $state(false);
  start() {
    installErrorCollector();
    void reportReady(inTauri()).then((v) => (this.on = v));
    setTimeout(() => (this.host = true), HOST_DELAY_MS);
  }
  open() { this.host = true; void report.open(); }
}
export const reportOn = new ReportOn();
