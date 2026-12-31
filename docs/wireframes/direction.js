// Offline design study. Only the study controls move between example moments.
const canvas = document.querySelector("#canvas");
const app = document.querySelector("#app");
const notice = document.querySelector("#notice");
const root = document.documentElement;
const icons = {
  sidebar: "M4 4h16a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Zm6 0v16",
  folder: "M3 6a2 2 0 0 1 2-2h5l2.5 3H19a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z",
  inbox: "M3 13 6 5h12l3 8v6H3zM3 13h5l2 3h4l2-3h5",
  branch: "M6 3v12M9 18c6 0 9-3 9-9 M9 18a3 3 0 1 0-6 0 3 3 0 1 0 6 0M21 6a3 3 0 1 0-6 0 3 3 0 1 0 6 0",
  chat: "M20 11.5a8.5 8.5 0 0 1-8.5 8.5c-1.3 0-2.4-.3-3.5-.8L3 21l1.6-5A8.5 8.5 0 1 1 20 11.5Z",
  run: "M2 12h5l3.5-9 4 18 3-9H22",
  files: "M9 4h7l4 4v12H9ZM16 4v5h4M5 16H3V2h9",
  check: "m5 12 5 5 9-10",
  pass: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-13 0 3 3 5-6",
  fail: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM9 9l6 6m-6 0 6-6",
  expand: "M4 10V4h6m4 0h6v6M4 14v6h6m4 0h6v-6",
  split: "M3 4h18v16H3zM14 4v16",
  down: "m6 9 6 6 6-6",
  arrow: "M4 12h16m-6-6 6 6-6 6",
  up: "M6 15l6-6 6 6",
  lock: "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3M12 14v3",
  retry: "M4 10a8 8 0 1 1 1 7M4 4v6h6",
  sun: "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4m11.2 11.2L19 19M5 19l1.4-1.4M17.6 6.4 19 5",
  moon: "M21 13A9 9 0 1 1 11 3a7 7 0 0 0 10 10Z",
  path: "M5 12h13m-5-5 5 5-5 5",
  commit: "M3 12h5m8 0h5m-5 0a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z",
  note: "M4 4h16v16H4zM8 9h8m-8 5h5",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l3 2",
  code: "m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16"
};
function icon(id) {
  return `<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${icons[id]}"/></svg>`;
}
function mark() {
  return `<span class="mark" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M4 18V8.5a3 3 0 0 1 6 0V18M10 11.5a3 3 0 0 1 6 0V18M16 14a2 2 0 0 1 4 0v4"/><circle cx="19" cy="5" r="1.6"/></svg></span>`;
}
function control(id, glyph, label, style = "") {
  return `<button data-action="${id}" class="${style}">${glyph ? icon(glyph) : ""}${label}</button>`;
}

