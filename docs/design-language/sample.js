// Fixed sample data and views shared by the guide and workspace comparison.
const sessions = [
  {project:"hono-crud", title:"Limit task results", time:"2m", model:"ChatGPT", task:12},
  {project:"hono-crud", title:"API conventions", time:"1h", model:"Claude", pinned:true,
    prompt:"What response shape do the routes use?",
    reply:"The routes return JSON. Errors carry a short message in the error field."},
  {project:"hono-crud", title:"Set up task routes", time:"3h", model:"ChatGPT",
    prompt:"Which routes are available?",
    reply:"Tasks support create, list, read, update and delete. The list keeps insertion order."},
  {project:"hono-crud", title:"Validate input", time:"1d", model:"DeepSeek",
    prompt:"Can the title be empty?",
    reply:"Reject a missing title or a string containing only spaces. Test both with an empty task list."},
  {project:"orbit-web", title:"Fix sign-in redirect", time:"8m", model:"Claude",
    prompt:"Which URL should a successful sign-in restore?",
    reply:"Return to the original workspace and preserve its selected tab."},
  {project:"orbit-web", title:"Audit bundle size", time:"2h", model:"Multiple models",
    prompt:"What should we measure first?",
    reply:"Start with the initial route. Compare the transferred JavaScript with the total parsed size."},
  {project:"relay", title:"Queue retry policy", time:"1d", model:"DeepSeek",
    prompt:"How do we prevent duplicate events?",
    reply:"Keep the event identifier stable between attempts. A repeated delivery can then return the earlier result."}
];
const projectKeys = [...new Set(sessions.map(item => item.project))];

// A saved identity belongs to one conversation. A project or composer default
// would mislabel a past thread after switching models.
const modelMarks = new Map([
  ["ChatGPT","../../crates/desktop/assets/icons/openai.svg"],
  ["Claude","../../assets/icons/claude.svg"],
  ["DeepSeek","../../assets/icons/deepseek.svg"]
]);
function modelMark(model) {
  const src = modelMarks.get(model);
  return src ? `<img class="model-mark" data-model="${model}" src="${src}" alt="" draggable="false">` : glyph("chat");
}
document.addEventListener("error",event=>{
  if (event.target.matches?.("img.model-mark")) event.target.outerHTML = glyph("chat");
},true);

// Only the delegated task gets a second line. Folding its project keeps the
// same cue in the space normally used for the change totals.
function taskCue(task) {
  if (task.stage==="interrupted") return {text:"Check worker",short:"Check worker",tone:"caution"};
  if (task.stage==="correcting") return {text:"Correcting · 1 of 1",short:"Correcting",tone:"caution"};
  if (task.stage==="applied") return {text:"Waiting for commit",short:"To commit",tone:"muted"};
  if (task.finding) return {text:"1 open finding",short:"1 finding",tone:"accent"};
  return {text:"Ready to review",short:"Review",tone:"accent"};
}
function projectInfo(project, open, task) {
  if (project!==sessions[0].project) return "";
  if (open) return successful(task) ? totals() : "";
  const cue = taskCue(task);
  return `<span class="folded-cue ${cue.tone}" title="${cue.text}">${cue.short}</span>`;
}

function sessionRow(index, current, task, pin = true) {
  const {title,project,model,time,pinned,task:id} = sessions[index];
  const cue = id && taskCue(task);
  const detail = cue && `#${id} · ${cue.text}`;
  const label = [title,model || "Model unavailable",project,pinned && "Pinned",detail,time].filter(Boolean).join(" · ");
  return `<button class="session-row chat-session" data-do="session-${index}" ${current===index?'aria-current="true"':""}
      title="${label}" aria-label="${label}" data-hint="${model || "Model unavailable"}">
    ${modelMark(model)}<span class="clip">${title}</span>
    <small>${pinned && pin ? glyph("pin") : ""}${time}</small>
    ${cue?`<span class="session-cue ${cue.tone}">${detail}</span>`:""}
  </button>`;
}
function sessionSearch(current, task) {
  const groups = projectKeys.map(name=>`<section class="project-sessions">
    <small>${name}</small>${sessions.map((item,i)=>item.project===name ? sessionRow(i,current,task) : "").join("")}
  </section>`).join("");
  return `<input id="search" placeholder="Project, chat or model" aria-label="Project, chat or model">
    <div class="results">${groups}<p hidden>No matching sessions</p></div>`;
}
function filterSessions(query) {
  const words = query.trim().toLowerCase().split(/\s+/);
  for (const [i,{project,title,model}] of sessions.entries()) {
    const text = [project,title,model].join(" ").toLowerCase();
    $(`.results [data-do="session-${i}"]`).hidden = !words.every(word=>text.includes(word));
  }
  for (const group of $$(".results section")) group.hidden = !$("button:not([hidden])",group);
  $(".results p").hidden = !!$(".results button:not([hidden])");
}
function speaker(session, task) {
  const {model,task:id} = session;
  const name = task.stage==="interrupted" ? "Saved activity" : "Built-in agent";
  return `<div class="speaker">${id ? mark() : modelMark(model)}
    <strong>${id ? name : model || "Private chat"}</strong>
    <small>${id ? `${model || "Model unavailable"} · #${id}` : model ? "Private chat" : "Model unavailable"}</small></div>`;
}

