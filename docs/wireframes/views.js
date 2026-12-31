const glyphs = {
  menu: "M3 5h18v14H3z M9 5v14", back: "M20 12H4m7-7-7 7 7 7",
  inbox: "M3 14 6 5h12l3 9v5H3z M3 14h6l1 2h4l1-2h6",
  folder: "M3 5h7l2 3h9v11H3z", file: "M5 3h9l5 5v13H5z M14 3v6h5",
  chat: "M20 16a9 8 0 1 0-15 1l-1 4 5-2a9 8 0 0 0 11-3z",
  agent: "M5 8h14v11H5z M12 4v4M9 13v1m6-1v1M2 12v3m20-3v3",
  terminal: "M4 6l6 6-6 6m9-1h7", config: "M4 7h4m4 0h8M4 16h9m4 0h3 M8 5h4v4H8z M13 14h4v4h-4z",
  task: "M3 4h18v16H3z M7 8v7m5-7v4m5-4v9", activity: "M2 12h5l3-8 4 16 3-8h5",
  people: "M4 19v-1a5 5 0 0 1 10 0v1 M9 11a3 3 0 1 1 0-6 3 3 0 0 1 0 6 M16 6q5 2 0 5m1 3q4 1 3 5",
  expand: "M4 10V4h6m4 0h6v6M4 14v6h6m4 0h6v-6", shrink: "M4 9h5V4m6 0v5h5M4 15h5v5m6 0v-5h5",
  right: "M4 5h16v14H4z M14 5v14", close: "M6 6l12 12 M18 6 6 18", change: "M6 4v16m12-16v6l-12 7"
};
function icon(name) {
  return `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${glyphs[name]}"/></svg>`;
}
function esc(value) {
  return String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}