// The same two-file candidate is used in both review layouts.
const files = [
  { name: "app.js", first: 8, lines: [
    " const tasks = new Map()",
    " ",
    " app.get('/tasks', (c) => {",
    "-  return c.json([...tasks.values()])",
    "+  const items = [...tasks.values()]",
    "+  const limit = c.req.query('limit')",
    "+  if (limit === undefined) return c.json(items)",
    "+",
    "+  const n = Number(limit)",
    "+  if (!Number.isInteger(n) || n < 1) {",
    "+    return c.json({ error: 'Invalid limit' }, 400)",
    "+  }",
    "+",
    "+  return c.json(items.slice(0, n))",
    " })",
    " ",
    " app.get('/tasks/:id', (c) => {",
    "   const task = tasks.get(c.req.param('id'))",
    "   if (!task) return c.notFound()",
    "   return c.json(task)",
    " })"
  ] },
  { name: "app.test.js", first: 22, lines: [
    "   assert.equal(response.status, 200)",
    "   assert.deepEqual(ids, ['a', 'b', 'c'])",
    " })",
    "+",
    "+test('returns the first two tasks in order', async () => {",
    "+  const app = createSeededApp()",
    "+  const response = await app.request('/tasks?limit=2')",
    "+  const tasks = await response.json()",
    "+",
    "+  assert.equal(response.status, 200)",
    "+  assert.deepEqual(tasks.map(t => t.id), ['a', 'b'])",
    "+})",
    "+",
    "+test('rejects a zero limit', async () => {",
    "+  const app = createSeededApp()",
    "+  const response = await app.request('/tasks?limit=0')",
    "+",
    "+  assert.equal(response.status, 400)",
    "+})"
  ] }
];
const counts = files.map(({ lines }) => ({
  added: lines.filter(l => l.startsWith("+")).length,
  removed: lines.filter(l => l.startsWith("-")).length
}));
const findingLine = files[0].first + files[0].lines.findIndex(l => l.includes("Invalid limit")) - counts[0].removed;
function syntax(line) {
  return line.replaceAll("&", "&amp;").replaceAll("<", "&lt;")
    .replace(/'[^']*'|\b(?:const|return|if|undefined|async|await)\b|\b\d+\b|\b\w+(?=\()/g,
      word => {
        const type = word[0] === "'" ? "str" : /^\d/.test(word) ? "num" :
          /^(const|return|if|undefined|async|await)$/.test(word) ? "kw" : "fn";
        return `<span class="${type}">${word}</span>`;
      });
}
function diffLines(index) {
  const { lines, first } = files[index];
  let from = first, to = first;
  const rows = lines.map(line => {
    const [sign] = line;
    const old = sign === "+" ? "" : from++;
    const next = sign === "-" ? "" : to++;
    const anchor = !index && next === findingLine;
    const type = sign === "-" ? "deletion" : sign === "+" ? "addition" : "";
    return `<div class="line ${type}"${anchor ? ' id="anchor" tabindex="-1"' : ""}>
      <span class="number">${old}</span><span class="number">${next}</span>
      <span class="sign">${sign}</span><code>${syntax(line.slice(1))}</code></div>`;
  }).join("");
  return `<div class="hunk">@@ -${first},${from-first} +${first},${to-first} @@</div>${rows}`;
}
function stats(index) {
  const { added, removed } = counts[index];
  return `<span class="stats"><span class="green">+${added}</span>${removed ? `<span class="red">−${removed}</span>` : ""}</span>`;
}
function filePicker() {
  return `<div class="file-list" role="group" aria-label="Changed files">${files.map((f,i) =>
    `<button data-action="file-${i}" aria-pressed="${file === i}"><span class="js-logo" aria-hidden="true">JS</span>
      ${f.name}${stats(i)}</button>`).join("")}</div>`;
}
function patch() {
  return `<section class="patch" aria-label="Candidate changes">
    ${filePicker()}
    <div class="path">${icon("folder")} src <span>/</span> <strong>${files[file].name}</strong>
      <span class="grow"></span><code>61ad804</code> ${icon("path")} <code>${candidate(task)}</code>
    </div>
    <div class="code-scroll" tabindex="0" aria-label="Diff for src/${files[file].name}">
      <div class="code">${diffLines(file)}</div>
    </div>
  </section>`;
}
function reports(limit) {
  return checks(task).slice(0, limit).map(([route,value]) =>
    `<div class="check-row">${icon("pass")}<code>${route}</code><code>${value}</code></div>`
  ).join("");
}

function finding() {
  return `<section class="finding">
    <div class="author"><span class="avatar">M</span><strong>Maya</strong><small>Reviewer</small>
      <span class="grow"></span><span class="open">1 open</span></div>
    <p>Can we document the 400 response in the README?</p>
    ${control("jump","code","src/app.js:" + findingLine,"jump")}
  </section>`;
}

function decision() {
  if (task.stage === "applied" || task.stage === "returned") {
    const applied = task.stage === "applied";
    return `<div class="decision"><strong>${labels[task.stage]}</strong>
      <p>${applied ? "Both sample files were applied locally. A separate commit is still required." :
        "The sample is back with the owner. Another run needs approval."} Maya’s finding remains open.</p>
      ${control("again","retry","Restart review")}</div>`;
  }
  if (confirming) {
    const apply = confirming === "apply";
    return `<div class="decision">
      <strong>${apply ? "Apply both files to main?" : "Return this change?"}</strong>
      <p>${apply ? "The sample updates app.js and app.test.js. You commit separately." :
       "The agent will stay paused. The sample checkout is preserved."} Maya’s finding will stay open.</p>
      <div class="actions">${control("cancel","","Cancel")}${control("confirm","",apply ? "Apply 2 files" : "Return change","primary")}</div>
    </div>`;
  }
  return `<div class="decision">
    <p>Apply both files to your local <code>main</code> branch. You commit separately.</p>
    <div class="actions">${control("return","","Request changes")}${control("apply","check","Approve and apply","primary")}</div>
  </div>`;
}

