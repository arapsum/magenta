// Task #12. Other panels link here instead of issuing their own approvals.
function taskDetail() {
  const back = s.origin === "inbox" ? button("inbox", "Inbox", "quiet", "back") : button("board", "Board", "quiet", "back");
  return `<div class="crumb">${back}<span>hono-crud / #12</span><span>Rev ${t.revision}</span></div>
    <div class="scroll task" data-scroll="task-${t.stage}-${s.mode}">
      <h2 tabindex="-1">Add a limit to GET /tasks</h2>
      ${taskContent()}
    </div>`;
}

function taskContent() {
  if (s.mode === "scope") return scope();
  if (s.mode === "share") return sharePreview();
  if (s.mode === "review") return reviewDecision();
  if (s.mode === "stop") return `<h3>Stop attempt ${t.stage === "correcting" ? 2 : 1}?</h3>
    <p>The built-in agent will stop writing to <code>hono-crud-12</code>. Keep the checkout for inspection.</p>
    ${actions(button("stop", "Stop attempt", "primary"), button("resumeView", "Keep running"))}`;
  switch (t.stage) {
    case "draft": return draft();
    case "saved": case "approved": case "planning": case "critique": return savedBrief();
    case "running": case "question": case "correcting": return monitor();
    case "failed": case "interrupted": case "unavailable": case "stopped": case "stale": case "returned":
      return blocked();
    case "passed": return `${report("passed")}${pastReport()}
      <h3>Ready for your decision</h3>
      ${t.shared ? finding() : "<p>Review the full diff yourself or invite Maya to look at a selected excerpt. Nothing has been published.</p>"}
      ${actions(button("review", t.shared ? "Review change" : "Review privately", "primary"),
        !t.shared && button("sharePreview", "Share revision", "", "people"))}`;
    case "applied": case "committed": case "verified": return delivery();
  }
}

function draft() {
  return `<label class="field">Brief
    <textarea rows="2" data-field="brief" maxlength="420">${esc(t.brief)}</textarea></label>
    <p class="hint">Only the selected request is included. This sample keeps the same endpoint when you edit the wording.</p>
    <h3>Suggested checks</h3>
    <div class="checklist">
      <div><strong>GET /tasks</strong><code>200 · a, b, c</code>
        <small>Existing test · src/app.test.js · Lists tasks in order</small></div>
      <div><label>GET /tasks?limit=<select data-field="limit" aria-label="Positive limit">
        <option ${t.limit === "1" ? "selected" : ""}>1</option><option ${t.limit === "2" ? "selected" : ""}>2</option></select></label>
        <code id="positive">${checks(t)[1][1]}</code><small>Suggested from the request</small></div>
      <div><label for="zero">GET /tasks?limit=0</label>
        <select id="zero" data-field="zero" required aria-label="Expected status for a zero limit">
          <option value="">Set status…</option>
          <option value="400" ${t.zero === "400" ? "selected" : ""}>400 · Bad request</option>
          <option value="422" ${t.zero === "422" ? "selected" : ""}>422 · Unprocessable</option>
        </select><small>Suggested from the request · You decide what “reject” means</small></div>
    </div>
    <label class="check"><input type="checkbox" data-field="extra" ${t.extra ? "checked" : ""}>
      Also test limit=5 with only three tasks (200 · a, b, c)</label>
    <p class="hint" id="validation">${validation()}</p>
    <div class="actions"><button class="primary" data-act="save" ${canSave() ? "" : "disabled"}>Confirm checks and save brief</button>
    ${button("chat", "Back to chat")}</div>`;
}
function canSave() { return t.brief.trim() && t.zero; }
function validation() {
  if (!t.brief.trim()) return "Enter a brief before saving.";
  if (!t.zero) return "Set the expected response for zero to continue.";
  return "Save " + checks(t).length + " required checks. Saving starts no work.";
}
function savedBrief() {
  const approved = t.stage === "approved";
  const planning = t.stage === "planning";
  return `<p class="tag">${labels[t.stage]}</p><p>${esc(t.brief)}</p>
    ${t.planned ? planDetails() : ""}
    ${report("expected")}
    ${planning ? "<p>Ask the critic to check the proposed approach before approval.</p>" :
      "<p>Review the agent, checkout and limits before starting work.</p>"}
    ${actions(planning ? button("critique", "Run critique", "primary") : button("scope", "Review delegation", "primary"),
      !approved && !planning && button("approve", "Approve only"),
      t.stage === "saved" && button("plan", "Plan & review"), button("revise", "Edit brief", "quiet"))}
    <p class="hint">${approved ? "Editing creates a new revision and clears approval." :
      "Planning is optional. Approval alone starts no work."}</p>`;
}
function planDetails() {
  return `<div class="callout"><b>Planner</b><p>Preserve the unfiltered response. Validate the query before slicing the ordered list.</p>
    ${t.stage !== "planning" ? `<b>Independent critique</b><p>Reject zero explicitly. The agreed status is ${t.zero}. Run the original ordering test too.</p>` : ""}</div>`;
}
function scope() {
  return `<h3>Review delegation</h3>
    <p>${esc(t.brief)}</p>
    ${t.planned ? planDetails() : ""}
    ${rows([["Agent", "Built-in · Managed"], ["Base", "main · 61ad804"], ["Separate checkout", "hono-crud-12"],
      ["Time for both attempts", "10 min total"], ["Automatic correction", "1 at most"]])}
    <p>Allow edits in this checkout only. OpenAI receives the brief, relevant code and failed observations. Checks run offline.</p>
    <details><summary>${checks(t).length} confirmed checks</summary>${report("expected")}</details>
    <p class="hint">A failed check allows one correction and a full rerun. A second failure pauses work. You approve integration separately.</p>
    ${actions(button("delegate", t.stage === "approved" ? "Delegate" : "Approve and delegate", "primary"), button("resumeView", "Back to brief"))}`;
}

