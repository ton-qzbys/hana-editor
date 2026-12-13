<script lang="ts">
  import "./review1.css";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Win from "./Win.svelte";
  import { hl } from "./hl";
  import { KIND } from "./icons";

  const q = new URLSearchParams(location.search);
  const s = q.get("s") ?? "1";

  const SRC = [
    "package com.acme.order;", "", "import org.springframework.stereotype.Service;", "import org.springframework.transaction.annotation.Transactional;", "",
    "@Service", "public class OrderService {", "    private final OrderRepository repository;", "    private final PaymentClient payments;", "",
    "    public OrderService(OrderRepository repository, PaymentClient payments) {", "        this.repository = repository;", "        this.payments = payments;", "    }", "",
    "    @Transactional", "    public Order create(CreateOrderRequest request) {", "        List<OrderLine> lines = request.lines().stream()", "            .map(OrderLine::from)", "            .toList();",
    "        Order order = new Order(request.customerId(), lines);", "        payments.authorize(order.total());", "        return repository.save(order);", "    }", "",
    "    public Optional<Order> find(UUID id) {", "        return repository.findById(id);", "    }", "", "    public void cancel(UUID id) {", "        // TODO refund when paid",
  ];
  type Row = { n?: number; html: string; lens?: boolean; cls?: string; gm?: string; git?: string };
  const LENS = (u: number) => `<span class="lk hot">${u} ${u === 1 ? "usage" : "usages"}</span><span class="sepd">·</span><span class="lk hot">Run</span><span class="sepd">·</span><span class="lk hot">Test</span>`;
  function rows(o: { from?: number; to?: number; lens?: Record<number, string>; marks?: Record<number, Record<string, string>>; cur?: number; gm?: Record<number, string>; git?: Record<number, string>; cls?: Record<number, string>; after?: Record<number, string> } = {}): Row[] {
    const out: Row[] = [];
    for (let n = o.from ?? 1; n <= (o.to ?? SRC.length); n++) {
      if (o.lens?.[n]) out.push({ html: o.lens[n], lens: true });
      out.push({ n, html: hl(SRC[n - 1], o.marks?.[n]) + (o.after?.[n] ?? ""), cls: (o.cur === n ? "cur " : "") + (o.cls?.[n] ?? ""), gm: o.gm?.[n], git: o.git?.[n] });
    }
    return out;
  }
  const idx = (list: Row[], n: number) => list.findIndex((r) => r.n === n);

  // 1 explorer
  type T = { d: number; name: string; open?: boolean; folder?: boolean; ext?: string; st?: string; err?: number; sel?: boolean; compact?: boolean };
  const TREE: T[] = [
    { d: 0, name: "src/main/java/com/acme/order", folder: true, open: true, compact: true },
    { d: 1, name: "api", folder: true, open: true },
    { d: 2, name: "OrderController.java", ext: "java", st: "mod" },
    { d: 1, name: "domain", folder: true, open: true },
    { d: 2, name: "Order.java", ext: "java" }, { d: 2, name: "OrderLine.java", ext: "java" },
    { d: 1, name: "OrderRepository.java", ext: "java" },
    { d: 1, name: "OrderService.java", ext: "java", st: "mod", err: 2, sel: true },
    { d: 0, name: "src/main/resources", folder: true, open: true, compact: true },
    { d: 1, name: "application.yml", ext: "yml" }, { d: 1, name: "application-dev.properties", ext: "properties", st: "mod" },
    { d: 0, name: "src/test/java/com/acme/order", folder: true, open: true, compact: true },
    { d: 1, name: "OrderServiceTest.java", ext: "java", st: "new" },
    { d: 0, name: "web", folder: true, open: true },
    { d: 1, name: "src", folder: true, open: true },
    { d: 2, name: "page.tsx", ext: "tsx", st: "mod", err: 1 }, { d: 2, name: "api.ts", ext: "ts" },
    { d: 1, name: "next.config.js", ext: "js" }, { d: 1, name: "package.json", ext: "json" },
    { d: 0, name: "build", folder: true, st: "ign" },
    { d: 0, name: "build.gradle", ext: "gradle", st: "mod" }, { d: 0, name: "settings.gradle", ext: "gradle" },
    { d: 0, name: "Dockerfile", ext: "docker" }, { d: 0, name: ".env", ext: "env", st: "ign" }, { d: 0, name: ".gitignore", ext: "git" }, { d: 0, name: "README.md", ext: "md" },
  ];
  const mark = (st?: string) => (st === "mod" ? "M" : st === "new" ? "U" : "");

  // git graph
  type C = { l: number; msg: string; au: string; tm: string; h: string; refs?: { t: string; c: number; k?: string }[]; p: number[] };
  const COMMITS: C[] = [
    { l: 2, msg: "ORD-412: reject orders with no lines", au: "ต้นอ่อน", tm: "วันนี้ 22:41", h: "a41c9e2", refs: [{ t: "HEAD → feature/ORD-412-create-order", c: 2, k: "head" }], p: [1] },
    { l: 2, msg: "ORD-412: create order endpoint", au: "ต้นอ่อน", tm: "วันนี้ 20:15", h: "7be03d1", p: [4] },
    { l: 1, msg: "Add payment retry with backoff", au: "มีนา", tm: "เมื่อวาน 17:52", h: "c52f8a0", refs: [{ t: "feature/payment", c: 1 }, { t: "origin/feature/payment", c: 1 }], p: [3] },
    { l: 1, msg: "Add PaymentClient authorize call", au: "มีนา", tm: "เมื่อวาน 14:08", h: "19d7e63", p: [5] },
    { l: 0, msg: "Merge pull request: inventory reservation", au: "ภูมิ", tm: "12 ธ.ค. 16:30", h: "e08b214", refs: [{ t: "main", c: 0 }, { t: "origin/main", c: 0 }], p: [5, 7] },
    { l: 0, msg: "Bump Spring Boot to 3.3.5", au: "ภูมิ", tm: "11 ธ.ค. 11:02", h: "3fa91c7", p: [6] },
    { l: 0, msg: "Add OrderRepository tests", au: "ต้นอ่อน", tm: "10 ธ.ค. 19:47", h: "b6d4025", refs: [{ t: "v0.4.0", c: 0, k: "tag" }], p: [8] },
    { l: 3, msg: "Fix null customer id on create", au: "นภา", tm: "10 ธ.ค. 15:20", h: "5c1e8f9", refs: [{ t: "fix/null-customer", c: 3 }], p: [8] },
    { l: 0, msg: "Initial order model", au: "ต้นอ่อน", tm: "8 ธ.ค. 10:11", h: "d7a3b50", p: [9] },
    { l: 0, msg: "Set up Gradle multi-module build", au: "ต้นอ่อน", tm: "8 ธ.ค. 09:30", h: "0e92c6a", p: [] },
  ];
  const RH = 32, LX = (l: number) => 16 + l * 18, RY = (i: number) => RH / 2 + i * RH;
  const edges = COMMITS.flatMap((c, i) => c.p.map((pi) => {
    const x1 = LX(c.l), y1 = RY(i), x2 = LX(COMMITS[pi].l), y2 = RY(pi);
    const lane = c.l === COMMITS[pi].l ? c.l : (c.l === 0 ? COMMITS[pi].l : c.l);
    const d = x1 === x2 ? `M${x1} ${y1}V${y2}` : `M${x1} ${y1}C${x1} ${y1 + RH} ${x2} ${y2 - RH} ${x2} ${y2}`;
    return { d, lane };
  }));
  const fmt = (t: string) => t;

  // search
  const HITS = [
    { f: "PaymentClient.java", dir: "src/main/java/com/acme/order/payment", rows: [[24, "    public AuthResult ", "authorize", "(Money amount) {"], [41, "        // ", "authorize", " first, capture when the order ships"]] },
    { f: "OrderService.java", dir: "src/main/java/com/acme/order", rows: [[22, "        payments.", "authorize", "(order.total());"]], on: true },
    { f: "OrderServiceTest.java", dir: "src/test/java/com/acme/order", rows: [[31, "        verify(payments).", "authorize", "(any());"], [47, "        when(payments.", "authorize", "(any())).thenThrow(new PaymentDeclined());"], [63, "        verify(payments, never()).", "authorize", "(any());"]] },
    { f: "PaymentClientAuthorizeIntegrationTest.java", dir: "src/test/java/com/acme/order/payment/integration/contract", rows: [[18, "    void ", "authorize", "_returns_declined_when_card_is_expired() {"], [35, "        var result = client.", "authorize", "(Money.of(120, \"THB\"));"]] },
  ];