function review() {
  return `<main class="content review ${full ? "wide" : ""}">
    ${patch()}
    <aside class="inspector" aria-label="Review decision">
      <div class="summary">
        <div class="review-title"><h1>Review changes</h1>
          <span class="meta">${icon("branch")}main <code>61ad804</code></span></div>
        <details class="reports" ${expanded ? "open" : ""}>
          <summary>${icon("pass")}<strong>All 3 checks passed</strong>${icon("down")}</summary>
          ${reports()}
          <small>Offline runner · ${candidate(task)} · Attempt 2</small>
        </details>
      </div>
      ${finding()}
      <p class="sharing">${icon("lock")}<span>Maya can see the shared excerpt. Only you can apply the change.</span></p>
      ${decision()}
    </aside>
  </main>`;
}

function draft() {
  return `<div class="draft">
    <textarea id="draft" rows="2" aria-label="Private draft" placeholder="Write a follow-up…"></textarea>
    <small>${icon("lock")} Private draft · This sample never sends</small>
  </div>`;
}

function conversation() {
  return `<main class="content">
    <section class="talk">
      <div class="scroll"><div class="measure">
        <div class="eyebrow">Project chat</div><h1>Limit on GET /tasks</h1>
        <p class="bubble">${request}</p>
        <div class="speaker">${mark()} Magenta</div>
        <p>The route returns tasks in insertion order. We can keep that behavior for clients that leave out <code>limit</code>.</p>
        <p>There’s already a test for the full list. I’d add two more cases.</p>
        <div class="example"><code>GET /tasks?limit=2</code><span>Return the first two tasks in order.</span>
          <code>GET /tasks?limit=0</code><span>Reject the request with HTTP 400.</span></div>
        ${control("brief","note","Approved brief · #12","outlined")}
      </div></div>
      ${draft()}
    </section>
  </main>`;
}

function session() {
  const fixing = task.stage === "correcting";
  return `<main class="content session">
    <section class="talk scroll"><div class="measure">
      <div class="eyebrow">Managed session · hono-crud-12</div>
      <h1>${fixing ? "Fixing the zero limit" : "Check rerun complete"}</h1>
      <p class="bubble">${request}</p>
      <div class="speaker">${mark()} Built-in agent <small>Attempt 1</small></div>
      <div class="timeline">
        <div>${icon("branch")}Prepared checkout <code>hono-crud-12</code></div>
        <div>${icon("files")}Edited the route and tests</div>
        <div>${icon("commit")}Submitted <code>8c05bf2</code></div>
      </div>
      <p>“The route is ready.”</p>
      <div class="result red">${icon("fail")} Zero limit returned HTTP 200</div>
      <div class="speaker">${mark()} Built-in agent <small>Attempt 2</small></div>
      <p>${fixing ? "I’m correcting the zero case. The runner will repeat all three checks." :
        "I fixed the validation and submitted the updated route and tests."}</p>
      ${!fixing ? control("review","files","Review both files","outlined") : ""}
    </div></section>
    <aside class="inspector evidence" aria-label="Independent checks">
      <div class="eyebrow">Offline runner · ${fixing ? "8c05bf2" : candidate(task)}</div>
      ${fixing ? `<h2 class="result red">${icon("fail")}1 check failed</h2>
        <code>GET /tasks?limit=0</code>
        <div class="mismatch"><div>Expected<strong>400</strong></div>
          <div>Received<strong class="red">200</strong></div></div>
        <details><summary>2 checks passed ${icon("down")}</summary>
          ${reports(2)}
        </details>
        <div class="correction"><strong>${icon("retry")} Correcting · 1 of 1</strong>
          <p>Integration is blocked. If a check fails again, the agent will pause for your decision.</p></div>` :
        `<h2 class="result green">${icon("pass")}All 3 checks passed</h2>${reports()}
        <p>The first report remains attached to <code>8c05bf2</code>.</p>`}
      <div class="session-info">
        <p><span>Agent</span>Built-in · Managed</p>
        <p><span>Checkout</span><code>hono-crud-12</code></p>
        <p><span>Target</span><code>main · 61ad804</code></p>
      </div>
    </aside>
  </main>`;
}