function report(type) {
  const expected = type === "expected";
  const first = type === "first";
  const ok = type === "passed";
  const list = checks(t);
  const id = first ? "8c05bf2" : ok ? candidate(t) : "7df53a8";
  const actual = first ? "200" : secondFailure(t);
  const caption = expected ? "Confirmed checks" : (ok ? list.length : list.length - 1) + " of " + list.length + " checks passed";
  return `<h3>${caption}</h3>
    ${expected ? "" : `<small>Attempt ${first ? 1 : 2} · Candidate <code>${id}</code> · Offline runner</small>`}
    <div class="checklist">${list.map(([name, output, source], i) => {
      const fail = i === 2 && !expected && !ok;
      return `<div class="${fail ? "mismatch" : ""}"><code>${name}</code>
        <strong>${expected ? output : fail ? "× Failed" : "✓ " + output}</strong>
        ${fail ? `<small>Expected HTTP ${t.zero} · Received HTTP ${actual}</small>` : expected ? `<small>${source}</small>` : ""}</div>`;
    }).join("")}</div>`;
}
function pastReport() {
  return `<details><summary>Attempt 1 · Failed on zero</summary>${report("first")}</details>`;
}

const questionText = "Should the response use the existing JSON error format for zero?";
function monitor() {
  const correcting = t.stage === "correcting";
  if (t.stage === "question") return `<p class="tag">Waiting for you · Attempt 1</p>
    <h3>Built-in agent · hono-crud-12</h3><p>${questionText}</p>
    <label class="field">Reply to the agent
      <textarea rows="3" data-field="reply" maxlength="240" placeholder="Keep the existing format.">${esc(s.reply)}</textarea></label>
    <p class="hint">The agent receives text only. Access and checks stay fixed. The agreed status is ${t.zero}.</p>
    <div class="actions"><button data-act="answer" class="primary" ${s.reply.trim() ? "" : "disabled"}>Reply and resume</button>
      ${button("confirmStop", "Stop…")}</div>`;
  return `<p class="tag">${labels[t.stage]}</p>
    ${correcting ? report("first") + "<p>The first worker stopped. The same agent is correcting the zero case. All checks will run again. Integration is blocked.</p>"
      : "<p>The agent is editing the route in its own checkout. You can keep working elsewhere.</p>"}
    ${rows([["Agent", "Built-in · Managed"], ["Working in", "hono-crud-12"], ["Target unchanged", "main · 61ad804"],
      ["Remaining", correcting ? "6 of 10 min" : "9 of 10 min"]])}
    <details><summary>Approved brief and checks</summary><p>${esc(t.brief)}</p>${report("expected")}</details>
    ${actions((onePane() || s.main !== "agent") && button("agent", "View session", "", "activity"), button("confirmStop", "Stop…"))}`;
}
function blocked() {
  const explanation = {
    failed: "The correction failed. Both reports are kept. Another attempt requires a new decision.",
    unavailable: "The offline runner could not start. There is no trusted result. No correction was used.",
    interrupted: "Magenta closed while the agent was reading src/app.js. No process has been started on reopen.",
    stopped: "The worker stopped. Your project is unchanged.",
    stale: "The target moved from 61ad804 to 09aa320. The earlier report is out of date. Prepare a fresh candidate and rerun checks before approval.",
    returned: "The candidate was returned for changes. No new attempt has been authorized."
  };
  return `<p class="tag">Integration blocked</p><h3>${labels[t.stage]}</h3>
    <p>${explanation[t.stage]}</p>
    ${t.stage === "failed" ? report("failed") + pastReport() : ""}
    ${t.stage === "stale" ? `<details><summary>Previous evidence</summary>${report("passed")}</details>` : ""}
    ${rows([["Checkout", "hono-crud-12"], ["Project target", "main · " + (t.stage === "stale" ? "09aa320" : "61ad804")]])}
    ${t.stage === "interrupted" ? (t.inspected ?
      `<div class="callout"><b>Checkout found · Writer unconfirmed</b><p>The original process may still be writing. Retry and reclaim remain blocked.</p></div>` :
      button("inspect", "Inspect checkout", "primary")) : ""}
    ${actions((onePane() || s.main !== "agent") && button("agent", "View session"), button("board", "Back to board"))}`;
}
function excerpt() {
  return `if (!Number.isInteger(n) || n &lt; 1) {
  return c.json({ error: 'Invalid limit' }, ${t.zero})
}`;
}

