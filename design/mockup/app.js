// Mockup behaviour for dclean. Renders the views from data.js; no framework.
(() => {
  const D = window.DCLEAN;
  const $ = (s, root = document) => root.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];
  const fill = (key, html) => $$(`[data-fill="${key}"]`).forEach((el) => (el.innerHTML = html));
  document.documentElement.classList.add("js");

  const fmt = (mib) => {
    if (mib >= 1024) return `${(mib / 1024).toFixed(1)} GiB`;
    if (mib >= 1) return `${mib.toFixed(1)} MiB`;
    return `${Math.max(1, Math.round(mib * 1024))} KiB`;
  };
  const pct = (part, whole) => `${Math.round((part / whole) * 100)}%`;
  const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const rule = (id) => D.rules[id];
  const ecoOf = (id) => rule(id)[5];
  const ecoVar = (eco) => `var(${D.ecosystems[eco].token})`;
  const safetyVar = { safe: "var(--color-ok)", caution: "var(--color-accent)", dangerous: "var(--color-bad)" };
  const safetyName = { safe: "Safe", caution: "Caution", dangerous: "Dangerous" };
  const chip = (s) => `<span class="chip chip--${s === "dangerous" ? "danger" : s} chip--static">${safetyName[s]}</span>`;
  const swatch = (eco) => `<span class="swatch" style="background:${ecoVar(eco)}"></span>`;
  const pathHtml = (p) => {
    const i = p.lastIndexOf("/");
    return `<span class="path">${esc(p.slice(0, i + 1))}<b>${esc(p.slice(i + 1))}</b></span>`;
  };
  const proof = (id) => {
    const r = rule(id);
    return r[2].length
      ? `<span class="proof">next to <span class="measured">${esc(r[2].join(" or "))}</span></span>`
      : `<span class="proof">tool cache</span>`;
  };

  // Totals
  const artifactMiB = Object.values(D.ruleTotals).reduce((a, r) => a + r.mib, 0);
  const cacheMiB = D.caches.reduce((a, c) => a + c[0], 0);
  fill("reclaim", ((artifactMiB + cacheMiB) / 1024).toFixed(1));
  fill("artifact-total", fmt(artifactMiB));
  fill("cache-total", fmt(cacheMiB));

  // Tabs; the current tab lives in the URL hash
  const views = $$(".view");
  const showTab = () => {
    const id = (location.hash || "#overview").slice(1);
    const target = views.find((v) => v.id === id) ? id : "overview";
    views.forEach((v) => v.classList.toggle("is-active", v.id === target));
    $$(".tab").forEach((t) => (t.dataset.tab === target ? t.setAttribute("aria-current", "page") : t.removeAttribute("aria-current")));
    if (target === "explorer") drawTreemap();
  };
  window.addEventListener("hashchange", showTab);

  const radio = (group, onPick) =>
    $$(`[${group}]`).forEach((b) =>
      b.addEventListener("click", () => {
        $$(`[${group}]`, b.parentElement).forEach((x) => x.setAttribute("aria-checked", String(x === b)));
        onPick(b.getAttribute(group));
      }),
    );

  // Overview: disk
  const v = D.scan.volume;
  const diskParts = [
    ["Build artifacts", artifactMiB / 1024, "var(--color-accent)"],
    ["Tool caches", cacheMiB / 1024, "var(--color-cool)"],
    ["Other used", v.usedGiB - (artifactMiB + cacheMiB) / 1024, "var(--mark-other)"],
    ["Free", v.freeGiB, "var(--mark-free)"],
  ];
  const diskTotal = diskParts.reduce((a, p) => a + p[1], 0);
  $('[data-chart="disk"]').innerHTML = diskParts.map(([n, g, c]) => `<span style="flex:${g};background:${c}" title="${n}: ${g.toFixed(1)} GiB"></span>`).join("");
  $('[data-legend="disk"]').innerHTML = diskParts
    .map(([n, g, c]) => `<li><span class="swatch" style="background:${c}"></span>${n}<span class="measured">${g.toFixed(1)} GiB</span><span class="pct measured">${pct(g, diskTotal)}</span></li>`)
    .join("");

  // Overview: safety
  const bySafety = { safe: 0, caution: 0, dangerous: 0 };
  Object.entries(D.ruleTotals).forEach(([id, r]) => (bySafety[rule(id)[1]] += r.mib));
  D.caches.forEach((c) => (bySafety[c[1]] += c[0]));
  $('[data-chart="safety"]').innerHTML = Object.entries(bySafety)
    .filter(([, m]) => m > 0)
    .map(([s, m]) => `<span style="flex:${m};background:${safetyVar[s]}" title="${safetyName[s]}: ${fmt(m)}"></span>`)
    .join("");
  const safetyText = { safe: "comes back by itself", caution: "large download or local state", dangerous: "can lose data" };
  $('[data-legend="safety"]').innerHTML = Object.entries(bySafety)
    .map(([s, m]) => `<li><span class="swatch" style="background:${safetyVar[s]}"></span>${safetyName[s]}&nbsp;<span class="muted">${safetyText[s]}</span><span class="measured">${m ? fmt(m) : "none"}</span></li>`)
    .join("");

  // Overview: ecosystems
  const ecoTotals = () => {
    const t = {};
    Object.keys(D.ecosystems).forEach((e) => (t[e] = { art: 0, cache: 0 }));
    Object.entries(D.ruleTotals).forEach(([id, r]) => (t[ecoOf(id)].art += r.mib));
    D.caches.forEach((c) => (t[ecoOf(c[2])].cache += c[0]));
    return t;
  };
  const drawEco = (scope) => {
    const t = ecoTotals();
    const val = (e) => (scope === "artifacts" ? t[e].art : scope === "caches" ? t[e].cache : t[e].art + t[e].cache);
    const rows = Object.keys(t).filter((e) => val(e) > 0).sort((a, b) => val(b) - val(a));
    const max = Math.max(...rows.map(val));
    const sum = rows.reduce((s, x) => s + val(x), 0);
    $('[data-chart="eco"]').innerHTML =
      rows
        .map((e) => {
          const a = scope === "caches" ? 0 : t[e].art;
          const c = scope === "artifacts" ? 0 : t[e].cache;
          return `<div class="bar-row">
            <span class="bar-row__label">${swatch(e)}${D.ecosystems[e].name}</span>
            <span class="bar-row__track">
              ${a ? `<span style="width:${(a / max) * 100}%;background:${ecoVar(e)}" title="In projects: ${fmt(a)}"></span>` : ""}
              ${c ? `<span class="is-cache" style="width:${(c / max) * 100}%;background:${ecoVar(e)}" title="In tool caches: ${fmt(c)}"></span>` : ""}
            </span>
            <span class="measured">${fmt(val(e))}</span>
            <span class="muted">${pct(val(e), sum)}</span>
          </div>`;
        })
        .join("") +
      (scope === "all" ? `<div class="bars__key"><span><i class="key-solid"></i>In projects</span><span><i class="key-faint"></i>In tool caches</span></div>` : "");
  };
  radio("data-eco-scope", drawEco);
  drawEco("all");

  // Overview: largest items
  const everything = [...D.artifacts.map((a) => [...a, "artifact"]), ...D.caches.map((c) => [...c, "cache"])].sort((a, b) => b[0] - a[0]);
  fill(
    "largest",
    everything
      .slice(0, 6)
      .map(
        ([m, s, id, p, kind]) => `<tr>
          <td class="num measured">${fmt(m)}</td>
          <td><span class="rule-cell">${swatch(ecoOf(id))}${rule(id)[0]}</span></td>
          <td>${chip(s)}</td>
          <td>${pathHtml(p)}</td>
          <td class="act"><a class="btn btn--sm" href="#${kind === "cache" ? "caches" : "cleanup"}">Review</a></td>
        </tr>`,
      )
      .join(""),
  );

  // Explorer
  const children = D.children.map(([name, mib]) => {
    const arts = D.artifacts.filter((a) => a[3].startsWith(`${D.scan.root}/${name}/`)).sort((x, y) => y[0] - x[0]);
    const clean = arts.reduce((s, a) => s + a[0], 0);
    return { name, mib, clean, eco: arts.length ? ecoOf(arts[0][2]) : null };
  });
  let colorBy = "cleanable";
  let artifactsOnly = false;
  let currentFolder = children[0].name;

  const squarify = (items, x, y, w, h) => {
    const out = [];
    const total = items.reduce((s, i) => s + i.v, 0);
    let rest = items.map((i) => ({ ...i, a: (i.v / total) * w * h }));
    while (rest.length) {
      const short = Math.min(w, h);
      let row = [rest[0]];
      let best = Infinity;
      for (let k = 1; k <= rest.length; k++) {
        const r = rest.slice(0, k);
        const s = r.reduce((t, i) => t + i.a, 0);
        const worst = Math.max(...r.map((i) => Math.max((short * short * i.a) / (s * s), (s * s) / (short * short * i.a))));
        if (worst > best) break;
        best = worst;
        row = r;
      }
      const s = row.reduce((t, i) => t + i.a, 0);
      const thick = s / short;
      let off = 0;
      row.forEach((i) => {
        const len = i.a / thick;
        out.push(w >= h ? { ...i, x, y: y + off, w: thick, h: len } : { ...i, x: x + off, y, w: len, h: thick });
        off += len;
      });
      if (w >= h) { x += thick; w -= thick; } else { y += thick; h -= thick; }
      rest = rest.slice(row.length);
    }
    return out;
  };

  const tileColor = (c) => {
    if (colorBy === "eco") return c.eco ? ecoVar(c.eco) : "var(--mark-other)";
    const share = Math.min(1, c.clean / c.mib);
    return `color-mix(in oklab, var(--color-accent) ${Math.round(share * 100)}%, var(--mark-other))`;
  };

  function drawTreemap() {
    const svg = $('[data-chart="treemap"]');
    const W = 960, H = 600;
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    const items = children.filter((c) => !artifactsOnly || c.clean > 0).map((c) => ({ ...c, v: c.mib }));
    svg.innerHTML = squarify(items, 0, 0, W, H)
      .map((t) => {
        const label = t.w > 90 && t.h > 40;
        const max = Math.floor((t.w - 20) / 7);
        const name = t.name.length > max ? `${t.name.slice(0, max - 1)}…` : t.name;
        return `<g data-folder="${t.name}" class="${t.name === currentFolder ? "is-current" : ""}">
          <title>${t.name}: ${fmt(t.mib)}, ${t.clean ? fmt(t.clean) : "nothing"} cleanable</title>
          <rect x="${t.x}" y="${t.y}" width="${t.w}" height="${t.h}" rx="3" style="fill:${tileColor(t)}"></rect>
          ${label ? `<text x="${t.x + 8}" y="${t.y + 18}">${esc(name)}</text><text class="tm-size" x="${t.x + 8}" y="${t.y + 34}">${fmt(t.mib)}</text>` : ""}
        </g>`;
      })
      .join("");
    $('[data-legend="treemap"]').innerHTML =
      colorBy === "eco"
        ? Object.entries(D.ecosystems).map(([e, x]) => `<span class="rule-cell">${swatch(e)}${x.name}</span>`).join("") +
          `<span class="rule-cell"><span class="swatch" style="background:var(--mark-other)"></span>No artifacts</span>`
        : `<span>Nothing to clean</span><span class="ramp"></span><span>All of it can be cleaned</span>`;
    $$("g[data-folder]", svg).forEach((g) => g.addEventListener("click", () => { currentFolder = g.dataset.folder; drawTreemap(); drawExplorerList(); }));
  }

  function drawExplorerList() {
    const max = children[0].mib;
    fill(
      "explorer",
      children
        .filter((c) => !artifactsOnly || c.clean > 0)
        .map(
          (c) => `<tr data-folder="${c.name}" class="${c.name === currentFolder ? "is-current" : ""}" aria-selected="${c.name === currentFolder}">
            <td><span class="rule-cell"><svg aria-hidden="true" class="icon icon--sm"><use href="#i-folder"/></svg>${esc(c.name)}</span></td>
            <td class="num measured">${fmt(c.mib)}</td>
            <td><div class="share" style="width:${(c.mib / max) * 100}%"></div></td>
            <td class="num measured">${c.clean ? fmt(c.clean) : '<span class="muted">none</span>'}</td>
          </tr>`,
        )
        .join(""),
    );
    $$('[data-fill="explorer"] tr').forEach((tr) => tr.addEventListener("click", () => { currentFolder = tr.dataset.folder; drawTreemap(); drawExplorerList(); }));
  }
  radio("data-color-by", (c) => { colorBy = c; drawTreemap(); });
  $('[data-explorer="artifacts-only"]').addEventListener("change", (e) => { artifactsOnly = e.target.checked; drawTreemap(); drawExplorerList(); });
  drawExplorerList();

  // Cleanup
  const filters = { q: "", eco: "", min: 0, safety: new Set(["safe", "caution"]) };
  const selected = new Set();
  let current = D.artifacts[0][3];
  const ecoSelect = $('[data-filter="eco"]');
  Object.entries(D.ecosystems).forEach(([e, x]) => ecoSelect.insertAdjacentHTML("beforeend", `<option value="${e}">${x.name}</option>`));
  const counts = { safe: 0, caution: 0, dangerous: 0 };
  D.artifacts.forEach((a) => counts[a[1]]++);
  Object.entries(counts).forEach(([s, n]) => fill(`n-${s}`, String(n)));

  const shown = () =>
    D.artifacts.filter(
      ([m, s, id, p]) =>
        filters.safety.has(s) && (!filters.eco || ecoOf(id) === filters.eco) && m >= filters.min && (!filters.q || p.toLowerCase().includes(filters.q)),
    );

  const region = $('[data-region="cleanup"]');
  let mockState = "full";
  function drawCleanup() {
    const rows = shown();
    const maxMiB = D.artifacts[0][0];
    region.dataset.viewState = mockState === "full" && rows.length === 0 ? "empty" : mockState;
    fill(
      "cleanup",
      rows
        .map(
          ([m, s, id, p]) => `<tr data-path="${esc(p)}" aria-selected="${selected.has(p)}" class="${p === current ? "is-current" : ""}">
            <td class="sel"><input type="checkbox" aria-label="Select ${esc(p)}" ${selected.has(p) ? "checked" : ""}></td>
            <td class="num"><div class="sizebar"><span class="measured">${fmt(m)}</span><span class="sizebar__track"><span class="sizebar__fill" style="display:block;width:${Math.max(2, (m / maxMiB) * 100)}%;background:${ecoVar(ecoOf(id))}"></span></span></div></td>
            <td><span class="rule-cell">${swatch(ecoOf(id))}${rule(id)[0]}</span>${proof(id)}</td>
            <td>${chip(s)}</td>
            <td>${pathHtml(p)}</td>
          </tr>`,
        )
        .join(""),
    );
    $$('[data-fill="cleanup"] tr').forEach((tr) => {
      tr.addEventListener("click", (e) => {
        const p = tr.dataset.path;
        if (e.target.matches('input[type="checkbox"]')) {
          e.target.checked ? selected.add(p) : selected.delete(p);
        } else {
          current = p;
        }
        drawCleanup();
      });
    });
    const all = $("[data-select-all]");
    all.checked = rows.length > 0 && rows.every((r) => selected.has(r[3]));
    all.indeterminate = !all.checked && rows.some((r) => selected.has(r[3]));
    drawSelection();
    drawInspector();
  }

  function drawSelection() {
    const items = D.artifacts.filter((a) => selected.has(a[3]));
    const size = items.reduce((s, a) => s + a[0], 0);
    fill("sel-count", String(items.length));
    fill("sel-size", fmt(size || 0));
    fill("del-count", String(items.length));
    fill("del-size", fmt(size || 0));
    $("[data-selection-bar]").classList.toggle("is-empty", items.length === 0);
  }

  function drawInspector() {
    const a = D.artifacts.find((x) => x[3] === current);
    if (!a) return;
    const [m, s, id, p] = a;
    const r = rule(id);
    const dir = p.slice(p.lastIndexOf("/") + 1);
    const project = p.split("/")[3];
    const kind = ["target", "build"].includes(dir) ? "build output" : "installed dependencies";
    fill(
      "inspector",
      `<div>
        <p class="inspector__size">${fmt(m)}</p>
        <p class="inspector__path">${esc(p)}</p>
      </div>
      <div class="proof-line">
        ${swatch(r[5])}
        <span class="measured">${esc(dir)}/</span><span class="muted">is next to</span><span class="measured">${esc(r[2].join(" or "))}</span>
      </div>
      <dl class="facts">
        <div><dt>What it is</dt><dd>${r[0]} ${kind} of the project <span class="measured">${esc(project)}</span>.</dd></div>
        <div><dt>Safety</dt><dd>${chip(s)}</dd></div>
        <div><dt>How it comes back</dt><dd>${r[6]}</dd></div>
        ${r[4] ? `<div><dt>Official clean command</dt><dd><span class="cmd">${esc(r[4])}<button type="button" class="btn btn--quiet btn--sm" aria-label="Copy command"><svg aria-hidden="true" class="icon"><use href="#i-copy"/></svg></button></span></dd></div>` : ""}
      </dl>
      <hr>
      <div class="actions">
        <button type="button" class="btn btn--block" data-action="trash-one"><svg aria-hidden="true" class="icon"><use href="#i-trash"/></svg>Move to Trash</button>
        ${r[4] ? `<button type="button" class="btn btn--block"><svg aria-hidden="true" class="icon"><use href="#i-terminal"/></svg>Run ${esc(r[4])}</button>` : ""}
        <button type="button" class="btn btn--quiet btn--block"><svg aria-hidden="true" class="icon"><use href="#i-eye-off"/></svg>Ignore this folder</button>
        <button type="button" class="btn btn--quiet btn--block"><svg aria-hidden="true" class="icon"><use href="#i-shield"/></svg>Protect ${esc(project)}</button>
      </div>`,
    );
    $('[data-action="trash-one"]').addEventListener("click", () => toast(`Moved ${dir} of ${project} to the Trash, ${fmt(m)} freed.`));
  }

  $('[data-filter="q"]').addEventListener("input", (e) => { filters.q = e.target.value.trim().toLowerCase(); drawCleanup(); });
  ecoSelect.addEventListener("change", (e) => { filters.eco = e.target.value; drawCleanup(); });
  $('[data-filter="min"]').addEventListener("change", (e) => { filters.min = Number(e.target.value); drawCleanup(); });
  $$("[data-safety]").forEach((b) =>
    b.addEventListener("click", () => {
      const on = b.getAttribute("aria-pressed") !== "true";
      b.setAttribute("aria-pressed", String(on));
      on ? filters.safety.add(b.dataset.safety) : filters.safety.delete(b.dataset.safety);
      drawCleanup();
    }),
  );
  $("[data-select-all]").addEventListener("change", (e) => { shown().forEach((r) => (e.target.checked ? selected.add(r[3]) : selected.delete(r[3]))); drawCleanup(); });
  $('[data-action="clear-selection"]').addEventListener("click", () => { selected.clear(); drawCleanup(); });
  $('[data-action="clear-filters"]').addEventListener("click", () => {
    Object.assign(filters, { q: "", eco: "", min: 0, safety: new Set(["safe", "caution"]) });
    $('[data-filter="q"]').value = ""; ecoSelect.value = ""; $('[data-filter="min"]').value = "0";
    $$("[data-safety]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.safety !== "dangerous")));
    $$("[data-state]").forEach((b) => b.setAttribute("aria-checked", String(b.dataset.state === "full")));
    mockState = "full"; drawCleanup();
  });
  radio("data-state", (s) => { mockState = s; document.body.classList.toggle("is-scanning", s === "loading"); drawCleanup(); });

  // Trash, delete, toast
  let toastTimer;
  function toast(text) {
    const t = $("[data-toast]");
    fill("toast-text", esc(text));
    t.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (t.hidden = true), 6000);
  }
  $('[data-action="undo"]').addEventListener("click", () => { $("[data-toast]").hidden = true; });
  $('[data-action="trash"]').addEventListener("click", () => {
    const n = selected.size;
    const size = D.artifacts.filter((a) => selected.has(a[3])).reduce((s, a) => s + a[0], 0);
    selected.clear(); drawCleanup();
    toast(`Moved ${n} folders to the Trash, ${fmt(size)} freed.`);
  });
  const dialog = $('[data-dialog="delete"]');
  $('[data-action="delete"]').addEventListener("click", () => dialog.showModal());
  dialog.addEventListener("close", () => {
    if (dialog.returnValue === "trash") $('[data-action="trash"]').click();
    if (dialog.returnValue === "delete") {
      const n = selected.size;
      selected.clear(); drawCleanup();
      toast(`Deleted ${n} folders permanently.`);
    }
  });

  // Rescan: shows the scanning state in the top bar
  $$('[data-action="rescan"]').forEach((b) =>
    b.addEventListener("click", () => {
      document.body.classList.add("is-scanning");
      let n = 0;
      const timer = setInterval(() => {
        n = Math.min(D.scan.entries, n + 61000);
        fill("scan-count", n.toLocaleString("en-US"));
        if (n >= D.scan.entries) { clearInterval(timer); document.body.classList.remove("is-scanning"); }
      }, 100);
    }),
  );

  // Tool caches
  fill(
    "caches",
    D.caches
      .map(([m, s, id, p]) => {
        const r = rule(id);
        return `<tr>
          <td><span class="rule-cell">${swatch(r[5])}${r[0]}</span><span class="proof">${esc(r[6])}</span></td>
          <td class="num measured">${fmt(m)}</td>
          <td>${chip(s)}</td>
          <td>${pathHtml(p)}</td>
          <td>${r[4] ? `<span class="measured">${esc(r[4])}</span>` : '<span class="muted">Move to Trash</span>'}</td>
          <td class="act">${
            r[4]
              ? `<button type="button" class="btn btn--sm" data-run="${esc(r[4])}" data-size="${m}"><svg aria-hidden="true" class="icon"><use href="#i-terminal"/></svg>Run</button>`
              : `<button type="button" class="btn btn--sm" data-trash-cache="${esc(p)}"><svg aria-hidden="true" class="icon"><use href="#i-trash"/></svg>Trash</button>`
          }</td>
        </tr>`;
      })
      .join(""),
  );
  const consoleEl = $('[data-fill="console"]');
  $$("[data-run]").forEach((b) =>
    b.addEventListener("click", () => {
      consoleEl.hidden = false;
      consoleEl.innerHTML = `<span class="muted">Example output</span>\n<span class="cmdline">$ ${esc(b.dataset.run)}</span>\n<span class="ok">exit 0</span>. dclean measures the folder again after the command ends.`;
    }),
  );
  $$("[data-trash-cache]").forEach((b) => b.addEventListener("click", () => toast(`Moved ${b.dataset.trashCache} to the Trash.`)));

  // Rules
  const found = (id) => {
    if (D.ruleTotals[id]) return `${D.ruleTotals[id].count} <span class="muted">dirs,</span> ${fmt(D.ruleTotals[id].mib)}`;
    const c = D.caches.filter((x) => x[2] === id);
    return c.length ? fmt(c.reduce((s, x) => s + x[0], 0)) : '<span class="muted">none</span>';
  };
  const drawRules = (kind) => {
    fill(
      "rules",
      Object.entries(D.rules)
        .filter(([, r]) => kind === "all" || (kind === "project" ? r[2].length : !r[2].length))
        .map(
          ([id, r]) => `<tr>
            <td class="sel"><input type="checkbox" class="switch" role="switch" aria-label="Enable ${esc(r[0])}" ${r[1] === "dangerous" ? "" : "checked"}></td>
            <td><span class="rule-cell">${swatch(r[5])}${esc(r[0])}</span></td>
            <td class="match">${r[2].length ? `${esc(r[3].join(", "))} <span class="muted">next to</span> ${esc(r[2].join(", "))}` : esc(r[3].join(", "))}</td>
            <td>${chip(r[1])}</td>
            <td>${r[4] ? `<span class="measured">${esc(r[4])}</span>` : '<span class="muted">Trash</span>'}</td>
            <td class="num measured">${found(id)}</td>
          </tr>`,
        )
        .join(""),
    );
  };
  radio("data-rule-kind", drawRules);
  drawRules("all");

  drawCleanup();
  showTab();
})();