function brief() {
  return `<main class="content scroll"><section class="measure">
    <div class="eyebrow">Task #12 · Revision 1 · Approved</div>
    <h1>Add a limit to GET /tasks</h1><p>${request}</p>
    <h2>Approved checks</h2>
    ${checks(task).map(([route,expected,source]) =>
      `<div class="expectation"><code>${route}</code><code>${expected}</code><small>${source}</small></div>`).join("")}
    <h2>Delegation</h2>
    <p>The built-in agent may edit and test the route in <code>hono-crud-12</code> and make one correction. Applying to <code>main</code> needs your approval.</p>
    ${control("session","run","Agent session","outlined")}
  </section></main>`;
}

function inbox() {
  return `<main class="content scroll"><section class="measure">
    <div class="eyebrow">Across projects</div><h1>Review inbox</h1>
    ${task.stage === "passed" ? `<button class="item" data-action="review">${icon("files")}
      <span><strong>Add a limit to GET /tasks</strong><small>hono-crud · #12 · 1 open finding</small></span>${icon("arrow")}</button>` :
      `<p>${task.stage === "correcting" ? "No decision yet. The agent is making its one correction." : labels[task.stage]}</p>`}
  </section></main>`;
}
const views = { review, chat: conversation, session, brief, inbox };
let task, view, scene;
let file = 0, full = false, expanded = false, confirming = "", draftValue = "";
let sidebar = null;
const offsets = new Map();
let selection;

function scrollKey(element) {
  if (element.matches(".code-scroll")) return "file-" + file;
  if (element.matches(".inspector")) return view + "-inspector";
  return view;
}
const scrollAreas = ".code-scroll, .review, .inspector, .scroll";
function remember() {
  for (const el of app.querySelectorAll(scrollAreas)) {
    offsets.set(scrollKey(el), [el.scrollLeft, el.scrollTop]);
  }
  const input = app.querySelector("#draft");
  if (input) selection = [input.selectionStart, input.selectionEnd, input.selectionDirection];
  const report = app.querySelector(".reports");
  if (report) expanded = report.open;
}

function selectScene(next) {
  scene = next;
  view = next === "correction" ? "session" : next;
  task = exampleTask(next === "correction" ? next : "feedback");
  file = 0;
  offsets.clear();
  expanded = false;
  confirming = "";
  sidebar = null;
}
function navigation() {
  const ready = task.stage !== "correcting";
  const row = (key, glyph, name, count = "") =>
    `<button data-action="${key}" aria-label="${name}${count ? ' (' + count + ')' : ''}" title="${name}" ${view === key ? 'aria-current="page"' : ""}>
      ${icon(glyph)}<span>${name}</span>${count ? `<small>${count}</small>` : ""}</button>`;
  return `<nav aria-label="Project workspace">
    ${row("inbox","inbox","Review inbox",task.stage === "passed" ? "1" : "")}
    <div class="nav-heading">hono-crud</div>
    ${row("chat","chat","Project chat")}
    ${row("brief","note","Approved brief")}
    ${row("session","run","Agent session")}
    ${ready ? row("review","files","Changes","2") : ""}
    <div class="nav-info">
      <div class="nav-heading">Task #12</div>
      <strong>Add a limit to GET /tasks</strong>
      <p class="result ${ready ? "accent" : "amber"}">${icon(ready ? "inbox" : "retry")}${labels[task.stage]}</p>
      <div class="grow"></div>
      <div class="user"><span class="avatar">S</span><span><strong>Simon</strong><small>Project owner</small></span></div>
    </div>
  </nav>`;
}

function header() {
  const wide = canvas.clientWidth >= 920;
  const open = sidebar ?? canvas.clientWidth >= 1300;
  const label = open ? "Collapse sidebar" : "Show sidebar";
  return `<header>
    <div class="brand">${mark()}<strong>Magenta</strong>
      <button data-action="sidebar" title="${label}" aria-label="${label}" aria-expanded="${open}">${icon("sidebar")}</button>
    </div>
    <div class="trail"><span class="project">${open ? icon("folder") : mark()} hono-crud <span class="slash">/</span></span>
      <span>#12</span> <strong>Add a limit to GET /tasks</strong>
    </div>
    <span class="grow"></span>
    ${view === "review" && wide ? control("layout", full ? "split" : "expand",full ? "Split view" : "Full page","layout") : ""}
  </header>`;
}

function paint(focus) {
  const narrow = canvas.clientWidth < 920;
  const open = sidebar ?? canvas.clientWidth >= 1300;
  app.className = open ? "tree" : "rail";
  app.innerHTML = header() + (open || !narrow ? navigation() : "") +
    (open && narrow ? "" : views[view]());
  const input = document.querySelector("#draft");
  if (input) {
    input.value = draftValue;
    if (selection) input.setSelectionRange(...selection);
  }
  for (const el of app.querySelectorAll(scrollAreas)) {
    const position = offsets.get(scrollKey(el));
    if (position) el.scrollTo(...position);
  }
  for (const button of document.querySelectorAll("[data-scene]")) {
    button.setAttribute("aria-pressed", button.dataset.scene === scene);
  }
  if (focus) {
    const target = app.querySelector(focus) || app.querySelector('[data-action="sidebar"]');
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

function activate(action) {
  remember();
  let focus = action;
  if (Object.hasOwn(views, action)) {
    view = action;
    confirming = "";
    if (canvas.clientWidth < 920) sidebar = false;
    focus = "";
  } else if (action === "sidebar") {
    sidebar = !app.classList.contains("tree");
  } else if (action === "layout") {
    full = !full;
  } else if (action === "file-0" || action === "file-1") {
    file = Number(action.at(-1));
  } else if (action === "jump") {
    file = 0;
    paint();
    const target = document.querySelector("#anchor");
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "center", inline: "start" });
    notice.textContent = "Maya’s finding on src/app.js, line " + findingLine;
    return;
  } else if (action === "apply" || action === "return") {
    confirming = action;
    focus = "cancel";
  } else if (action === "cancel") {
    focus = confirming;
    confirming = "";
  } else if (action === "confirm" && confirming) {
    advance(task, confirming === "apply" ? "apply" : "sendBack");
    notice.textContent = "Sample only. " + labels[task.stage];
    confirming = "";
    focus = "again";
  } else if (action === "again") {
    selectScene("review");
    focus = "file-0";
  }
  paint(focus ? `[data-action="${focus}"]` : "");
  if (!focus) {
    const destination = app.querySelector("#draft") || app.querySelector("main");
    if (destination.tagName === "MAIN") destination.tabIndex = -1;
    destination.focus({ preventScroll: true });
  }
}

function setTheme(mode) {
  root.dataset.theme = mode;
  document.querySelector("#theme").innerHTML = mode === "dark" ? icon("sun") + "Light" : icon("moon") + "Dark";
}
app.addEventListener("click", event => {
  const button = event.target.closest("[data-action]");
  if (button) activate(button.dataset.action);
});
app.addEventListener("input", event => {
  if (event.target.id === "draft") draftValue = event.target.value;
});
document.addEventListener("keydown", event => {
  if (event.key !== "Escape" || event.isComposing) return;
  if (sidebar && canvas.clientWidth < 920) activate("sidebar");
  else if (confirming) activate("cancel");
  else if (event.target.id === "anchor") app.querySelector(".jump").focus();
});
document.querySelector("#study").addEventListener("click", event => {
  const button = event.target.closest("button");
  if (!button) return;
  if (button.id === "theme") return setTheme(root.dataset.theme === "dark" ? "light" : "dark");
  remember();
  if (button.dataset.scene) selectScene(button.dataset.scene);
  if (button.id === "size") {
    button.setAttribute("aria-pressed", canvas.classList.toggle("phone"));
    widthGroup = breakpoint();
    sidebar = null;
  }
  if (button.id === "reset") {
    draftValue = "";
    selection = null;
    full = false;
    selectScene(scene);
    notice.textContent = "Sample and private draft reset.";
  }
  paint();
});
function breakpoint() {
  return canvas.clientWidth < 920 ? 0 : canvas.clientWidth < 1300 ? 1 : 2;
}
let widthGroup = breakpoint();
function reflow() {
  if (breakpoint() === widthGroup) return;
  remember();
  widthGroup = breakpoint();
  sidebar = null;
  const active = document.activeElement;
  const action = active.dataset.action;
  let focus = "";
  if (app.contains(active)) {
    if (action) focus = `[data-action="${action}"]`;
    else if (active.id) focus = "#" + active.id;
    else if (active.matches(".code-scroll")) focus = ".code-scroll";
    else if (active.matches("summary")) focus = "summary";
    else focus = '[data-action="sidebar"]';
  }
  paint(focus);
}
new ResizeObserver(reflow).observe(canvas);
const hash = location.hash.slice(1);
selectScene(["chat", "correction"].includes(hash) ? hash : "review");
full = hash === "full";
setTheme(new URLSearchParams(location.search).get("theme") === "light" ? "light" : "dark");
document.querySelector("#reset").innerHTML = icon("retry");
paint();