function diff() {
  return `<div class="patch"><div class="file-title">src/app.js <small>61ad804 → ${candidate(t)}</small></div>
    <pre><del>- return c.json([...items.values()])</del>
<ins>+ const tasks = [...items.values()]
+ const limit = c.req.query('limit')
+ if (limit === undefined) return c.json(tasks)
+ const n = Number(limit)
+ ${excerpt().replaceAll("\n", "\n+ ")}
+ return c.json(tasks.slice(0, n))</ins></pre></div>`;
}

function finding() {
  if (!t.finding) return `<div class="callout"><b>Shared with Maya</b><p>No findings yet. You can decide without waiting.</p></div>`;
  return `<div class="callout"><b>Maya · 1 open finding</b>
    <small>src/app.js · ${candidate(t)}</small>
    <p>Can we document the ${t.zero} response in the README?</p>
    <small>You can proceed. The finding stays open.</small></div>`;
}
function sharePreview() {
  return `<h3>Share with Maya?</h3>
    <p>Maya is the only other person in this room. She’ll receive just these lines, their file name and the revision.</p>
    <div class="patch"><div class="file-title">src/app.js <small>${candidate(t)}</small></div><pre>${excerpt()}</pre></div>
    <p class="hint">Your conversation, notes, test logs and local folder stay private. Shared copies cannot be recalled.</p>
    ${actions(button("share", "Share excerpt", "primary"), button("resumeView", "Cancel"))}`;
}
function reviewDecision() {
  return `<p class="tag">${t.shared ? "Shared excerpt · Maya" : "Private review"}</p>
    ${onePane() ? diff() : ""}
    <details><summary>✓ All ${checks(t).length} checks passed · ${candidate(t)}</summary>${report("passed")}</details>
    ${t.shared ? finding() : "<p>No excerpt has been sent to a teammate.</p>"}
    ${rows([["Apply candidate", candidate(t)], ["Local target", "main · 61ad804"]])}
    <p>Apply this patch to your working tree. You commit separately.</p>
    ${actions(button("apply", "Approve and apply", "primary"), button("sendBack", "Request changes"), button("resumeView", "Back to results", "quiet"))}`;
}

function delivery() {
  const verified = t.stage === "verified";
  const waiting = t.stage === "applied";
  return `<p class="tag">${verified ? "1 of 1 integrated" : "0 of 1 integrated"}</p>
    <h3>${verified ? "Verified on main" : waiting ? "Waiting for your commit" : "A project commit was found"}</h3>
    <p>${verified ? "The commit contains the reviewed change. Dependent tasks can start." :
      waiting ? "The patch is in your working tree. Review, stage and commit the files on main. Dependent tasks are still blocked." :
      "Verify that the commit contains the reviewed change before releasing dependent work."}</p>
    ${rows([["Reviewed candidate", candidate(t)], ["Project", waiting ? "main · Working tree" : "main · 845da90"],
      ["Review", t.finding ? "Maya · 1 open" : t.shared ? "Maya · No findings" : "Private"]])}
    ${!verified && !waiting ? button("verify", "Verify commit", "primary") : ""}
    ${t.shared ? finding() : ""}
    <details><summary>Final checks</summary>${report("passed")}</details>${pastReport()}
    ${actions(button("board", "Back to board"), button("changes", "View change"))}`;
}