function button(action, label, style = "", symbol = "") {
  return `<button data-act="${action}" class="${style}">${symbol ? icon(symbol) : ""}${label}</button>`;
}
function tool(action, name, symbol) {
  return `<button class="tool" data-act="${action}" title="${name}" aria-label="${name}">${icon(symbol)}</button>`;
}
function actions(...items) { return `<div class="actions">${items.filter(Boolean).join("")}</div>`; }
function rows(pairs) {
  return `<dl>${pairs.map(([k,v]) => `<div><dt>${k}</dt><dd>${v}</dd></div>`).join("")}</dl>`;
}
function group(action, title, selected, symbol = "") {
  return `<button class="quiet" data-act="${action}" aria-pressed="${selected}">${symbol ? icon(symbol) : ""}${title}</button>`;
}
function navItem(action, label, symbol, selected = false) {
  const inDock = action === "board" || action === "task";
  return `<button data-act="${action}" class="nav-item" title="${label}" aria-label="${label}"
    ${selected ? (inDock ? 'aria-current="location"' : 'aria-current="page"') : ""}>${icon(symbol)}<span>${label}</span>
    ${action === "inbox" && pending(t) ? '<b class="count">1</b>' : ""}</button>`;
}
function navigation() {
  return `<nav aria-label="Workspace">
    ${navItem("inbox", "Review inbox", "inbox", s.main === "inbox")}
    <div class="separator"></div><h4>Projects</h4>
    ${navItem("overview", "hono-crud", "folder", s.main === "overview")}
    ${navItem("chat", "Limit on GET /tasks", "chat", s.main === "chat")}
    ${navItem("board", "Kanban", "task", s.dock === "board")}
    ${t.stage !== "none" ? navItem("task", "Task #12", "activity", s.dock === "task") : ""}
    ${navItem("other", "hono-crud · sandbox", "folder", s.main === "other")}
    <h4>Sessions</h4>
    ${boardStage(t) === "Approved" && t.stage !== "approved" ? navItem("agent", "Built-in · #12", "agent", s.main === "agent") : ""}
    ${navItem("direct", "Codex · Direct", "terminal", s.main === "direct")}
    <h4>Personal</h4>
    ${navItem("personal", "Rust memory layout", "chat", s.main === "personal")}
    <div class="grow"></div>
    ${navItem("config", "Configuration", "config", s.main === "config")}</nav>`;
}
function shell() {
  const names = { overview: "Project overview", inbox: "Review inbox", agent: "Built-in agent",
    direct: "Codex · Direct", config: "Configuration", personal: "Rust memory layout",
    other: "Sandbox", chat: "Limit on GET /tasks", diff: "Review change" };
  const project = !["personal", "config", "inbox", "other"].includes(s.main);
  const compact = narrow();
  const count = pending(t) ? 1 : 0;
  const top = `<div class="titlebar">
    ${tool("menu", showMenuLabel(compact), "menu")}
    <b class="brand"><i class="mark"></i> Magenta</b>
    ${compact ? `<span class="path">${project ? "hono-crud / " : ""}${names[s.main]}</span>` :
      `<div class="tabs" role="group" aria-label="Open tabs">
        ${group("projectTab", "Limit on GET /tasks", project && s.main !== "direct", "folder")}
        ${group("personal","Rust memory layout",s.main === "personal","chat")}
      </div>`}
    <div class="grow"></div>
    <button data-act="inbox" class="quiet" aria-label="Review inbox, ${count} pending" title="Review inbox (F8)">${icon("inbox")}${count ? '<b class="count">1</b>' : ""}</button>
    ${project ? tool("toggleDock", s.dock ? "Return to center" : "Open project dock", "right") : ""}
  </div>`;
  const showNav = compact ? s.menu : !s.menu;
  const onlyNav = compact && s.menu;
  return `${top}<div class="panes ${s.expanded ? "expanded" : ""}">
    ${showNav ? navigation() : ""}
    ${!onlyNav && !onePane() ? center() : ""}
    ${!onePane() && s.dock && !onlyNav ? `<div class="divider" role="separator" tabindex="0"
      aria-label="Project panel width" aria-orientation="vertical" title="Drag or use arrow keys to resize. Double-click to reset."></div>` : ""}
    ${!onlyNav && s.dock ? dock() : ""}
    </div>`;
}

function showMenuLabel(compact) {
  return (compact ? s.menu : !s.menu) ? "Close navigation" : "Open navigation";
}

function dock() {
  const name = s.dock === "task" ? "board" : s.dock;
  const pane = { board, task: taskDetail, files, changes, notes };
  return `<aside aria-label="Project tools">
    <div class="bar tools">
      ${[["files","Files"],["changes","Changes"],["board","Kanban"],["notes","Notes"]].map(([k,v]) => group(k,v,name===k)).join("")}
      <div class="grow"></div>
      ${!narrow() ? tool("expand", s.expanded ? "Restore split" : "Expand panel", s.expanded ? "shrink" : "expand") : ""}
      ${narrow() ? button("close", ["agent","direct","diff"].includes(s.main) ? "Session" : "Chat", "quiet","back") :
        tool("close", "Close project tools", "close")}
    </div>
    ${pane[s.dock]()}</aside>`;
}

