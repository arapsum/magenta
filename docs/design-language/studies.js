// The workspace studies vary the main pane. Evidence, permissions and actions
// come from one task, even when a tool takes over the entire frame.
function sign(task) {
  if (task.stage === "interrupted") return status("pause", "Worker status unknown", "caution");
  if (task.stage === "correcting") return status("retry", labels[task.stage], "caution");
  return status(task.stage === "passed" ? "inbox" : "branch", labels[task.stage], "accent");
}

function rail(s, sidebar) {
  return `<nav class="rail" aria-label="Workspace">
    ${button("side","sidebar","Toggle navigation",`aria-expanded="${sidebar}"`)}
    ${button("inbox","inbox","Task 12 · "+labels[s.task.stage]+" (F8)",pending(s.task) ? "data-pending" : "")}
    ${button("chat","chat","Task 12 conversation")}
    ${button("log","terminal","Task 12 run log")}
    <span class="fill"></span>
    <span class="initial" title="Simon · Project owner">S</span>
  </nav>`;
}
function navigation(s) {
  const groups = projectKeys.map((project,i) => {
    const show = !s.folded.has(i);
    const sessionLinks = sessions.map(([group,title,time],n) => {
      if (group !== project) return "";
      return `${n === 0 ? "<small>Sessions</small>" : ""}
        <button class="session-row" data-do="session-${n}" title="${title}" ${s.chat===n?'aria-current="true"':""}>
          ${glyph(!n?"agent":n===1?"pin":"chat")}<span class="clip">${title}</span>
          <small>${!n && pending(s.task)?'<span class="signal accent"></span>':""}${time}</small>
        </button>`;
    }).join("");
    return `<section class="project-set">
      <button data-do="group-${i}" aria-expanded="${show}">${glyph("next")}
        <span class="tile">${project[0].toUpperCase()}</span>${project}
        ${!i && successful(s.task)?totals():""}</button>
      ${show?`<div class="project-sessions">${sessionLinks}</div>`:""}</section>`;
  }).join("");
  return `<aside class="projects" aria-label="Sessions">
    <div class="bar"><strong>Projects</strong><span class="fill"></span>
      ${s.sidebarOnly?button("side","close","Return to workspace"):button("groups","fold","Toggle all projects")}</div>
    <div class="scroll tree" data-scroll="navigation">${groups}</div>
    <button class="inbox-link" data-do="inbox">${glyph("inbox")}hono-crud · #12<span class="fill"></span>${glyph("next")}</button>
    <div class="account"><div><strong>Simon</strong><small>Project owner</small></div></div>
  </aside>`;
}
function openTools(s) {
  if (s.chat) return "";
  return `<span class="fill"></span>${s.inspecting ? "" :
    `<button class="show-inspector" data-do="inbox" title="Task 12 · ${labels[s.task.stage]} (F8)"
      aria-label="Task 12 · ${labels[s.task.stage]}">${glyph(pending(s.task)?"inbox":"retry")}
      <span>${labels[s.task.stage]}</span><b>#12</b>${glyph("context")}</button>`}`;
}
function menu(s) {
  return s.phone ? button("side","sidebar",s.layout==="review"?"Review navigation":"Browse projects") : "";
}
function changedFiles(s) {
  return `<div class="file-links">${files.map(({name},i) =>
    `<button data-do="file-${i}">
      ${glyph(s.viewed.has(i)?"passed":"code")}<span class="clip">src/${name}</span>${totals(i)}
      <span class="blocks" aria-hidden="true">${"<i></i>".repeat(5)}</span>${glyph("next")}
    </button>`).join("")}</div>`;
}
function reply(s) {
  const t = s.task;
  if (t.stage==="interrupted") return `<p>The last saved step was reading <code>src/app.js</code> in <code>hono-crud-12</code>.</p>
    <p>The app closed before a check report arrived. Inspect the saved log before starting another worker.</p>`;
  if (!successful(t)) return `<p>I added a limit to the route and ran the three checks.</p>
    <div class="inline-error">${status("error","Runner · 8c05bf2","negative")}
      <p><code>GET /tasks?limit=0</code> returned 200. Expected 400.</p></div>
    <p>I’m correcting the zero case. I’ll rerun all three checks and pause if any fail.</p>`;
  return `<p>I added <code>limit</code> to <code>GET /tasks</code>. Without it, the route returns all tasks in their original order.</p>
    <p>The first run let zero through. I fixed the guard and added a regression test. A zero limit now returns <code>400</code>.</p>
    ${changedFiles(s)}
    <button class="evidence-link" data-do="checks">${status("passed","3 checks passed","positive")}${glyph("next")}</button>`;
}
function conversation(s, panel = false) {
  const t = s.task;
  const [project,title,,prompt,answer] = sessions[s.chat];
  const head = panel ? "" : `<div class="bar">${menu(s)}<strong>${project}</strong>
    <span class="slash">/</span><span class="clip" title="${title}">${title}</span>${openTools(s)}</div>`;
  const identity = s.chat ? "Magenta" : t.stage==="interrupted" ? "Saved activity" : "Built-in agent";
  const messages = `<div class="chat-log"><div class="request">${prompt || request}</div>
    ${s.chat?"":activity(t,s.trace)}
    <div class="speaker">${mark()}<strong>${identity}</strong>
      <small>${s.chat?"Private chat":"Managed · #12"}</small></div>
    ${s.chat?`<p>${answer}</p>`:reply(s)}
    ${s.chat || s.inspecting && !panel ? "" : `<button class="task-link" data-do="inbox">
      Task #12 ${sign(t)}${glyph("next")}</button>`}
  </div>`;
  return `<section class="thread" aria-label="${title} conversation">${head}
    <div class="scroll" tabindex="0" data-scroll="messages-${s.chat}-${s.log}">${s.log ? runLog(t) : messages}</div>
    <div class="composer">
      <textarea id="draft" rows="2" aria-label="Private draft for ${title}" placeholder="Draft a private follow-up…"></textarea>
      <div>${status("lock","Private draft")}<span class="fill"></span>
        ${s.chat ? status("folder",project) : `<button data-do="transcript">${glyph(s.log?"chat":"terminal")}${s.log?"Conversation":"Run log"}</button>`}</div>
    </div>
  </section>`;
}
// Review gives the selected hunk the full centre and separates reading from approval.
function reviewNav(s) {
  const ready = successful(s.task);
  return `<aside class="projects review-nav" aria-label="Review navigation">
    <div class="bar"><strong>${glyph("folder")} hono-crud</strong><span class="fill"></span>
      ${s.sidebarOnly ? button("side","close","Return to review") : ""}</div>
    <div class="scroll" data-scroll="review-nav">
      <div class="scope"><small>Task #12</small><h3>Limit task results</h3>
        ${sign(s.task)}</div>
      ${ready ? `<div class="outline"><div class="lineup"><strong>Changed files</strong>${totals()}</div>
        <div class="progress" aria-hidden="true">${files.map((_,i)=>`<i class="${s.viewed.has(i)?"seen":""}"></i>`).join("")}</div>
        <small>${s.viewed.size} of 2 viewed</small>
        ${files.map(({name},i) => `<button data-do="file-${i}" class="session-row"
          ${i===s.file?'aria-current="true"':""}>${glyph(s.viewed.has(i)?"passed":"code")}
          ${name}${i===0 && s.task.finding?status("chat","1"):""}</button>`).join("")}</div>` : ""}
      <div class="outline"><strong>Activity</strong>
        <button data-do="inbox">${glyph("brief")}Task summary</button>
        <button data-do="chat">${glyph("chat")}Agent session</button>
        <button data-do="log">${glyph("terminal")}Run log</button>
      </div>
    </div>
    <div class="account"><div><strong>Simon</strong><small>Project owner</small></div></div></aside>`;
}
function fileView(s) {
  const viewed = s.viewed.has(s.file);
  return `<div class="file-bar">
    <div role="tablist" aria-label="Changed files">
      ${files.map(({name},i) => `<button role="tab" id="source-${i}" data-do="file-${i}" aria-controls="source-body"
        aria-selected="${i===s.file}" tabindex="${i===s.file?0:-1}">${glyph("code")}${name}</button>`).join("")}
    </div>
    <button data-do="viewed" aria-pressed="${viewed}" aria-label="Mark file viewed" title="${viewed?"Mark unread":"Mark viewed"}">
      ${glyph(viewed?"passed":"eye")}<span>${viewed?"Viewed":"Mark viewed"}</span></button>
  </div>
  <div class="scroll patch" data-scroll="file-${s.file}" id="source-body" tabindex="0"
    role="tabpanel" aria-labelledby="source-${s.file}">
    ${diff(files[s.file],s.file,!s.closed.has(s.file),{tabbed:true,finding:s.task.finding})}
  </div>`;
}
function review(s) {
  const ready = successful(s.task);
  return `<section class="editor" aria-label="${ready?"Candidate changes":"Last observation"}">
    <div class="bar">${menu(s)}${glyph(ready?"changes":"brief")}
      <strong class="clip">${ready?"Changes":"Runner evidence"}</strong>
      <span class="slash">/</span><span class="clip">${ready?candidate(s.task):"Task #12"}</span>${openTools(s)}</div>
    ${ready ? fileView(s) : `<div class="scroll" tabindex="0" data-scroll="last">${report(s.task)}</div>`}
    <div class="path">${glyph("branch")}<code>hono-crud-12</code>${glyph("arrow")}<code>main</code>
      ${s.inspecting ? "<code>· 61ad804</code>" : ready ?
        `<span class="fill"></span><button data-do="summary">${audience(s.task)}</button>` : ""}</div>
  </section>`;
}

// Lane names track approval of the brief. The run status belongs to each card.
const tickets = [
  [18,"Brief","Filter by status","Support completed and active tasks.","API","Simon"],
  [19,"Brief","Add seed data","Include three sample tasks in the local setup.","Fixtures","Maya"],
  [21,"Brief","Document setup","Describe the first run with Node.","Docs","Simon"],
  [16,"Plan review","Validate task titles","Check empty input and whitespace.","Validation","Simon"],
  [17,"Plan review","Extract test helpers","Share setup across route tests.","Tests","Maya"],
  [14,"Your decision","Archive a task","Keep archived tasks out of the default list.","API","Simon"],
  [12,"Approved","Limit task results",request,"API","Simon"],
  [11,"Approved","Create task routes","Implement the initial CRUD endpoints.","Routes","Maya"]
];
const lanes = ["Brief","Plan review","Your decision","Approved"];
const laneSymbols = ["brief","eye","pause","passed"];
function card(s, [id,,title,body,tag,owner]) {
  const chosen = id === s.ticket && s.inspecting;
  return `<button class="ticket" data-do="ticket-${id}" ${chosen?'aria-current="true"':""}>
    <span class="ticket-id">#${id}<span class="initial" title="${owner}">${owner[0]}</span></span>
    <strong>${title}</strong><span class="synopsis">${id===12 ? "GET /tasks?limit=2" : body}</span>
    <span class="tagline">${id===12 ? sign(s.task) : id===11?status("passed","Integrated","positive"):status("code",tag)}</span>
  </button>`;
}
function board(s) {
  return `<section class="board" aria-label="Task board">
    <div class="bar">${menu(s)}<span class="tile">H</span><strong>hono-crud</strong>
      <span class="slash">/</span><span class="clip">Kanban</span>${openTools(s)}</div>
    <div class="scroll" data-scroll="board" tabindex="0">
      <div class="board-controls"><div><h1>Project tasks</h1><small>${tickets.length} tasks · By brief stage</small></div>
        <span class="fill"></span>
        <div role="group" aria-label="Task arrangement" class="switch">
          ${button("lanes","board","Columns",`aria-pressed="${!s.list}"`)}
          ${button("list","list","List",`aria-pressed="${s.list}"`)}
        </div>
      </div>
      <div class="lanes ${s.list?"list":""}">${lanes.map((name,i)=>{
        const group = tickets.filter(([id,lane]) => (id===12?boardStage(s.task):lane)===name);
        return `<section class="lane"><h3>${glyph(laneSymbols[i])}${name}<small>${group.length}</small></h3>
          ${group.map(item=>card(s,item)).join("")}</section>`;
      }).join("")}</div>
    </div></section>`;
}
function otherTicket(s) {
  const [id,lane,title,body,tag,owner] = tickets.find(([n])=>n===s.ticket);
  return `<aside class="inspect"><div class="bar">${glyph("board")}<strong>Task #${id}</strong>
    <span class="fill"></span>${button("close","close","Return to board")}</div>
    <div class="scroll" tabindex="0" data-scroll="ticket-${id}"><div class="summary">
      <small>hono-crud · ${tag}</small><h2>${title}</h2><p>${body}</p>
      <div class="lineup">${status(laneSymbols[lanes.indexOf(lane)],id===11?"Integrated":lane)}
        <span class="fill"></span><span class="initial">${owner[0]}</span>${owner}</div>
      <p>Read-only example</p>
      <button class="button" data-do="inbox">Open #12 · Limit task results ${glyph("arrow")}</button>
    </div></div></aside>`;
}
function boardEvidence(s) {
  return `<section class="evidence">
    <div class="lineup"><h3>Changes</h3><span class="fill"></span><code>${candidate(s.task)}</code></div>
    ${changedFiles(s)}
    <button data-do="checks" class="history">${status("passed","3 checks passed","positive")}${glyph("next")}</button>
  </section>`;
}
function runnerEvidence(t) {
  return `<section class="evidence">
    <div class="lineup"><h3>Runner checks</h3><span class="fill"></span><code>${candidate(t)}</code></div>
    ${checks(t).map(([route,value])=>`<div class="observation">${glyph("passed")}<code>${route}</code>
      <span class="fill"></span><code>${value}</code></div>`).join("")}
    <button class="history" data-do="checks">${glyph("clock")}Passed after one correction ${glyph("next")}</button>
  </section>`;
}
function audience(t) {
  if (!t.shared) return status("lock","Private review");
  return status("chat",t.finding?"1 open finding":"Shared with Maya");
}
function feedback(t) {
  if (t.finding) return `<section class="feedback"><div class="lineup"><h3>Review</h3><span class="fill"></span>
    <small>Shared excerpt only</small></div>
    <div class="finding"><span class="initial">M</span><strong>Maya</strong><small>Open</small>
      <button data-do="jump">src/app.js:${findingLine}${glyph("next")}</button>
      <p>Can we document the 400 response in the README?</p></div>
  </section>`;
  return `<section class="feedback" tabindex="-1"><h3>${t.shared?"Shared with Maya":"Private review"}</h3>
    <p>${t.shared?"Maya can review the three lines you shared. No findings yet.":"Only you can see this change."}</p>
    ${t.shared || t.stage==="passed"?`<button class="button" data-do="preview">${glyph("eye")}
      ${t.shared?"View shared excerpt":"Preview excerpt for Maya"}</button>`:""}</section>`;
}
function sharePreview(t) {
  const file = files[0];
  const first = findingLine - 1;
  const start = first - file.first;
  const lines = file.lines.filter(line=>!line.startsWith("-")).slice(start,start+3);
  return `<section class="summary excerpt"><small>Task #12 · ${candidate(t)}</small>
    <h2>${t.shared?"Shared with Maya":"Share with Maya?"}</h2>
    <p>${t.shared?"Maya can":"Maya will be able to"} read and comment on this excerpt. She can’t apply the change.</p>
    <strong>src/app.js · lines ${first}–${first+2}</strong>
    <pre>${lines.map(line=>syntax(line.slice(3))).join("\n")}</pre>
    <p>Only these lines, their path and revision are included. Your draft, messages, logs and local folder stay private.</p>
    <small>Offline study · Sharing is simulated.</small></section>`;
}
// The same panel follows the task. A passed check never closes Maya’s finding.
function summaryPanel(s) {
  const t = s.task;
  return `<div class="summary">
    <div class="lineup"><small>hono-crud · #12</small><span class="fill"></span>${sign(t)}</div>
    <h2>Limit task results</h2>
    ${s.layout==="board" ? `<p>${request}</p>
      <div class="responsibility"><span class="initial">S</span>Simon · Owner
        <span class="fill"></span>${status("agent","Built-in agent")}</div>` : ""}
    <div class="checkout">${glyph("branch")}<code>hono-crud-12</code>${glyph("arrow")}<code>main</code></div>
    <details class="permission" ${s.brief?"open":""}><summary>${glyph("next")}Approved brief</summary>
      ${s.layout==="board" ? "" : `<p>${request}</p>`}<p>The built-in agent may edit and test in its own checkout with one correction. Only Simon can apply changes to local <code>main</code>.</p>
      ${checks(t).map(([route,value])=>row(`<code>${route}</code>`,value)).join("")}
    </details>
    ${successful(t) ? `${s.layout==="board"?boardEvidence(s):runnerEvidence(t)}
    ${feedback(t)}` : `<section class="evidence">
      <h3>${t.stage==="interrupted"?"Last saved step":"First attempt · 8c05bf2"}</h3>
      ${t.stage==="interrupted" ? `<p>Read <code>src/app.js</code>. No check report is available. Check for a running worker before retrying.</p>
        <button class="button" data-do="log">${glyph("terminal")}View saved log</button>` :
        `<p>${status("error","GET /tasks?limit=0","negative")}</p><p>Expected 400, received 200. The agent will pause if the rerun fails.</p>
        <button class="button" data-do="checks">Review checks</button>`}
    </section>`}
  </div>`;
}
function actionBar(s) {
  const t = s.task;
  if (s.preview) return `<div class="owner"><button class="button" data-do="dismiss">${t.shared?"Back to task":"Cancel"}</button>
    <span class="fill"></span>${t.shared?"":'<button class="button primary" data-do="share">Share excerpt</button>'}</div>`;
  const review = t.finding ? "Maya sees the shared excerpt. Her finding stays open." :
    t.shared ? "Maya sees the excerpt. No open findings." : "No open findings. The review stays private.";
  if (s.confirm) return `<div class="confirm">
    <strong>Apply both files to local main?</strong>
    <p>${status("passed","3 checks passed","positive")} · <code>${candidate(t)}</code> on <code>61ad804</code></p>
    <p>Only you can apply. ${review} Commit separately.</p>
    <div class="lineup"><button class="button plain" data-do="cancel">Cancel</button>
      <button class="button primary" data-do="apply">Apply 2 files</button></div></div>`;
  if (t.stage==="passed") return `<div class="owner">
    <button data-do="summary">${audience(t)}</button><span class="fill"></span>
    <button class="button primary" data-do="confirm">Review and apply ${glyph("arrow")}</button></div>`;
  if (t.stage==="applied") return `<div class="owner result" tabindex="-1">
    ${sign(t)}<small>Both files applied locally. ${review}</small></div>`;
  return `<div class="owner result" tabindex="-1">${sign(t)}
    <small>${t.stage==="interrupted"?"Inspect the checkout before retrying.":"Applying is blocked until the rerun passes."}</small></div>`;
}
function inspector(s) {
  if (s.ticket!==12) return otherTicket(s);
  const reviewingReport = s.layout==="review" && !successful(s.task);
  const tabs = ["Task"];
  if (s.layout!=="review" && successful(s.task)) tabs.push("Changes");
  if (!reviewingReport) tabs.push("Checks");
  if (s.layout!=="session") tabs.push("Session");
  const icons = {Task:"brief", Changes:"changes", Checks:"passed", Session:"chat"};
  const view = s.tool==="Session" ? conversation(s,true) :
    s.tool==="Changes" ? fileView(s) :
    `<div class="scroll" data-scroll="panel-${s.preview?"preview":s.tool}" tabindex="0">
      ${s.preview?sharePreview(s.task):s.tool==="Checks"?report(s.task):reviewingReport?brief(s.task):summaryPanel(s)}</div>`;
  return `<aside class="inspect" aria-label="Task 12">
    <div class="bar">
      <div role="tablist" aria-label="Task tools">
        ${tabs.map(tab=>`<button role="tab" data-do="tab-${tab}" aria-controls="panel" id="tool-${tab}"
            aria-selected="${tab===s.tool}" tabindex="${tab===s.tool?0:-1}">${glyph(icons[tab])}${tab}</button>`).join("")}
      </div><span class="fill"></span>
      ${s.pair ? button("expand",s.full?"restore":"expand",s.full?"Restore split":"Expand task") : ""}
      ${button("close",s.pair?"close":"back","Return to "+s.layout)}
    </div>
    <div id="panel" role="tabpanel" aria-labelledby="tool-${s.tool}">${view}</div>
    ${actionBar(s)}
  </aside>`;
}
