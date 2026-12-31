// Local examples only. A stage is shared by the task, session, board and inbox.
// Navigation never triggers an event. Only the simulation strip advances time.
const request = "Add a limit to GET /tasks. Keep the default order and reject zero.";
const labels = {
  none: "No task yet", draft: "Editing the brief", saved: "Brief saved",
  planning: "Plan ready for critique", critique: "Critique ready", approved: "Approved · Not started",
  running: "Implementing", question: "Agent needs a reply", correcting: "Correcting · 1 of 1", failed: "Needs your decision",
  unavailable: "Checks unavailable", stopped: "Stopped", interrupted: "Worker status unknown",
  passed: "Ready to review", stale: "Target moved", returned: "Changes requested",
  applied: "Waiting for commit", committed: "Verify commit", verified: "1 of 1 integrated"
};

function newTask() {
  return {
    stage: "none", brief: request, limit: "2", zero: "", extra: false,
    planned: false, shared: false, finding: false, answer: "", inspected: false, revision: 1
  };
}

function checks(t) {
  const rows = [
    ["GET /tasks", "200 · a, b, c", "src/app.test.js · Lists tasks in order"],
    ["GET /tasks?limit=" + t.limit, t.limit === "2" ? "200 · a, b" : "200 · a", "Suggested from the request"],
    ["GET /tasks?limit=0", t.zero, "Suggested from the request"]
  ];
  if (t.extra) rows.push(["GET /tasks?limit=5", "200 · a, b, c", "Added by you"]);
  return rows;
}

function boardStage(t) {
  switch (t.stage) {
    case "none": return "";
    case "draft": case "saved": return "Brief";
    case "planning": return "Plan review";
    case "critique": return "Your decision";
    default: return "Approved";
  }
}
function active(t) { return ["running", "question", "correcting"].includes(t.stage); }
function pending(t) {
  return ["critique", "question", "failed", "unavailable", "interrupted", "passed", "stale", "applied", "committed"].includes(t.stage);
}
function successful(t) {
  return ["passed", "applied", "committed", "verified", "stale", "returned"].includes(t.stage);
}
function candidate(t) { return t.zero === "422" ? "2c4e998" : "f31b20d"; }
function secondFailure(t) { return t.zero === "422" ? "400" : "422"; }

// An unavailable check, an interruption and an observed failure are separate
// events. There is no transition from a second failure to another run.
const events = {
  none: { capture: "draft" },
  draft: { save: "saved" },
  saved: { revise: "draft", plan: "planning", approve: "approved", delegate: "running" },
  planning: { critique: "critique", revise: "draft" },
  critique: { revise: "draft", approve: "approved", delegate: "running" },
  approved: { delegate: "running", revise: "draft" },
  running: { ask: "question", failure: "correcting", offline: "unavailable", interrupt: "interrupted", stop: "stopped" },
  question: { answer: "running", stop: "stopped" },
  correcting: { success: "passed", again: "failed", stop: "stopped" },
  passed: { share: "passed", comment: "passed", move: "stale", apply: "applied", sendBack: "returned" },
  applied: { commit: "committed" },
  committed: { verify: "verified" }
};
function advance(t, event, reply = "") {
  const stage = events[t.stage]?.[event];
  if (!stage) return false;
  if (event === "save" && (!t.brief.trim() || !["400", "422"].includes(t.zero))) return false;
  if (event === "revise") {
    t.planned = false;
    t.revision++;
  }
  if (event === "plan") t.planned = true;
  if (event === "ask" && t.answer) return false;
  if (event === "answer") {
    if (!reply.trim()) return false;
    t.answer = reply.trim();
  }
  if (event === "share") {
    if (t.shared) return false;
    t.shared = true;
  }
  if (event === "comment") {
    if (!t.shared || t.finding) return false;
    t.finding = true;
  }
  t.stage = stage;
  return true;
}

// Each example replays the same fixture, including the private branch.
function exampleTask(id) {
  const t = newTask();
  const saved = ["capture", "save"];
  const running = [...saved, "delegate"];
  const correction = [...running, "failure"];
  const result = [...correction, "success"];
  const applied = [...result, "apply"];
  const paths = {
    brief: ["capture"], scope: saved, working: running, correction,
    question: [...running, "ask"], result, feedback: [...result, "share", "comment"],
    applied, verified: [...applied, "commit", "verify"],
    paused: [...correction, "again"], unavailable: [...running, "offline"],
    stale: [...result, "move"], recovery: [...running, "interrupt"],
    overview: correction, board: saved, direct: [], config: []
  };
  for (const event of paths[id] ?? []) {
    if (event === "save") t.zero = "400";
    if (!advance(t, event)) throw new Error("Invalid sample event " + event);
  }
  return t;
}