function board() {
  const header = `<div class="crumb"><b>hono-crud</b><div class="grow"></div>
    ${button("list", s.list ? "Board" : "List", "quiet")}
    ${t.stage === "none" && !s.boardState ? button("capture", "Use chat request") : ""}</div>`;
  if (s.boardState) return header + `<div class="scroll empty">${s.boardState === "error" ?
    '<h2>Board unavailable</h2><p>The task store could not be read. Your last saved work stays untouched.</p>' + button("load", "Retry", "primary") :
    '<h2>Loading saved tasks…</h2><p>Waiting for the local project store. You can return to chat.</p>' + button("close", "Back to chat")}
  </div>`;
  const stages = ["Brief", "Plan review", "Your decision", "Approved"];
  return header + `<div class="scroll" data-scroll="board">
    <div class="lanes ${s.list ? "list" : ""}">${stages.map((name, i) => {
      const own = name === boardStage(t);
      const extra = i === 0 || i === 3;
      return `<section class="lane"><h3>${name}<small>${Number(own) + Number(extra)}</small></h3>
        ${own ? `<button class="ticket" data-act="task"><small>#12 · Rev ${t.revision}</small><b>Add a limit to GET /tasks</b>
          <span>${labels[t.stage]}</span></button>` : ""}
        ${extra ? `<details class="ticket"><summary><small>${i ? "#09" : "#11"}</small>
          <b>${i ? "Health endpoint" : "Document pagination"}</b><span>${i ? "1 of 1 integrated" : "Brief saved"}</span></summary>
          <p>${i ? "GET /health was verified on main." : "Add request examples to README after the limit lands."}</p></details>` : !own ? "<small>No tasks</small>" : ""}
      </section>`;
    }).join("")}</div>
    <p class="hint">Columns track approval. Each card shows delivery separately.</p></div>`;
}