</script>

{#snippet code(list: Row[])}
  {#each list as r}
    <div class="ln {r.cls ?? ''} {r.lens ? 'lens' : ''}">
      <span class="g">{r.n ?? ""}{#if r.gm === "bp"}<i class="gm"><b class="bp"></b></i>{:else if r.gm === "bphollow"}<i class="gm"><b class="bp hollow"></b></i>{:else if r.gm === "arrow"}<i class="gm"><b class="arrowp"></b></i>{:else if r.gm === "bulb"}<i class="gm"><b class="bulb"><Icon name="spark" size="sm" /></b></i>{/if}{#if r.git}<i class="gitm {r.git}"></i>{/if}</span>
      <span class="t">{@html r.html}</span>
    </div>
  {/each}
{/snippet}

{#snippet folderIcon(name: string, open: boolean | undefined, dim: boolean)}
  {@const c = dim ? "var(--wb-folder-dim)" : /(^|\/)test/.test(name) ? "var(--wb-folder-test)" : /resources/.test(name) ? "var(--wb-folder-res)" : /^src/.test(name) ? "var(--wb-folder-src)" : "var(--wb-folder)"}
  <span class="fold" style="--fc: {c}"><svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">{#if open}<path class="fc" d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8a1.5 1.5 0 0 1 1.5 1.5V10H6.2a1.5 1.5 0 0 0-1.4 1L3 16.5z" opacity="0.65"/><path class="fc" d="M6.2 10.5H22l-2.3 7.3a1.5 1.5 0 0 1-1.4 1.1H4.6a1 1 0 0 1-.9-1.3z"/>{:else}<path class="fc" d="M3 7a2 2 0 0 1 2-2h4.2l2 2H19a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>{/if}</svg></span>
{/snippet}

{#snippet fileIcon(ext: string)}<span class="ft" style="background: {KIND[ext].c}">{KIND[ext].mark}</span>{/snippet}

{#snippet tabs(items: { name: string; ext: string; on?: boolean; mod?: boolean; err?: number }[])}
  <div class="tabs">{#each items as t}<div class="tab" class:on={t.on}>{@render fileIcon(t.ext)}<span>{t.name}</span>{#if t.mod}<span class="m">●</span>{/if}{#if t.err}<span class="e">{t.err} ข้อผิดพลาด</span>{/if}<span class="x"><Icon name="x" size="sm" /></span></div>{/each}</div>
{/snippet}

{#snippet crumbs(parts: string[])}
  <nav class="crumbs">{#each parts as p, i}{#if i}<Icon name="chevron-right" size="sm" />{/if}{#if i === parts.length - 1}<b>{p}</b>{:else}<span>{p}</span>{/if}{/each}</nav>
{/snippet}

{#snippet explorerSide()}
  <h3><span>ไฟล์ในโปรเจกต์</span><span>···</span></h3>
  <div class="tree"><i class="sbar"></i>
    {#each TREE as r}
      <div class="row {r.st ?? ''}" class:sel={r.sel} class:err={!!r.err && !r.sel} style="padding-left: calc(var(--space-2) + {r.d} * var(--w-tree-indent))">
        {#each Array(r.d) as _, g}<i class="guide" style="left: calc(var(--space-2) + {g} * var(--w-tree-indent) + 0.5rem)"></i>{/each}
        <span class="chev">{#if r.folder}<Icon name={r.open ? "chevron-down" : "chevron-right"} size="sm" />{/if}</span>
        {#if r.folder}{@render folderIcon(r.name, r.open, r.st === "ign")}{:else}{@render fileIcon(r.ext!)}{/if}
        <span class="nm">{r.name}</span>
        <span class="bd">{#if r.err}<span class="cnt">{r.err}</span>{/if}{#if r.st && r.st !== "ign"}<span class="git">{mark(r.st)}</span>{/if}</span>
      </div>
    {/each}
  </div>
{/snippet}

{#if s === "1" || s === "1b"}
  {#snippet bottomProblems()}
    <div class="bottom">
      <div class="bt"><span class="on">Problems 3</span><span>Run</span><span>Test</span><span>Terminal</span></div>
      <div class="pr"><Icon name="alert" size="sm" /><span class="hi">Cannot resolve symbol 'List'</span><span class="muted">OrderService.java : 18</span></div>
      <div class="pr"><Icon name="alert" size="sm" /><span class="hi">Missing return statement</span><span class="muted">OrderService.java : 30</span></div>
      <div class="pr"><Icon name="alert" size="sm" /><span class="hi">Property 'items' does not exist on type 'Order'</span><span class="muted">page.tsx : 12</span></div>
    </div>
  {/snippet}
  {#snippet m1()}
    {@render tabs([{ name: "OrderService.java", ext: "java", on: true, mod: true, err: 2 }, { name: "OrderController.java", ext: "java" }, { name: "application.yml", ext: "yml" }])}
    {@render crumbs(["order-service", "OrderService.java", "create(CreateOrderRequest)"])}
    <div class="code">{@render code(rows({ cur: 22, marks: { 18: { List: "m-err" } }, git: { 17: "mod", 18: "mod", 19: "mod", 22: "add" } }))}</div>
    {@render bottomProblems()}
  {/snippet}
  <Win theme={s === "1b" ? "theme-dracula" : "theme-onedark"} side={explorerSide} main={m1} />
{:else if s === "2" || s === "2b" || s === "2c"}
  {@const from = 8}
  {@const L = s === "2c" ? {} : { 15: LENS(3), 26: LENS(2), 29: LENS(0) }}
  {@const list = rows({ from, lens: s === "2c" ? {} : { 16: LENS(3), 26: LENS(2), 29: LENS(1) }, cur: s === "2c" ? 22 : 30, marks: s === "2c" ? { 22: { authorize: "m-ghost" } } : { 18: { List: "m-err" }, 22: { authorize: "m-link" } }, gm: s === "2" ? { 18: "bulb" } : {}, git: { 18: "mod", 19: "mod" } })}
  {#snippet sideTree()}{@render explorerSide()}{/snippet}
  {#snippet m2()}
    {@render tabs([{ name: "OrderService.java", ext: "java", on: true, mod: true, err: 2 }, { name: "OrderController.java", ext: "java" }])}
    {@render crumbs(["order-service", "src/main/java", "com.acme.order", "OrderService", "create(CreateOrderRequest)"])}
    <div class="sticky">{@html hl("public class OrderService {")}</div>
    <div class="code">
      {@render code(list)}
      {#if s === "2"}
        <div class="pop" style="left: calc(var(--w-line-gutter) + 2rem); top: calc(var(--line-h) * {idx(list, 18) + 1}); width: 16rem; padding: var(--space-1);">
          <div style="padding: 2px var(--space-2); border-radius: var(--radius-sm); background: var(--wb-sel); color: var(--wb-text-hi); display: flex; gap: var(--space-2); align-items:center"><Icon name="plus" size="sm" />Import 'java.util.List' <span class="kbd" style="margin-left: auto">Enter</span></div>
          <div style="padding: 2px var(--space-2)">Import 'java.awt.List'</div>
        </div>
        <div class="pop" style="left: calc(var(--w-line-gutter) + 6rem); top: calc(var(--line-h) * {idx(list, 23) + 1}); width: 25rem; padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2);">
          <code class="hi" style="font-size: var(--fs-13)">{@html hl("Order save(Order entity)")}</code>
          <span class="muted" style="font-size: var(--fs-12)">OrderRepository · org.springframework.data.repository.CrudRepository</span>
          <span style="line-height: var(--lh-prose)">Saves a given entity. Use the returned instance for further operations, as the save may have changed the entity.</span>
          <div style="border-top: 1px solid var(--wb-sel); padding-top: var(--space-2); display: flex; gap: var(--space-4); font-size: var(--fs-12)"><span><span class="m-link" style="text-decoration: none">Go to definition</span> <span class="kbd">F12</span></span><span><span class="m-link" style="text-decoration: none">Find usages</span> <span class="kbd">Shift F12</span></span></div>
        </div>
        <div class="pop" style="left: calc(var(--w-line-gutter) + 26rem); top: calc(var(--line-h) * {idx(list, 22)} + 0.125rem); padding: var(--space-1) var(--space-2); font-size: var(--fs-12); white-space: nowrap;">Go to definition · <span class="muted">PaymentClient.authorize(Money)</span></div>
      {:else if s === "2b"}
        <div class="peek" style="top: calc(var(--line-h) * {idx(list, 17) + 1})">
          <div class="pl">
            <div class="pf" style="border-bottom: 1px solid var(--wb-line)"><span class="hi">2 ไฟล์ · 3 usages</span><span class="muted" style="margin-left:auto">create(…)</span></div>
            <div class="pf">{@render fileIcon("java")}OrderController.java <span class="muted">1</span></div>
            <div class="pu on"><span>41</span><span>orderService.create(request)</span></div>
            <div class="pf">{@render fileIcon("java")}OrderServiceTest.java <span class="muted">2</span></div>
            <div class="pu"><span>28</span><span>service.create(validRequest())</span></div>
            <div class="pu"><span>52</span><span>service.create(emptyRequest())</span></div>
            <div style="margin-top:auto; padding: var(--space-2) var(--space-3); color: var(--wb-muted); font-size: var(--fs-12)"><span class="kbd">Enter</span> เปิด · <span class="kbd">Esc</span> ปิด</div>
          </div>
          <div class="pv">
            <div class="ph">{@render fileIcon("java")}<span class="hi">OrderController.java</span><span class="muted">src/main/java/com/acme/order/api</span><span style="margin-left:auto" class="btn sm ghost">เปิดไฟล์</span></div>
            <div class="code" style="flex:1">
              {#each [[38, "    @PostMapping"], [39, "    public ResponseEntity<OrderDto> create(@RequestBody CreateOrderRequest request) {"], [40, "        log.info(\"create order for {}\", request.customerId());"], [41, "        Order order = orderService.create(request);"], [42, "        return ResponseEntity.created(uri(order)).body(OrderDto.from(order));"], [43, "    }"]] as [n, t]}
                <div class="ln {n === 41 ? 'cur' : ''}"><span class="g">{n}</span><span class="t">{@html hl(t as string, n === 41 ? { create: "m-hit" } : {})}</span></div>
              {/each}
            </div>
          </div>
        </div>
      {:else}
        <div class="pop" style="left: calc(var(--w-line-gutter) + 14rem); top: calc(var(--line-h) * {idx(list, 22) + 1}); padding: var(--space-2) var(--space-3); width: 22rem; display: flex; flex-direction: column; gap: var(--space-2);">
          <span class="hi" style="display:flex; align-items:center; gap: var(--space-2)"><Icon name="alert" size="sm" />ตัวช่วย Java กำลังโหลด 60% พร้อมแล้วจะกดได้</span>
          <span style="display:block; height: 4px; border-radius: 2px; background: var(--wb-sel)"><span style="display:block; width: 60%; height: 4px; border-radius: 2px; background: var(--wb-accent)"></span></span>
          <span class="muted" style="font-size: var(--fs-12)">กำลังอ่านโปรเจกต์ Gradle ครั้งแรก ใช้เวลาราว 20 วินาที</span>
        </div>
      {/if}
    </div>
  {/snippet}
  {#snippet st2c()}
    <span class="it"><Icon name="branch" size="sm" />feature/ORD-412-create-order</span><span class="it">↑1 ↓0</span>
    <span class="it"><span class="dot warn"></span>ตัวช่วย Java กำลังโหลด 60%</span><span class="it"><span class="dot warn"></span>Java 17 (Temurin)</span><span class="sp"></span><span class="it">UTF-8</span><span class="it">LF</span><span class="it">Java</span>
  {/snippet}
  <Win side={sideTree} main={m2} status={s === "2c" ? st2c : undefined} />
{:else if s === "3" || s === "3b" || s === "3c"}
  {#snippet gitSide()}
    <h3><span>Git</span><span>···</span></h3>
    <div class="tree">
      <div class="row"><span class="chev"><Icon name="chevron-down" size="sm" /></span><span class="hi">Local</span></div>
      {#each [["main", "var(--lane-0)", false], ["feature/ORD-412-create-order", "var(--lane-2)", true], ["feature/payment", "var(--lane-1)", false], ["fix/null-customer", "var(--lane-3)", false]] as [n, c, cur]}
        <div class="row" class:sel={cur} style="padding-left: var(--space-6)"><i class="dot" style="background: {c}"></i><span class="nm">{n}</span>{#if cur}<span class="bd muted">ตอนนี้</span>{/if}</div>
      {/each}
      <div class="row"><span class="chev"><Icon name="chevron-right" size="sm" /></span><span class="hi">Remote</span><span class="bd muted">5</span></div>
      <div class="row"><span class="chev"><Icon name="chevron-down" size="sm" /></span><span class="hi">Tags</span></div>
      <div class="row" style="padding-left: var(--space-6)"><span class="ref tag">v0.4.0</span></div>
      <div class="row" style="padding-left: var(--space-6)"><span class="ref tag">v0.3.2</span></div>
      <div class="row"><span class="chev"><Icon name="chevron-down" size="sm" /></span><span class="hi">Stash</span></div>
      <div class="row" style="padding-left: var(--space-6)"><span class="nm muted">WIP: retry config · 2 ชม. ก่อน</span></div>
    </div>
  {/snippet}
  {#snippet gitbar(active: string)}
    <div class="gt">
      {#each ["Fetch", "Pull", "Push"] as b}<span class="btn">{b}</span>{/each}<span class="vr"></span>
      {#each ["Branch", "Merge", "Rebase", "Stash", "Cherry-pick"] as b}<span class="btn" class:pri={b === active}>{b}</span>{/each}
      <span style="margin-left:auto" class="muted">ทุกสาขา · 124 commits ▾</span>
    </div>
  {/snippet}
  {#snippet graph(selected: number, withDetail: boolean)}
    <div class="gwrap">
      <div class="glist">
        <div class="gh"><span style="width:7.5rem">กราฟ</span><span class="grow">ข้อความ</span><span style="width:7rem">ผู้เขียน</span><span style="width:5.5rem; text-align:right">เวลา (เวลาไทย)</span><span style="width:4.5rem; text-align:right">Hash</span></div>
        {#each COMMITS as c, i}
          <div class="gr" class:sel={i === selected}>
            <span class="gg"></span>
            <span class="msg">{#each c.refs ?? [] as r}<span class="ref c{r.c} {r.k ?? ''}" class:drop={s === '3b' && r.t === 'main'}>{#if r.k === "tag"}<Icon name="pin" size="sm" />{/if}{r.t}</span>{/each}<span class="hi">{c.msg}</span></span>
            <span class="au">{c.au}</span><span class="tm">{c.tm}</span><span class="hs">{c.h}</span>
          </div>
        {/each}
        <svg class="gsvg" width="120" height={COMMITS.length * RH}>
          {#each edges as e}<path d={e.d} class="l{e.lane}" />{/each}
          {#each COMMITS as c, i}<circle cx={LX(c.l)} cy={RY(i)} r="5" class="l{c.l}" />{/each}
        </svg>
        {#if s === "3b"}
          <div class="ref c1 drag" style="left: 11rem; top: 11.3rem; background: var(--wb-side); padding: var(--space-1) var(--space-3); height: 1.75rem"><Icon name="branch" size="sm" />feature/payment <span class="muted">→ main</span></div>
          <div class="card" style="left: 18rem; top: 12.5rem; width: 30rem;">
            <h4>Merge <span class="ref c1">feature/payment</span> เข้า <span class="ref c0">main</span></h4>
            <div class="stat">
              <div class="box"><b>2</b><span class="muted">commits ที่จะเข้ามา</span></div>
              <div class="box"><b>7</b><span class="muted">ไฟล์ · <span class="pm"><span class="a">+142</span> <span class="d">−31</span></span></span></div>
              <div class="box warn"><b>1</b><span class="muted">จุดที่น่าจะขัดแย้ง</span></div>
            </div>
            <div style="display:flex; flex-direction:column; gap: var(--space-1)">
              <span class="muted" style="font-size: var(--fs-12)">commits ที่จะเข้ามา</span>
              <span class="hi"><i class="dot" style="background: var(--lane-1)"></i> Add payment retry with backoff <span class="muted">· มีนา</span></span>
              <span class="hi"><i class="dot" style="background: var(--lane-1)"></i> Add PaymentClient authorize call <span class="muted">· มีนา</span></span>
              <span class="muted" style="font-size: var(--fs-12); margin-top: var(--space-1)">ไฟล์ที่น่าจะขัดแย้ง</span>
              <span class="hi" style="display:flex; align-items:center; gap: var(--space-2)"><Icon name="alert" size="sm" />OrderService.java <span class="muted">· แก้ทั้งสองฝั่งที่บรรทัด 22-24</span></span>
            </div>
            <div style="display:flex; gap: var(--space-2); align-items:center">
              <span class="btn pri">Merge</span><span class="btn">Rebase แทน</span><span class="btn ghost">ยกเลิก</span>
              <span class="muted" style="margin-left:auto; font-size: var(--fs-12)">ยังไม่เปลี่ยนอะไรจนกว่าจะกด</span>
            </div>
          </div>
        {/if}
      </div>
      {#if withDetail}
        <aside class="gdet">
          <div style="padding: var(--space-3) var(--space-4); display:flex; flex-direction:column; gap: var(--space-1); border-bottom: 1px solid var(--wb-line)">
            <h4>ORD-412: create order endpoint</h4>
            <span class="muted" style="font-size: var(--fs-12)">ต้นอ่อน · วันนี้ 20:15 · 7be03d1</span>
          </div>
          <div class="sect">ไฟล์ที่เปลี่ยน 3</div>
          <div class="fl sel">{@render fileIcon("java")}<span class="grow nm">OrderController.java</span><span class="pm"><span class="a">+18</span> <span class="d">−2</span></span></div>
          <div class="fl">{@render fileIcon("java")}<span class="grow nm">OrderService.java</span><span class="pm"><span class="a">+24</span> <span class="d">−6</span></span></div>
          <div class="fl">{@render fileIcon("java")}<span class="grow nm">CreateOrderRequest.java</span><span class="pm"><span class="a">+9</span></span></div>
          <div class="sect" style="margin-top: var(--space-2)">OrderController.java</div>
          <div style="overflow:hidden; background: var(--wb-bg)">
            {#each [["", 36, "    @PostMapping"], ["", 37, "    public ResponseEntity<OrderDto> create("], ["del", 38, "        @RequestBody Order order) {"], ["add", 38, "        @Valid @RequestBody CreateOrderRequest request) {"], ["add", 39, "        Order order = orderService.create(request);"], ["", 40, "        return ResponseEntity.ok(OrderDto.from(order));"], ["", 41, "    }"]] as [k, n, t]}
              <div class="dl {k}"><span class="dn">{n}</span><span class="dc">{@html hl(t as string)}</span></div>
            {/each}
          </div>
        </aside>
      {/if}
    </div>
  {/snippet}
  {#snippet conflict()}
    <div class="gt" style="gap: var(--space-3)">
      <span class="hi" style="display:flex; align-items:center; gap: var(--space-2)"><Icon name="alert" size="sm" />ขัดแย้ง 2 จุด · แก้แล้ว 1</span>
      <span class="btn sm"><Icon name="chevron-up" size="sm" />จุดก่อนหน้า</span><span class="btn sm"><Icon name="chevron-down" size="sm" />จุดถัดไป</span>
      <span style="margin-left:auto" class="btn sm">ใช้ theirs ทั้งไฟล์</span><span class="btn sm">ใช้ ours ทั้งไฟล์</span><span class="btn pri">บันทึกว่าแก้แล้ว</span>
    </div>
    <div class="cf">
      <div class="cfc">
        <div class="cfh"><span class="ref c1">feature/payment</span><span class="muted">theirs · ที่กำลังเข้ามา</span></div>
        <div class="code">
          {#each [[16, "    public Order create(CreateOrderRequest request) {"], [21, "        Order order = new Order(request.customerId(), lines);"]] as [n, t]}<div class="ln"><span class="g">{n}</span><span class="t">{@html hl(t as string)}</span></div>{/each}
          <div class="blk theirs"><div class="bh"><b class="hi">จุดที่ 1</b><span class="btn sm ok" style="margin-left:auto">ใช้อันนี้ →</span></div>
            <div class="ln"><span class="g">22</span><span class="t">{@html hl("        payments.authorize(order.total(), request.currency());")}</span></div></div>
          <div class="blk theirs"><div class="bh"><b class="hi">จุดที่ 2</b><span class="btn sm ok" style="margin-left:auto">ใช้อันนี้ →</span></div>
            <div class="ln"><span class="g">23</span><span class="t">{@html hl("        return retry.run(() -> repository.save(order));")}</span></div></div>
          <div class="ln"><span class="g">24</span><span class="t">{@html hl("    }")}</span></div>
        </div>
      </div>
      <div class="cfc" style="flex: 1.15 1 0">
        <div class="cfh"><span class="hi">ผลลัพธ์</span><span class="muted">ไฟล์ที่จะบันทึก</span></div>
        <div class="code">
          {#each [[16, "    public Order create(CreateOrderRequest request) {"], [21, "        Order order = new Order(request.customerId(), lines);"]] as [n, t]}<div class="ln"><span class="g">{n}</span><span class="t">{@html hl(t as string)}</span></div>{/each}
          <div class="blk res"><div class="bh"><b class="hi">จุดที่ 1 · แก้แล้ว</b><span class="muted">ใช้ของ theirs</span><span class="btn sm ghost" style="margin-left:auto">เลิกทำ</span></div>
            <div class="ln"><span class="g">22</span><span class="t">{@html hl("        payments.authorize(order.total(), request.currency());")}</span></div></div>
          <div class="blk open"><div class="bh"><b class="hi">จุดที่ 2 · ยังไม่เลือก</b><span style="margin-left:auto; display:flex; gap: var(--space-1)"><span class="btn sm">Theirs</span><span class="btn sm">Ours</span><span class="btn sm hot">ใช้ทั้งสอง</span></span></div>
            <div class="ln"><span class="g"></span><span class="t muted" style="font-family: var(--font-ui)">เลือกจากสองฝั่ง หรือพิมพ์แก้ตรงนี้ได้เลย</span></div></div>
          <div class="ln"><span class="g">24</span><span class="t">{@html hl("    }")}</span></div>
        </div>
      </div>
      <div class="cfc">
        <div class="cfh"><span class="ref c0">main</span><span class="muted">ours · ที่มีอยู่แล้ว</span></div>
        <div class="code">
          {#each [[16, "    public Order create(CreateOrderRequest request) {"], [21, "        Order order = new Order(request.customerId(), lines);"]] as [n, t]}<div class="ln"><span class="g">{n}</span><span class="t">{@html hl(t as string)}</span></div>{/each}
          <div class="blk ours"><div class="bh"><b class="hi">จุดที่ 1</b><span class="btn sm" style="margin-left:auto">← ใช้อันนี้</span></div>
            <div class="ln"><span class="g">22</span><span class="t">{@html hl("        payments.authorize(order.total());")}</span></div></div>
          <div class="blk ours"><div class="bh"><b class="hi">จุดที่ 2</b><span class="btn sm ok" style="margin-left:auto">← ใช้อันนี้</span></div>
            <div class="ln"><span class="g">23</span><span class="t">{@html hl("        audit.record(\"order.created\", order.id());")}</span></div>
            <div class="ln"><span class="g">24</span><span class="t">{@html hl("        return repository.save(order);")}</span></div></div>
          <div class="ln"><span class="g">25</span><span class="t">{@html hl("    }")}</span></div>
        </div>
      </div>
    </div>
  {/snippet}
  {#snippet m3()}
    {#if s === "3c"}
      {@render tabs([{ name: "Git graph", ext: "git" }, { name: "OrderService.java · ขัดแย้ง", ext: "java", on: true, err: 1 }])}
      {@render conflict()}
    {:else}
      {@render tabs([{ name: "Git graph", ext: "git", on: true }, { name: "OrderService.java", ext: "java" }])}
      {@render gitbar(s === "3b" ? "Merge" : "")}
      {@render graph(s === "3b" ? -1 : 1, s !== "3b")}
    {/if}
  {/snippet}
  {#snippet st3()}
    <span class="it"><Icon name="branch" size="sm" />{s === "3c" ? "main · กำลัง merge feature/payment" : "feature/ORD-412-create-order"}</span><span class="it">↑1 ↓0</span>{#if s === "3c"}<span class="it"><span class="dot warn"></span>ขัดแย้ง 1 ไฟล์</span>{/if}<span class="sp"></span><span class="it">Fetch ล่าสุด 2 นาทีที่แล้ว</span>
  {/snippet}
  <Win rail="git" main={m3} status={st3} />
{:else if s === "4"}
  {@const list = rows({ from: 8, to: 30, cur: 22, marks: { 9: { payments: "m-hit" }, 13: { payments: "m-hit" }, 22: { authorize: "m-hit" } } })}
  {#snippet side4()}
    <h3><span>ค้นหา</span><span>···</span></h3>
    <div class="sbox">
      <div class="sin"><Icon name="search" size="sm" /><span class="grow">authorize</span><span class="muted" style="font-size: var(--fs-12)">7 ผล</span></div>
      <div class="pills">
        <span class="pill"><b style="font-weight: var(--fw-semibold)">Aa</b> ตัวพิมพ์</span>
        <span class="pill on"><b style="font-weight: var(--fw-semibold)">ab</b> ทั้งคำ<span class="tip">Whole word · เปิดอยู่</span></span>
        <span class="pill"><b style="font-weight: var(--fw-semibold)">.*</b> Regex</span>
      </div>
      <div class="sum"><Icon name="check" size="sm" />ไม่สนตัวพิมพ์เล็กใหญ่ · ตรงทั้งคำ · ทั้งโปรเจกต์</div>
      <div class="sum" style="color: var(--wb-text)"><Icon name="chevron-right" size="sm" />แทนที่ · ขอบเขตไฟล์</div>
    </div>
    <div class="sect" style="margin-top: var(--space-3)">7 ผลใน 4 ไฟล์</div>
    <div class="res" style="flex:1; overflow:hidden">
      {#each HITS as h}
        <div class="fh">{@render fileIcon("java")}<span class="nm" style="overflow:hidden; text-overflow:ellipsis; white-space:nowrap; flex: none; max-width: 60%">{h.f}</span><span class="muted" style="font-size: var(--fs-12); flex: 1; min-width: 0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap">{h.dir}</span><span class="chip" style="background: var(--wb-sel); color: var(--wb-text-hi)">{h.rows.length}</span></div>
        {#each h.rows as [n, a, m, b]}
          <div class="hitr" class:on={h.on}><span class="lnn">{n}</span><span class="ls">{a}<mark>{m}</mark>{b}</span></div>
        {/each}
      {/each}
    </div>
  {/snippet}
  {#snippet m4()}
    {@render tabs([{ name: "OrderService.java", ext: "java", on: true, mod: true }])}
    {@render crumbs(["order-service", "OrderService.java"])}
    <div class="code"><i class="sbar" style="top: 2rem; height: 9rem; right: 3px"></i>{@render code(list)}</div>
  {/snippet}
  <Win rail="search" side={side4} sideWide main={m4} />
{:else if s === "5" || s === "5b" || s === "5c"}
  {@const list = rows({ from: 14, to: 30, cur: 22, cls: { 22: "cur", 23: "cur", 24: "cur" } })}
  {#snippet m5()}
    {@render tabs([{ name: "OrderService.java", ext: "java", on: true, mod: true }, { name: "OrderController.java", ext: "java" }])}
    {@render crumbs(["order-service", "OrderService.java", "cancel(UUID)"])}
    <div class="code"><i class="sbar" style="top: 2rem; height: 9rem; right: 3px"></i>{@render code(list)}</div>
  {/snippet}
  {#snippet right5()}
    <aside class="right" style="width: 28rem">
      <i class="resz"></i>
      <div class="rh">
        <span class="ttl"><Icon name="spark" size="sm" />{s === "5c" ? "แชทใหม่" : "ยกเลิกออเดอร์ที่ชำระแล้ว"}<Icon name="chevron-down" size="sm" /></span>
        <span class="btn sm"><Icon name="plus" size="sm" />New chat</span><Icon name="x" size="sm" />
      </div>
      <div class="rsub"><span class="chip" style="border-color: var(--wb-sel); color: var(--wb-text)"><i class="dot"></i>Harness · ทำงานอยู่</span><span class="chip" style="border-color: var(--wb-sel); color: var(--wb-text-hi)">Claude Sonnet 5.5<Icon name="chevron-down" size="sm" /></span><span class="muted" style="margin-left:auto; font-size: var(--fs-12)">{s === "5c" ? "0 ข้อความ" : "6 ข้อความ"}</span></div>
      {#if s === "5c"}
        <div class="msgs" style="justify-content:center">
          <div style="text-align:center; display:flex; flex-direction:column; gap: var(--space-2); align-items:center; margin-bottom: var(--space-3)"><span style="color: var(--wb-accent)"><Icon name="spark" size="lg" /></span><span class="hi" style="font-size: var(--fs-16); font-weight: var(--fw-medium)">แชทใหม่ ยังไม่มีข้อความ</span><span class="muted">แชทก่อนหน้าเก็บไว้ในรายการแล้ว เปิดกลับมาได้จากชื่อด้านบน</span></div>
          <div class="sug">
            <span class="sc"><Icon name="spark" size="sm" />อธิบาย OrderService.create ทีละขั้น</span>
            <span class="sc"><Icon name="spark" size="sm" />เขียน unit test ให้ OrderService</span>
            <span class="sc"><Icon name="spark" size="sm" />หาจุดที่อาจเกิด NullPointerException ในไฟล์นี้</span>
          </div>
        </div>
      {:else}
        <div class="msgs">
          <div class="um">สรุป OrderService ให้หน่อย</div>
          <div class="errrow"><Icon name="alert" size="sm" /><span class="grow">Harness ตอบไม่ได้: โมเดลไม่ตอบภายใน 60 วินาที</span><span class="btn sm">ลองใหม่</span></div>
          <div class="um">เพิ่มเมธอด cancel ที่คืนเงินถ้าชำระแล้ว</div>
          <div class="am">ได้เลย ผมดูจาก <code>OrderService</code> แล้ว เพิ่ม <code>cancel</code> ได้แบบนี้ โดยเรียก <code>payments.refund</code> เฉพาะตอนที่ออเดอร์ชำระแล้ว:
            <div class="cb">
              <div class="cbh">{@render fileIcon("java")}<span class="grow">OrderService.java · บรรทัด 29-36</span><span class="btn sm pri">Apply to file</span><span class="btn sm">Copy</span></div>
              <pre>{@html [hl("    public void cancel(UUID id) {"), hl("        Order order = repository.findById(id)"), hl("            .orElseThrow(OrderNotFound::new);"), hl("        if (order.isPaid()) {"), hl("            payments.refund(order.paymentId());"), hl("        }"), hl("        order.cancel();")].join("\n")}<span class="caret"></span></pre>
            </div>
          </div>
        </div>
      {/if}
      <div class="composer">
        <span class="chip" style="border-color: var(--wb-sel); color: var(--wb-text); align-self:flex-start">{@render fileIcon("java")}OrderService.java · บรรทัด 22-24</span>
        <span class="muted">{s === "5c" ? "ถามเกี่ยวกับ OrderService.java…" : "พิมพ์ข้อความถึง Hana…"}</span>
        <div style="display:flex; align-items:center; gap: var(--space-2)"><Icon name="paperclip" size="sm" /><span class="muted" style="font-size: var(--fs-12)">Enter ส่ง · Shift Enter ขึ้นบรรทัดใหม่</span><span class="btn sm" style="margin-left:auto">{#if s === "5"}<Icon name="stop" size="sm" />หยุด{:else}<Icon name="send" size="sm" />ส่ง{/if}</span></div>
      </div>
      {#if s === "5b"}
        <div class="sesl">
          <div class="sin" style="border-color: var(--wb-sel); margin: var(--space-1)"><Icon name="search" size="sm" /><span class="muted grow">ค้นหา session</span></div>
          {#each [["ยกเลิกออเดอร์ที่ชำระแล้ว", "ตอนนี้", "6", true], ["อธิบาย PaymentClient retry", "เมื่อวาน 16:20", "12", false], ["เขียน test ให้ OrderService", "12 ธ.ค. 21:05", "8", false], ["แก้ N+1 ใน OrderRepository", "10 ธ.ค. 14:30", "14", false], ["ทำไม Gradle build ช้า", "9 ธ.ค. 10:12", "4", false]] as [t, tm, c, on]}
            <div class="ses" class:on={on}><span class="l1">{#if on}<Icon name="check" size="sm" />{/if}<span class="grow nm" style="overflow:hidden; text-overflow:ellipsis; white-space:nowrap">{t}</span><Icon name="trash" size="sm" /></span><span class="l2">{tm} · {c} ข้อความ</span></div>
          {/each}
          <div style="border-top: 1px solid var(--wb-sel); margin-top: var(--space-1); padding: var(--space-2) var(--space-1) var(--space-1)"><span class="btn pri"><Icon name="plus" size="sm" />New chat</span></div>
        </div>
      {/if}
    </aside>
  {/snippet}
  <Win side={explorerSide} main={m5} right={right5} />
{:else if s === "6"}
  {@const list = rows({ from: 8, to: 30, cur: 22, cls: { 22: "pause" }, gm: { 18: "bp", 22: "arrow", 23: "bp" }, git: {}, after: { 18: '<span class="m-val">lines = [OrderLine@a41, OrderLine@a42]</span>', 21: '<span class="m-val">order = Order@7f3 {customerId=1042}</span>' } })}
  {#snippet side6()}
    <h3><span>Debug · order-service</span><span>···</span></h3>
    <div class="sect"><Icon name="chevron-down" size="sm" />Variables</div>
    {#each [["request", "CreateOrderRequest[customerId=1042, lines=2]"], ["lines", "ArrayList (size = 2)"], ["order", "Order@7f3"], ["this.payments", "PaymentClient@2b1"]] as [n, v]}
      <div class="vrow"><Icon name="chevron-right" size="sm" /><span class="vn">{n}</span><span class="vv" style="overflow:hidden; text-overflow:ellipsis">{v}</span></div>
    {/each}
    <div class="sect"><Icon name="chevron-down" size="sm" />Watch<span style="margin-left:auto"><Icon name="plus" size="sm" /></span></div>
    <div class="vrow"><span class="vn">order.total()</span><span class="vv">฿ 1,240.00</span></div>
    <div class="vrow"><span class="vn">lines.size()</span><span class="vv">2</span></div>
    <div class="vrow"><span class="vn">request.customerId() == null</span><span class="vv" style="color: var(--wb-add)">false</span></div>
    <div class="sect"><Icon name="chevron-down" size="sm" />Call stack</div>
    <div class="frame on"><Icon name="arrow-right" size="sm" /><span>OrderService.create</span><span class="muted">OrderService.java:22</span></div>
    <div class="frame"><span style="width: 1rem"></span><span>OrderController.create</span><span class="muted">OrderController.java:41</span></div>
    <div class="frame"><span style="width: 1rem"></span><span class="muted">DispatcherServlet.doDispatch · 12 เฟรมของ framework</span></div>
    <div class="sect"><Icon name="chevron-down" size="sm" />Breakpoints<span style="margin-left:auto" class="chip" style:background="var(--wb-sel)">2</span></div>
    <div class="vrow"><b class="bp" style="width: 0.625rem; height: 0.625rem"></b><span class="vn">OrderService.java:18</span></div>
    <div class="vrow"><b class="bp" style="width: 0.625rem; height: 0.625rem"></b><span class="vn">OrderService.java:23</span><span class="vt">เงื่อนไข order.total() &gt; 1000</span></div>
  {/snippet}
  {#snippet m6()}
    {@render tabs([{ name: "OrderService.java", ext: "java", on: true }, { name: "OrderController.java", ext: "java" }])}
    {@render crumbs(["order-service", "OrderService.java", "create(CreateOrderRequest)"])}
    <div class="dbgbar">
      <span class="db go"><Icon name="play" size="sm" />Continue <span class="kbd">F5</span></span>
      <span class="db"><Icon name="arrow-right" size="sm" />Step over <span class="kbd">F10</span></span>
      <span class="db"><Icon name="arrow-down" size="sm" />Step into <span class="kbd">F11</span></span>
      <span class="db"><Icon name="arrow-up" size="sm" />Step out <span class="kbd">Shift F11</span></span>
      <span class="db st"><Icon name="stop" size="sm" />Stop <span class="kbd">Shift F5</span></span>
    </div>
    <div class="code"><i class="sbar" style="top: 2rem; height: 9rem; right: 3px"></i>{@render code(list)}</div>
  {/snippet}
  {#snippet st6()}
    <span class="it"><Icon name="branch" size="sm" />feature/ORD-412-create-order</span><span class="it"><span class="dot warn"></span>Debug · หยุดที่ OrderService.java:22</span><span class="it"><span class="dot"></span>order-service :8081</span><span class="sp"></span><span class="it">Java 17 (Temurin)</span>
  {/snippet}
  <Win rail="run" side={side6} sideWide main={m6} status={st6} />
{/if}
