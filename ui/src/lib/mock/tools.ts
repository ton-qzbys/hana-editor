import type { EditorError, EventName, EventPayloads, HttpFile, HttpSend } from "../contract";
import { FILES } from "./demo";

/** The browser mock of lane B6 (project tools). Its own chunk: loaded only when the Project tools view asks. */
const J = "src/main/java/com/acme/order";
const fail = (kind: EditorError["kind"], detail?: string): Promise<never> => Promise.reject({ kind, detail } satisfies EditorError);

export const listEndpoints = async () => [
  { service_id: "order-service", service_name: "order-service", method: "GET", path: "/api/orders/{id}", file: `${J}/api/OrderController.java`, line: 22, handler: "get" },
  { service_id: "order-service", service_name: "order-service", method: "POST", path: "/api/orders", file: `${J}/api/OrderController.java`, line: 29, handler: "create" },
];

export const httpFiles = async (): Promise<HttpFile[]> => Object.keys(FILES).filter((k) => k.endsWith(".http")).map((path) => ({
  path,
  requests: [...FILES[path].matchAll(/^###\s*(.*)\n(?:.*\n)*?(GET|POST|PUT|DELETE|PATCH)\s+(\S+)/gm)].map((m, index) => ({ index, name: m[1] || `${m[2]} ${m[3]}`, method: m[2], url: m[3], line: FILES[path].slice(0, m.index! + m[0].lastIndexOf(m[2])).split("\n").length })),
}));

export async function httpSend(req: HttpSend) {
  const text = req.text ?? FILES[req.path ?? ""] ?? "";
  const blocks = req.text ? [text] : text.split(/^###.*$/m).slice(1);
  const block = blocks[req.index ?? 0] ?? "";
  const names = [...new Set([...block.matchAll(/\{\{\s*([^}\s]+)\s*\}\}/g)].map((m) => m[1]).filter((n) => !["baseUrl", "port", "host"].includes(n)))];
  const own = new Set([...text.matchAll(/^@(\w+)\s*=/gm)].map((m) => m[1]));
  const need = names.filter((n) => !own.has(n));
  if (need.length) return fail("internal", `engine.httpVars:${need.join(", ")}`);
  await new Promise((r) => setTimeout(r, 120));
  const [method, url] = ((block.match(/^(GET|POST|PUT|DELETE|PATCH)\s+(\S+)/m) ?? [])[0] ?? "GET /").split(/\s+/);
  const body = JSON.stringify({ id: 42, customerId: 7, status: "CREATED", items: [{ productId: 1, qty: 1 }] });
  const post = method === "POST";
  return { method, url: url.replace("{{baseUrl}}", "http://localhost:8081"), status: post ? 201 : 200, status_text: post ? "Created" : "OK", headers: [{ name: "content-type", value: "application/json" }, { name: "content-length", value: String(body.length) }], body, size: body.length, truncated: false, millis: 37 };
}

export const gradleTasks = async () => [
  { name: "bootRun", group: "Application", description: "Runs this project as a Spring Boot application." },
  { name: "bootJar", group: "Build", description: "Assembles an executable jar archive." },
  { name: "build", group: "Build", description: "Assembles and tests this project." },
  { name: "clean", group: "Build", description: "Deletes the build directory." },
  { name: "test", group: "Verification", description: "Runs the test suite." },
  { name: "dependencies", group: "Help", description: "Displays all dependencies declared in the project." },
];

export async function runGradleTask(serviceId: string, task: string, n: number, emit: <E extends EventName>(name: E, payload: EventPayloads[E]) => void) {
  const run_id = `run-${n}`;
  [`> Task :${serviceId}:${task}`, "BUILD SUCCESSFUL in 2s"].forEach((text, i) => window.setTimeout(() => emit("run_output", { run_id, lines: [{ level: "plain", text }], exited: null }), 30 * (i + 1)));
  window.setTimeout(() => emit("run_output", { run_id, lines: [], exited: 0 }), 120);
  return { run_id };
}