function notes() {
  return `<div class="scroll"><label class="field">Private project notes
    <textarea data-field="notes" rows="9" placeholder="Write a note…">${esc(s.notes)}</textarea></label>
    <small>Excluded from delegation and sharing. This sample clears on restart.</small></div>`;
}
function files() {
  return `<div class="scroll"><h2>hono-crud</h2>
    <p class="muted">main · ${target()}</p>
    <details open><summary>src</summary>
      <details><summary>app.js</summary><p>Hono routes for listing, creating and editing tasks.</p>${button("changes","View changes")}</details>
      <details><summary>app.test.js</summary><p>Lists tasks in order. The fixture contains a, b, c.</p></details>
    </details>
    <details><summary>README.md</summary><p>Run the tasks API locally with Node.js.</p></details></div>`;
}
function target() {
  if (["committed", "verified"].includes(t.stage)) return "845da90";
  return t.stage === "stale" ? "09aa320" : "61ad804";
}
function changes() {
  return `<div class="scroll"><h2>Changes</h2>${successful(t) ? diff() :
    "<p>" + (active(t) ? "Work is in a separate checkout. No verified change yet." : "No verified candidate to display.") + "</p>"}
    ${t.stage !== "none" ? actions(button("task", "View task #12")) : ""}</div>`;
}
function center() {
  switch (s.main) {
    case "chat": return chat();
    case "agent": return agent();
    case "direct": return direct();
    case "config": return configuration();
    case "diff": return `<main><div class="bar">${button("chat", "Chat", "quiet", "back")}<b>Review change</b></div>
      <div class="scroll"><h2>Candidate ${candidate(t)}</h2>${diff()}<p class="hint">Compared with main · 61ad804</p></div></main>`;
    case "overview": return fullPage("hono-crud", `<p>~/work/hono-crud · main · ${target()}</p>
      ${actions(button("board", "Open Kanban", "primary", "task"), button("files","Files","", "folder"), button("changes","Changes","","change"))}
      <h3>Project activity</h3>
      ${t.stage !== "none" ? jump("task","Task #12 · Add a limit to GET /tasks",labels[t.stage]) : ""}
      ${jump("chat","Limit on GET /tasks","Conversation · Draft kept")}
      ${jump("direct","Codex · Terminal","Direct session · Project folder")}
      <h3>Project room</h3>${t.shared ? finding() : "<p>Maya can review excerpts you choose to publish. No shared revision for this task.</p>"}`);
    case "inbox": return fullPage("Review inbox", `<p>Across projects · ${pending(t) ? "1 needs attention" : "No pending decisions"}</p>
      ${pending(t) ? jump("inboxItem","hono-crud · ~/work · #12",labels[t.stage] + " · Add a limit to GET /tasks") :
        "<p>Running work and completed tasks stay in their project.</p>"}
      ${active(t) ? jump("task","In progress · hono-crud #12", labels[t.stage]) : ""}
      ${actions(button("overview","Project overview"),button("chat","Back to chat"))}`);
    case "other": return fullPage("hono-crud · sandbox", `<p>~/sandbox/hono-crud · Empty folder</p>
      <h3>No tasks yet</h3><p>You can draft a brief here. Managed work needs a Git repository with a committed base.</p>
      <label class="field">Local draft<textarea rows="4" data-field="sandbox" placeholder="What would you like to change?">${esc(s.sandbox)}</textarea></label>
      <small>This folder is separate from ~/work/hono-crud. Switching back keeps your draft.</small>
      ${actions(button("overview","Back to work project"),button("inbox","Review inbox"))}`);
    case "personal": return fullPage("Rust memory layout", `<p>Personal chat · No project</p>
      <div class="bubble">How does repr(C) affect layout?</div>
      <h3>Magenta</h3><p>It uses C-compatible layout rules for the annotated type.</p>
      <label class="field">Private draft<textarea data-field="personal" rows="3">${esc(s.personal)}</textarea></label>
      ${actions(button("chat","Back to project chat"))}`);
  }
}
function fullPage(title, body) {
  return `<main><div class="scroll" data-scroll="${s.main}"><div class="reading">
    <h1 tabindex="-1">${title}</h1>${body}</div></div></main>`;
}
function jump(action, label, detail) {
  return `<button data-act="${action}" class="jump"><span><b>${label}</b><small>${detail}</small></span><span aria-hidden="true">→</span></button>`;
}
function chat() {
  const exists = t.stage !== "none";
  const capture = s.boardState ? button("board", "Check board status", "", "task") :
    button("capture", "Create task", "primary", "task");
  return `<main>
    <div class="bar">${button("overview","hono-crud", "quiet", "folder")}<small> / Chat</small><div class="grow"></div>
      ${!s.dock ? button("board","Kanban","quiet","task") : ""}</div>
    <div class="scroll" data-scroll="chat"><div class="reading">
      <div class="overline">Project conversation</div>
      <h1 tabindex="-1">Limit on GET /tasks</h1>
      <div class="turn"><small>You</small>
        <div class="bubble">${request}</div>
        ${exists ? "" : capture}</div>
      <h3 class="speaker"><i class="mark"></i> Magenta</h3>
      <p>The route already returns tasks in insertion order. The current test covers the request without a limit.</p>
      <p>I’d keep that test, add a request for the first two tasks and check the response when the limit is zero.</p>
      <div class="reference">${icon("file")} <code>src/app.test.js</code><small>Lists tasks in order</small></div>
      ${s.boardState ? '<p class="hint">Read the saved board before creating a task. Your draft is still here.</p>' :
        !exists ? '<p class="hint">Create a task from your message to choose the checks. Your other messages and draft stay private.</p>' :
        s.dock === "task" ? "" : jump("task","#12 · Add a limit to GET /tasks",labels[t.stage])}
    </div></div>
    <div class="composer"><textarea rows="2" data-field="draft" placeholder="Keep a follow-up here…" aria-label="Private follow-up draft">${esc(s.draft)}</textarea>
      <small>Private draft · Excluded from task</small></div></main>`;
}
function agent() {
  const reportReady = successful(t) || ["correcting","failed"].includes(t.stage);
  const headline = {
    running: "Implementing the route", question: "Waiting for your reply", correcting: "Fixing the zero limit",
    failed: "Correction stopped", interrupted: "Connection lost", unavailable: "Awaiting verification",
    stopped: "Work stopped"
  }[t.stage] || "Change submitted";
  return `<main><div class="bar"><b>Built-in agent</b><small>Managed</small><div class="grow"></div>
    ${s.dock === "task" ? "" : button("task","Task #12","quiet","task")}</div>
    <div class="scroll" data-scroll="session-${t.stage}"><div class="reading">
    <div class="overline">Session · hono-crud-12</div><h1 tabindex="-1">${headline}</h1>
    <div class="bubble">${esc(t.brief)}</div>
    <h3>Attempt 1</h3><div class="log">
      <p>Prepared <code>hono-crud-12</code></p><p>Read <code>src/app.js</code></p>
      ${t.stage === "interrupted" ? "<p>Connection lost · Last known step saved</p>" :
        reportReady ? "<p>Submitted candidate <code>8c05bf2</code></p>" : "<p>Editing the route</p>"}
    </div>
    ${t.stage === "question" || t.answer ? `<div class="callout"><b>Agent question</b><p>${questionText}</p>
      ${t.answer ? `<p><b>You</b> · ${esc(t.answer)}</p>` :
        s.dock === "task" ? "<small>Waiting for your reply in task #12</small>" : button("task","Reply in task #12")}</div>` : ""}
    ${reportReady ? `<h3 class="speaker">${icon("agent")} Agent report</h3><p>“The route is ready.”</p>
      ${s.dock === "task" && t.stage === "correcting" ? "" :
        `<div class="callout"><b>Offline runner · 8c05bf2</b><p>GET /tasks?limit=0 returned 200. Expected ${t.zero}.</p></div>`}
      <h3>Attempt 2 · One correction</h3>
      <p>${t.stage === "correcting" ? "Fixing validation. All confirmed checks will run again." :
        t.stage === "failed" ? "The rerun failed. Work is paused." : "All checks passed on " + candidate(t) + "."}</p>` : ""}
    ${actions(button("chat","Back to chat"))}
    </div></div></main>`;
}
function direct() {
  return `<main><div class="bar">${group("directChat","Chat",!s.terminal,"chat")}${group("terminal","Terminal",s.terminal,"terminal")}
    <div class="grow"></div><small>Alt+G</small></div>
    <div class="scroll"><div class="reading">
      <div class="overline">Direct · Existing session</div><h1 tabindex="-1">Codex</h1>
      <p><code>~/work/hono-crud</code></p>
      <p>This session uses your local access. It has no managed task or verified checks.</p>
      ${s.terminal ? `<pre class="terminal" tabindex="0" role="region" aria-label="Read-only terminal example">$ codex
› Where are routes defined?

  Read src/app.js
  GET /tasks is registered in src/app.js.

› ▍</pre><small>Read-only sample · Ctrl+Tab to controls · Shift+Esc to hide</small>` :
      `<div class="bubble">Where are routes defined?</div><h3>Codex</h3><p>GET /tasks is registered in src/app.js.</p>`}
      ${actions(button("chat","Project chat"),button("config","Configuration"))}
    </div></div></main>`;
}
function configuration() {
  const panels = {
    agents: `<h3>Agent profiles</h3>${rows([["Built-in", "Managed · File tools"], ["Codex", "Direct · Terminal"], ["Oh My Pi", "Direct · ACP"]])}
      <p>Only the built-in worker is available for this managed example.</p>${button("direct","Inspect direct session") }`,
    providers: `<h3>OpenAI</h3><p>Example provider for the built-in agent. Direct sessions use their own sign-in.</p>
      <p>No credentials are stored or requested here.</p>`,
    policy: `<h3>Managed delegation</h3>${rows([["Edits", "Separate checkout"],["Checks", "Offline"],["Correction","1 within the original limits"],["Integration","Owner only"]])}
      <p>The ten-minute budget is illustrative.</p>`
  };
  return fullPage("Configuration", `<p>Read-only example · Local workspace</p><div class="actions">
    ${group("agents","Agents",s.settings === "agents")}${group("providers","Providers",s.settings === "providers")}
    ${group("policy","Permissions",s.settings === "policy")}</div>${panels[s.settings]}
    ${actions(button("overview","Project overview"),button("chat","Project chat"))}`);
}
