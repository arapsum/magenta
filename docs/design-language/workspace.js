// A single local specimen. Only explicit study controls replace the example.
(() => {
  const frame = $("#frame");
  const desktop = $("#desktop");
  const sessions = [
    ["hono-crud","Limit task results","2m"],
    ["hono-crud","API conventions","1h","What response shape do the routes use?","The routes return JSON. Errors carry a short message in the error field."],
    ["hono-crud","Set up task routes","3h","Which routes are available?","Tasks support create, list, read, update and delete. The list keeps insertion order."],
    ["hono-crud","Validate input","1d","Can the title be empty?","Reject a missing title or a string containing only spaces. Test both with an empty task list."],
    ["orbit-web","Fix sign-in redirect","8m","Which URL should a successful sign-in restore?","Return to the original workspace and preserve its selected tab."],
    ["orbit-web","Audit bundle size","2h","What should we measure first?","Start with the initial route. Compare the transferred JavaScript with the total parsed size."],
    ["relay","Queue retry policy","1d","How do we prevent duplicate events?","Keep the event identifier stable between attempts. A repeated delivery can then return the earlier result."]
  ];
  const projectKeys = [...new Set(sessions.map(item => item[0]))];
  const drafts = new Map();
  const folded = new Set();
  const offsets = new Map();
  let current = 0, task, example, tool, side, overlay, expanded, confirm, showTools;
  let transcript = false, firstFile = true, secondFile = false, trace = false;
  let typingInSinglePane = false;
  let size, query = "";
  const ready = () => task.stage === "passed";
  const hasPatch = () => ready() || task.stage === "applied";
  const needsOwner = () => pending(task);
  const announce = text => $("#news").textContent = text;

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
  function rail() {
    const navigation = overlay || (side ?? size === "wide");
    return `<nav class="rail" aria-label="Workspace">
      ${button("projects","sidebar","Toggle projects",`aria-expanded="${!!navigation}"`)}
      ${button("search","search","Search sessions")}
      ${button("inbox","inbox","Review inbox" + (needsOwner() ? " · 1 pending" : ""),needsOwner() ? 'data-pending' : "")}
      <a href="#behaviour" title="Keyboard shortcuts" aria-label="Keyboard shortcuts">${glyph("keyboard")}</a>
    </nav>`;
  }
  function sessionRow(index) {
    const [,title,time] = sessions[index];
    const state = index === 0 ? labels[task.stage] : "";
    return `<button class="session-row" data-do="session-${index}" ${current===index?'aria-current="true"':""}
      title="${title}${state ? " · " + state : ""}">
      ${glyph(index===0 ? "agent" : "chat")}<span class="clip">${title}</span>
      <small>${state ? `<span class="signal ${needsOwner() ? "accent" : "caution"}" aria-label="${state}"></span>` : ""}${time}</small></button>`;
  }
  function project(name, index) {
    const closed = folded.has(name);
    const rows = sessions.map((item,i) => item[0] === name && i !== 1 ? sessionRow(i) : "").join("");
    return `<section class="project-set"><button data-do="project-${index}" aria-expanded="${!closed}">
      ${glyph("next")}<span class="tile">${name[0].toUpperCase()}</span>${name}
      ${!index && hasPatch() ? totals() : ""}</button>
      ${closed ? "" : `<div class="project-sessions">
        ${index === 0 ? `<small>Pinned</small>${sessionRow(1)}<small>Sessions</small>` : ""}
        ${rows}</div>`}
    </section>`;
  }
  function projectList() {
    const title = overlay === "search" ? "Search sessions" : overlay === "inbox" ? "Review inbox" : "Projects";
    let content = projectKeys.map(project).join("");
    if (overlay === "search") content = `<input id="search" placeholder="Project or session" aria-label="Project or session">
      <div class="results">${sessions.map((_,i)=>sessionRow(i)).join("")}<p hidden>No matching sessions</p></div>`;
    if (overlay === "inbox") content = needsOwner() ?
      `<div class="results"><small>hono-crud · #12</small>${sessionRow(0)}<p>${labels[task.stage]}</p></div>` :
      `<p>Checks are running. No pending decisions.</p>`;
    return `<aside class="projects" aria-label="${title}">
      <div class="bar"><strong>${title}</strong><span class="fill"></span>
        ${size==="phone" ? button("search","search","Search sessions")+button("inbox","inbox","Review inbox") : ""}
        ${overlay || size!=="wide" ? button("close-side","close","Return to session") :
          folded.size===projectKeys.length ? button("fold","unfold","Expand all projects") : button("fold","fold","Collapse all projects")}</div>
      <div class="scroll tree" data-scroll="${overlay || 'tree'}">${content}</div>
      <div class="account"><span class="initial">S</span><div><strong>Simon</strong><small>Project owner</small></div></div>
    </aside>`;
  }

  function changeRows() {
    return `<div class="file-links">${files.map(({name},i) =>
      `<button data-do="file-${i}">${glyph("code")} src/${name} ${totals(i)}${glyph("next")}</button>`).join("")}</div>`;
  }
  function managedReply() {
    if (task.stage === "interrupted") return `<p>The app closed while the agent was reading <code>src/app.js</code>.</p>
      <p>Its last saved step was checking how tasks are ordered. The worker may still be running.</p>`;
    if (!hasPatch()) return `<p>“The route is ready.”</p>
      <p class="negative">${status("error","The runner observed HTTP 200 instead of 400.")}</p>
      <p>I’m correcting the zero case. The runner will check all three requests again.</p>`;
    return `<p>I added the optional <code>limit</code> parameter. Requests without a limit still return every task in the original order.</p>
      <p>A zero limit now returns <code>400</code>. I added tests for both the limit and the error response.</p>
      ${changeRows()}
      <button class="evidence-link" data-do="checks">${status("passed","All 3 checks passed","positive")}${glyph("next")}</button>`;
  }
  function activity() {
    const stopped = task.stage === "interrupted";
    return `<details class="activity" ${trace?"open":""}>
      <summary>${glyph("next")}${stopped ? "Interrupted" : hasPatch() ? "Worked for 1m 42s · 2 files" : "Attempt 1 · 2 files"}</summary>
      <div>Read src/app.js${stopped ? "" : "<br>Edited the route and its tests<br>8c05bf2 · One check failed"}${hasPatch()?"<br>f31b20d · Reran all checks":""}</div></details>`;
  }
  function conversation() {
    const [projectName,title,,prompt,reply] = sessions[current];
    const brief = current === 0;
    const open = size === "wide" || size === "pair";
    const body = `<div class="chat-log">
      <div class="request">${prompt || request}</div>
      ${brief ? activity() : ""}
      <div class="speaker">${mark()}<strong>${!brief ? "Magenta" : task.stage==="interrupted" ? "Saved activity" : "Built-in agent"}</strong>
        <small>${brief ? "Managed · #12" : "Private chat"}</small></div>
      ${brief ? managedReply() : `<p>${reply}</p>`}
      ${brief ? `<button data-do="details" class="task-link">${glyph("brief")} Task #12
        <span class="${hasPatch()?"accent":"caution"}">${labels[task.stage]}</span>${glyph("next")}</button>` : ""}
      </div>`;
    return `<section class="thread" aria-label="Active session">
      <div class="bar">${size==="phone"?button("projects","sidebar","Open projects"):""}
        <strong>${projectName}</strong><span class="slash">/</span><span class="clip" title="${title}">${title}</span><span class="fill"></span>
        ${brief ? button("log",transcript?"chat":"terminal",transcript?"Return to conversation":"View read-only run log",`aria-pressed="${transcript}"`)
          +button("tools","context",showTools && open?"Hide project tools":"Show project tools",`aria-expanded="${showTools && open}"`) : ""}
      </div>
      <div class="scroll" data-scroll="thread-${current}-${transcript}" tabindex="0">${brief && transcript ? runLog() : body}</div>
      <div class="composer">
        <textarea rows="2" id="draft" aria-label="Private draft for ${title}" placeholder="Draft a private follow-up…"></textarea>
        <div>${status("lock","Private draft")}<span class="fill"></span>${status("branch",brief?"hono-crud-12":projectName)}</div>
      </div>
    </section>`;
  }

  function runLog() {
    return `<div class="run-log">
      <small>Read-only run log · hono-crud-12</small>
      <pre>${task.stage==="interrupted" ? "Read src/app.js\n\nLast saved event. Worker state unknown." :
        "8c05bf2  Run approved checks\n\nGET /tasks          200\nGET /tasks?limit=2  200\nGET /tasks?limit=0  200  expected 400\n\n" +
        (hasPatch()?"f31b20d  Rerun approved checks\n\nGET /tasks          200\nGET /tasks?limit=2  200\nGET /tasks?limit=0  400\n\n3 passed":"Correcting · 1 of 1")}</pre></div>`;
  }
function diff({name, lines, first}, index) {
    let old = first, next = first;
    const rows = lines.map(line => {
      const add = line.startsWith("+"), remove = line.startsWith("-");
      const source = add ? "" : old++;
      const target = remove ? "" : next++;
      const found = index === 0 && target === findingLine;
      return `<div class="source ${add?"insert":remove?"delete":""}" ${found?'id="marked" tabindex="-1"':""}>
        <span>${source}</span><span>${target}</span><span>${line[0]}</span><code>${syntax(line.slice(1))}</code></div>`;
    }).join("");
    return `<details id="file-${index}" class="diff" ${(index?secondFile:firstFile)?"open":""}>
      <summary>${glyph("next")}${glyph("code")}src/${name}${totals(index)}</summary>
      <div class="hunk">@@ -${first},${old-first} +${first},${next-first} @@</div>${rows}</details>`;
  }
  function report() {
    if (task.stage === "interrupted") return `<div class="report">
      ${status("pause","Worker status unknown","caution")}
      <h2>Inspect the checkout</h2><p>The last saved event was reading <code>src/app.js</code> in <code>hono-crud-12</code>.</p>
      <p>No check report is available. Check for an active writer before starting another attempt.</p>
      <button class="button" data-do="inspect">${glyph("terminal")}View saved log</button></div>`;
    const corrected = hasPatch();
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
  function brief() {
    return `<div class="report"><small>Task #12 · Approved brief</small>
      <h2>Limit task results</h2><p>${request}</p>
      <h3>Approved checks</h3>
      ${checks(task).map(([route,value])=>row(`<code>${route}</code>`,value)).join("")}
      <h3>Permission</h3>
      <p>The built-in agent can edit and test in <code>hono-crud-12</code>. One correction is allowed. Applying to <code>main</code> requires the owner.</p>
    </div>`;
  }
  function decision() {
    if (!hasPatch()) return "";
    let actions;
    if (!ready()) actions = `<div class="applied">${status("branch","Waiting for commit")}<small>Both files changed locally. The finding stays open.</small></div>`;
    else if (confirm) actions = `<div class="confirm"><strong>Apply both files to local main?</strong>
      <p>Apply <code>${candidate(task)}</code> to <code>61ad804</code>. Maya can see the excerpt. Only you can apply. Her finding stays open. You commit separately.</p>
      <div class="lineup"><button class="button plain" data-do="cancel">Cancel</button>
      <button class="button primary" data-do="apply">Apply 2 files</button></div></div>`;
    else actions = `<div class="lineup"><button data-do="checks">${status("passed","3 checks passed","positive")}</button>
      <button class="button primary" data-do="confirm">Review and apply ${glyph("arrow")}</button></div>`;
    return `<div class="review-end"><div class="finding">
      <span class="initial">M</span><strong>Maya</strong><small>1 open</small>
      <button data-do="jump">src/app.js:${findingLine}${glyph("next")}</button>
      <p>Can we document the 400 response in the README?</p>
      </div>${actions}</div>`;
  }
  function tools() {
    const tabs = hasPatch() ? ["Changes","Checks","Brief"] : ["Checks","Brief"];
    const pair = size === "pair" || size === "wide";
    return `<section class="tools" aria-label="Project tools">
      <div class="bar">
        ${!pair ? button("back","back","Back to session") : ""}
        <div role="tablist" aria-label="Task #12">
        ${tabs.map(tab => `<button id="tab-${tab}" role="tab" aria-controls="tool-content"
          aria-selected="${tab===tool}" tabindex="${tab===tool?0:-1}" data-do="tab-${tab}">
          ${glyph(tab==="Checks"?"passed":tab.toLowerCase())}${tab}</button>`).join("")}
        </div>
        <span class="fill"></span>
        ${pair ? button("expand",expanded?"restore":"expand",expanded?"Restore split":"Expand tools")
          +button("back","close","Close project tools") : ""}
      </div>
      <div class="branch">${glyph("branch")}hono-crud-12 ${glyph("arrow")} <strong>main</strong>
        ${tool === "Changes" ? totals() : ""}</div>
      <div class="scroll" role="tabpanel" id="tool-content" tabindex="0" aria-labelledby="tab-${tool}" data-scroll="${tool}">
        ${tool==="Changes" ? files.map(diff).join("") : tool==="Checks" ? report() : brief()}
      </div>
      ${decision()}
    </section>`;
  }
function readPlace() {
    for (const area of $$("[data-scroll]",desktop)) offsets.set(area.dataset.scroll,[area.scrollLeft,area.scrollTop]);
    const input = $("#draft");
    if (input) drafts.set(current,[input.value,input.selectionStart,input.selectionEnd,input.selectionDirection]);
    firstFile = $("#file-0")?.open ?? firstFile;
    secondFile = $("#file-1")?.open ?? secondFile;
    trace = $(".activity")?.open ?? trace;
  }
  function filter() {
    const rows = $$(".results button");
    rows.forEach((b,i) => { b.hidden = !sessions[i].slice(0,2).join(" ").toLowerCase().includes(query.trim().toLowerCase()); });
    $(".results p").hidden = rows.some(b=>!b.hidden);
  }
  function paint(focus) {
    const narrow = size==="phone" || size==="single";
    const browsing = overlay || (side ?? size==="wide");
    const panel = current===0 && showTools && !typingInSinglePane;
    const replace = browsing && (narrow || (size==="pair" && panel));
    desktop.innerHTML = (size==="phone"?"":rail()) + (browsing ? projectList() : "") +
      (replace ? "" : ((panel && (expanded || narrow) ? "" : conversation()) + (panel ? tools() : "")));
    if ($("#search")) {
      $("#search").value = query;
      filter();
    }
    const draft = $("#draft");
    const saved = draft && drafts.get(current);
    if (saved) {
      draft.value = saved[0];
      draft.setSelectionRange(saved[1],saved[2],saved[3]);
    }
    for (const area of $$("[data-scroll]",desktop)) {
      const place = offsets.get(area.dataset.scroll);
      if (place) area.scrollTo(...place);
    }
    if (focus) {
      const el = $(focus,desktop) || $("#draft") || $('[aria-selected="true"]') || $("button",desktop);
      el.focus({preventScroll:true});
      el.scrollIntoView({block:el.matches(".diff summary") ? "start" : "nearest",inline:"nearest"});
    }
  }
  function reset(id) {
    example = id;
    task = exampleTask(id);
    current = 0;
    tool = hasPatch() ? "Changes" : "Checks";
    firstFile = true;
    typingInSinglePane = false;
    showTools = true;
    side = undefined;
    expanded = confirm = overlay = transcript = trace = secondFile = false;
    offsets.clear();
    folded.clear();
    query = "";
    for (const el of $$("[data-case]")) el.setAttribute("aria-pressed",el.dataset.case===id);
    paint();
    announce(labels[task.stage]);
  }
  function go(action) {
    readPlace();
    const wasOverlay = overlay;
    let focus = `[data-do="${action}"]`;
    function openPanel(next) {
      current = 0;
      typingInSinglePane = false;
      overlay = false;
      if (size!=="wide") side = false;
      showTools = true;
      tool = next;
      focus = "#tab-" + next;
    }
    if (action==="fold") {
      if (folded.size===projectKeys.length) folded.clear();
      else projectKeys.forEach(name=>folded.add(name));
    } else if (action==="projects" || action==="close-side") {
      if (!overlay || action==="projects") side = action==="projects" && !(overlay || (side ?? size==="wide"));
      overlay = false;
      if (wasOverlay && action==="close-side") focus = `[data-do="${wasOverlay}"]`;
      else focus = side ? '[data-do="session-'+current+'"]' : '[data-do="projects"]';
    } else if (action==="search" || action==="inbox") {
      overlay = overlay===action ? false : action;
      query = "";
      focus = overlay==="search" ? "#search" : overlay ? '.results button' : focus;
    } else if (action.startsWith("project-")) {
      const name = projectKeys[Number(action.slice(8))];
      if (folded.has(name)) folded.delete(name);
      else folded.add(name);
    } else if (action.startsWith("session-")) {
      overlay = confirm = expanded = false;
      current = Number(action.slice(8));
      if (size!=="wide") side = false;
      if (wasOverlay==="inbox") openPanel(hasPatch()?"Changes":"Checks");
      else {
        if (size==="phone" || size==="single") showTools = false;
        focus = "#draft";
      }
    } else if (action==="log" || action==="inspect") {
      transcript = action==="inspect" || !transcript;
      if (action==="inspect") {
        expanded = false;
        showTools = size==="wide" || size==="pair";
        focus = '[data-do="log"]';
      }
    } else if (action==="tools" && !$(".tools")) openPanel(tool);
    else if (action==="tools" || action==="back") {
      showTools = expanded = confirm = false;
      focus = "#draft";
    } else if (action==="expand") expanded = !expanded;
    else if (action==="pending") {
      if (!needsOwner()) return go("inbox");
      openPanel(hasPatch() ? "Changes" : "Checks");
      focus = confirm ? '[data-do="cancel"]' : ready() ? '[data-do="confirm"]' : "#tool-content";
    } else if (action.startsWith("tab-")) openPanel(action.slice(4));
    else if (action==="checks") openPanel("Checks");
    else if (action==="details") openPanel("Brief");
    else if (action==="jump" || action.startsWith("file-")) {
      openPanel("Changes");
      const second = action==="file-1";
      if (second) secondFile = true;
      else firstFile = true;
      focus = action==="jump" ? "#marked" : second ? "#file-1 summary" : "#file-0 summary";
    } else if (action==="confirm" && ready()) {
      confirm = true;
      focus = '[data-do="cancel"]';
    } else if (action==="cancel") {
      confirm = false;
      focus = '[data-do="confirm"]';
    } else if (action==="apply" && confirm && advance(task,"apply")) {
      confirm = false;
      focus = "#tool-content";
      announce(labels[task.stage]);
    }
    paint(focus);
  }

  desktop.addEventListener("click",event=>{
    const button = event.target.closest("button[data-do]");
    if (button) go(button.dataset.do);
  });
  desktop.addEventListener("input",event=>{
    if (event.target.id==="search") {
      query = event.target.value;
      filter();
    }
  });
  document.addEventListener("keydown",event=>{
    if ($("#workspace").hidden || event.isComposing) return;
    if (event.key==="F8") {
      event.preventDefault();
      go("pending");
    } else if (event.key==="Escape") {
      if (overlay || (size!=="wide" && side)) go("close-side");
      else if (event.target.id==="marked") $('[data-do="jump"]').focus();
      else if (confirm) go("cancel");
      else if (expanded) go("expand");
      else if ($(".tools")) go("back");
    } else if (event.target.role==="tab" && ["ArrowRight","ArrowLeft"].includes(event.key)) {
      event.preventDefault();
      const tabs = $$('[role="tab"]');
      const step = event.key==="ArrowRight" ? 1 : -1;
      go(tabs[(tabs.indexOf(event.target)+step+tabs.length)%tabs.length].dataset.do);
    }
  });
  function fit() {
    const width = frame.clientWidth / parseFloat(theme.fontSize);
    if (!width) return;
    const next = width >= 66.75 ? "wide" : width >= 52.75 ? "pair" : width >= 35 ? "single" : "phone";
    if (next === size) return;
    readPlace();
    side = undefined;
    size = next;
    const el = document.activeElement;
    typingInSinglePane = (size==="phone" || size==="single") && (typingInSinglePane || el.id==="draft");
    const focus = desktop.contains(el) ? (el.id ? "#"+el.id : el.dataset.do ? `[data-do="${el.dataset.do}"]` : "#draft") : "";
    paint(focus);
  }
  for (const el of $$("[data-case]")) el.onclick = () => {
    readPlace();
    reset(el.dataset.case);
  };
  $("#compact").onclick = event => {
    event.currentTarget.setAttribute("aria-pressed",frame.classList.toggle("compact"));
    fit();
  };
  $("#reset").onclick = () => {
    drafts.clear();
    reset(example);
  };
  const initial = new URLSearchParams(location.search).get("case");
  reset(["correction","recovery"].includes(initial) ? initial : "feedback");
  fit();
  const observer = new ResizeObserver(fit);
  observer.observe(frame);
  observer.observe($(".identity .monogram"));
})();