function button(action, icon, label, extra = "") {
  return `<button class="icon-button" aria-label="${label}" title="${label}" data-do="${action}" ${extra}>${glyph(icon)}</button>`;
}
function totals(index) {
  const list = index === undefined ? counts : [counts[index]];
  const sum = key => list.reduce((n, count) => n + count[key], 0);
  return `<span class="stats"><span class="positive">+${sum("added")}</span>
    ${sum("removed") ? `<span class="negative">−${sum("removed")}</span>` : ""}</span>`;
}
function mark() {
  return $(".monogram").outerHTML;
}
function activity(task, trace) {
  const stopped = task.stage === "interrupted";
  return `<details class="activity" ${trace?"open":""}>
    <summary>${glyph("next")}${stopped ? "Interrupted" : successful(task) ? "Worked for 1m 42s · 2 files" : "Attempt 1 · 2 files"}</summary>
    <div>Read src/app.js${stopped ? "" : "<br>Edited the route and its tests<br>8c05bf2 · One check failed"}${successful(task)?"<br>f31b20d · Reran all checks":""}</div></details>`;
}
function runLog(task) {
  return `<div class="run-log">
    <small>Read-only run log · hono-crud-12</small>
    <pre>${task.stage==="interrupted" ? "Read src/app.js\n\nLast saved event. Worker state unknown." :
      "8c05bf2  Run approved checks\n\nGET /tasks          200\nGET /tasks?limit=2  200\nGET /tasks?limit=0  200  expected 400\n\n" +
      (successful(task)?"f31b20d  Rerun approved checks\n\nGET /tasks          200\nGET /tasks?limit=2  200\nGET /tasks?limit=0  400\n\n3 passed":"Correcting · 1 of 1")}</pre></div>`;
}
function diff({name, lines, first}, index, open, {tabbed = false, finding = true} = {}) {
  let old = first, next = first;
  const rows = lines.map(line => {
    const add = line.startsWith("+"), remove = line.startsWith("-");
    const source = add ? "" : old++;
    const target = remove ? "" : next++;
    const found = finding && index === 0 && target === findingLine;
    return `<div class="source ${add?"insert":remove?"delete":""}" ${found?'id="marked" tabindex="-1"':""}>
      <span>${source}</span><span>${target}</span><span>${line[0]}</span><code>${syntax(line.slice(1))}</code></div>`;
  }).join("");
  const hunk = `@@ -${first},${old-first} +${first},${next-first} @@`;
  if (tabbed) return `<details id="file-${index}" class="diff" ${open?"open":""}>
    <summary>${glyph("next")}<code>${hunk}</code>${totals(index)}</summary>${rows}</details>`;
  return `<details id="file-${index}" class="diff" ${open?"open":""}>
    <summary>${glyph("next")}${glyph("code")}src/${name}${totals(index)}</summary>
    <div class="hunk">${hunk}</div>${rows}</details>`;
}
function report(task) {
  if (task.stage === "interrupted") return `<div class="report">
    ${status("pause","Worker status unknown","caution")}
    <h2>Inspect the checkout</h2><p>The last saved event was reading <code>src/app.js</code> in <code>hono-crud-12</code>.</p>
    <p>No check report is available. Check for an active writer before starting another attempt.</p>
    <button class="button" data-do="inspect">${glyph("terminal")}View saved log</button></div>`;
  const corrected = successful(task);
  return `<div class="report">
    <small>Independent runner · ${corrected ? candidate(task) : "8c05bf2"}</small>
    <h2>${corrected ? "All 3 checks passed" : "1 check failed"}</h2>
    ${!corrected ? `<section class="failure"><code>GET /tasks?limit=0</code>
      <div><div>Expected<strong>400</strong></div><div>Received<strong class="negative">200</strong></div></div></section>` : ""}
    ${checks(task).map(([route, value],index) => index === 2 && !corrected ? "" :
      row(status("passed", `<code>${route}</code>`,"positive"), value)).join("")}
    ${corrected ? `<details><summary>${glyph("next")}Attempt 1 · 8c05bf2</summary>
      <p>The zero case returned HTTP 200 instead of 400. The agent used its one correction.</p></details>` :
      `<p>${status("retry","Correcting · 1 of 1","caution")}</p>
       <p>If a check fails again the agent will pause. Applying changes is blocked.</p>`}
  </div>`;
}
function brief(task) {
  return `<div class="report"><small>Task #12 · Approved brief</small>
    <h2>Limit task results</h2><p>${request}</p>
    <h3>Approved checks</h3>
    ${checks(task).map(([route,value])=>row(`<code>${route}</code>`,value)).join("")}
    <h3>Permission</h3>
    <p>The built-in agent can edit and test in <code>hono-crud-12</code>. One correction is allowed. Applying to <code>main</code> requires the owner.</p>
  </div>`;
}
