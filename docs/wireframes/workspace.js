const frame = document.querySelector("#frame");
const workspace = document.querySelector("#workspace");
const simulation = document.querySelector("#simulation");
const sample = document.querySelector("#example");
const size = document.querySelector("#size");
const statusLine = document.querySelector("#status");
let t, s;
const scrollPositions = new Map();
const narrow = () => frame.clientWidth < 920;
const onePane = () => Boolean(s.dock && (narrow() || s.expanded));

function loadExample(id) {
  t = exampleTask(id);
  scrollPositions.clear();
  s = {
    main: "chat", dock: "board", menu: false, expanded: false, origin: "chat", mode: "",
    list: false, terminal: false, settings: "agents", boardState: "",
    draft: "", notes: "", personal: "", sandbox: "", reply: "", dockFraction: .5
  };
  if (id === "chat" && narrow()) s.dock = "";
  if (id === "brief" || id === "scope") {
    s.dock = "task";
    if (id === "scope") s.mode = "scope";
  }
  if (boardStage(t) === "Approved") {
    s.main = "agent";
    s.dock = "task";
  }
  switch (id) {
    case "feedback": s.main = "diff"; s.mode = "review"; break;
    case "question": page("personal"); break;
    case "recovery": page("inbox"); break;
    case "overview": page("overview"); break;
    case "board": s.expanded = true; break;
    case "empty": page("other"); break;
    case "loading": case "error": s.boardState = id; break;
    case "direct": page("direct"); s.terminal = true; break;
    case "config": page("config"); break;
  }
  sample.value = "";
  render("", true);
}

function page(name, dock = "") {
  Object.assign(s, {main: name, dock, menu: false, expanded: false, mode: "", origin: name});
}
function openTask(mode = "") {
  if (["inbox", "overview"].includes(s.main)) s.origin = s.main;
  if (!["agent", "chat", "diff"].includes(s.main)) {
    s.main = boardStage(t) === "Approved" && t.stage !== "approved" ? "agent" : "chat";
  }
  s.menu = false;
  s.dock = "task";
  s.mode = mode;
  if (mode === "review") {
    s.main = "diff";
    s.expanded = false;
  } else if (s.main === "diff") s.main = "agent";
}
function panel(name) {
  if (!["agent", "chat", "direct"].includes(s.main)) s.main = "chat";
  Object.assign(s, { dock: name, mode: "", origin: s.main, menu: false });
}
function closeDock() {
  page(s.main === "diff" ? "agent" : s.main);
}

function projectTab() {
  if (!s.projectView) return page("chat");
  const { stage, ...view } = s.projectView;
  Object.assign(s, view, { menu: false });
  // An event in the background may have retired an old decision.
  if (stage !== t.stage && s.dock === "task") openTask();
}

// Simulated external events sit outside the application frame. They are
// deliberately separate from actions that the owner would actually take.
function simulationButtons() {
  const scenarios = {
    running: [["failure","Finish first run"],["offline","Runner offline"],["interrupt","App closes"]],
    correcting: [["success","Rerun passes"],["again","Rerun fails"]],
    passed: [["move","Target moves"]],
    applied: [["commit","Owner commits on main"]]
  };
  if (!t.answer) scenarios.running.push(["ask","Agent asks"]);
  if (t.shared && !t.finding) scenarios.passed.unshift(["comment","Maya comments"]);
  const items = s.boardState === "loading" ? [["load","Board loads"],["loadError","Read fails"]] :
    scenarios[t.stage];
  if (!items) return "";
  return `<strong>Simulate · hono-crud${s.boardState ? "" : " #12"}</strong>${items.map(([k,v])=>button(k,v)).join("")}`;
}

function dispatch(action) {
  let focus = "";
  rememberScroll();
  if (advance(t, action, s.reply)) {
    s.boardState = "";
    if (action === "delegate") page("agent", "task");
    else if (action === "interrupt") page("inbox");
    else if (action === "capture") openTask();
    else if (["failure","success","offline","again","move","commit","ask","comment"].includes(action)) {
      // A background result updates the inbox without taking over another project.
      if (s.dock === "task" && action !== "comment") openTask();
    } else openTask();
    if (action === "capture" || action === "revise") focus = "brief";
    if (action === "share") openTask("review");
    if (action === "save") focus = "scope";
    if (action === "answer") s.reply = "";
  } else switch (action) {
    case "menu": s.menu = !s.menu; focus = "menu"; break;
    case "projectTab": projectTab(); break;
    case "overview": case "personal": case "other": case "config": case "inbox":
      page(action); break;
    case "chat": page("chat"); focus = "draft"; break;
    case "direct": page("direct"); break;
    case "directChat": case "terminal": s.terminal = action === "terminal"; focus = action; break;
    case "agents": case "providers": case "policy": s.settings = action; focus = action; break;
    case "agent": page("agent", narrow() ? "" : "task"); break;
    case "task": case "inboxItem": openTask(); break;
    case "inboxNext": pending(t) ? openTask() : page("inbox"); break;
    case "board": case "changes": case "files": case "notes":
      panel(action); if (action === "board") focus = "task"; break;
    case "loadError": s.boardState = "error"; break;
    case "load": s.boardState = ""; break;
    case "list": s.list = !s.list; focus = "list"; break;
    case "close": closeDock(); focus = s.main === "chat" ? "draft" : "toggleDock"; break;
    case "toggleDock":
      if (s.dock) closeDock();
      else if (s.main === "agent") openTask();
      else panel("board");
      break;
    case "expand": s.expanded = !s.expanded; focus = "expand"; break;
    case "inspect": t.inspected = true; break;
    case "scope": case "review": openTask(action); break;
    case "resumeView": openTask(); break;
    case "sharePreview": openTask("share"); break;
    case "confirmStop": openTask("stop"); break;
    default: return;
  }
  if (s.dock === "task" && t.stage === "question" && !s.mode && !s.menu) focus = "reply";
  render(focus);
}

function rememberScroll() {
  for (const el of workspace.querySelectorAll("[data-scroll]")) scrollPositions.set(el.dataset.scroll, el.scrollTop);
}

function render(focus, fresh = false) {
  const { main, dock, mode, expanded, origin } = s;
  if (["chat", "agent", "diff", "overview"].includes(main)) {
    s.projectView = { main, dock, mode, expanded, origin, stage: t.stage };
  }
  frame.classList.toggle("narrow", narrow());
  frame.classList.toggle("rail", frame.clientWidth < 1300);
  workspace.innerHTML = shell();
  resizeDock();
  simulation.innerHTML = simulationButtons();
  for (const el of workspace.querySelectorAll("[data-scroll]")) el.scrollTop = scrollPositions.get(el.dataset.scroll) || 0;
  const heading = workspace.querySelector("main h1[tabindex]");
  statusLine.textContent = [s.main, s.dock, t.stage === "none" ? "" : "Task 12 · " + labels[t.stage]].filter(Boolean).join(" · ");
  if (fresh) return;
  let destination;
  if (focus === "task") destination = workspace.querySelector(".ticket[data-act=task]");
  else if (focus) destination = workspace.querySelector(`[data-field="${focus}"], [data-act="${focus}"]`);
  if (!destination) destination = workspace.querySelector("aside h2[tabindex]") ||
    workspace.querySelector("aside .tools [aria-pressed=true]") ||
    heading || workspace.querySelector("nav button, .titlebar button");
  if (destination) {
    destination.focus({ preventScroll: true });
    if (focus) destination.scrollIntoView({ block: "nearest" });
  }
}

frame.addEventListener("click", e => {
  const b = e.target.closest("[data-act]");
  if (b && !b.disabled) dispatch(b.dataset.act);
});
workspace.addEventListener("input", e => {
  const key = e.target.dataset.field;
  if (!key) return;
  if (["draft", "notes", "personal", "sandbox", "reply"].includes(key)) {
    s[key] = e.target.value;
    if (key === "reply") workspace.querySelector("[data-act=answer]").disabled = !s.reply.trim();
    return;
  }
  if (t.stage !== "draft") return;
  t[key] = key === "extra" ? e.target.checked : e.target.value;
  document.querySelector("#validation").textContent = validation();
  document.querySelector("#positive").textContent = checks(t)[1][1];
  workspace.querySelector("[data-act=save]").disabled = !canSave();
});
document.addEventListener("keydown", e => {
  if (e.defaultPrevented || e.target.tagName === "SELECT" || e.isComposing) return;
  let action;
  if (e.key === "F8") action = "inboxNext";
  else if (e.key === "Escape") {
    if (s.main === "direct" && e.shiftKey) action = "chat";
    else if (s.menu && narrow()) action = "menu";
    else if (s.mode) action = "resumeView";
    else if (s.dock === "task") action = s.origin === "inbox" ? "inbox" : "board";
    else action = s.dock ? "close" : "chat";
  } else if (s.main === "direct" && !onePane()) {
    if (e.altKey && e.key.toLowerCase() === "g") action = s.terminal ? "directChat" : "terminal";
    if (e.ctrlKey && e.key === "Tab" && e.target.matches(".terminal")) {
      e.preventDefault();
      workspace.querySelector("[data-act=terminal]").focus();
    }
  }
  if (action) {
    e.preventDefault();
    dispatch(action);
  }
});

sample.addEventListener("change", () => { if (sample.value) loadExample(sample.value); });
document.querySelector("#reset").addEventListener("click", () => loadExample("chat"));
size.addEventListener("click", () => {
  const enabled = frame.classList.toggle("phone");
  size.setAttribute("aria-pressed", enabled);
  size.textContent = enabled ? "Full width" : "360 px";
});
const currentExample = () => Array.from(sample.options).find(o => o.value && o.value === location.hash.slice(1))?.value || "chat";
loadExample(currentExample());
let layout = [narrow(), frame.clientWidth < 1300].join();
new ResizeObserver(() => {
  const next = [narrow(), frame.clientWidth < 1300].join();
  if (layout === next) return resizeDock();
  layout = next;
  const activeElement = document.activeElement;
  const keep = activeElement.dataset.field || activeElement.dataset.act;
  const external = !workspace.contains(activeElement);
  rememberScroll();
  s.menu = false;
  render(keep, external);
}).observe(frame);
// Use a common fraction for the split and clamp both sides after a resize.
function resizeDock(requested) {
  const divider = workspace.querySelector(".divider");
  if (!divider) return;
  const available = workspace.querySelector(".panes").clientWidth - (workspace.querySelector("nav")?.offsetWidth || 0) - 1;
  const width = Math.round(Math.max(380, Math.min(available - 380, requested ?? available * s.dockFraction)));
  if (requested !== undefined) s.dockFraction = width / available;
  workspace.style.setProperty("--dock-width", width + "px");
  divider.setAttribute("aria-valuemin", 380);
  divider.setAttribute("aria-valuemax", available - 380);
  divider.setAttribute("aria-valuenow", width);
  divider.setAttribute("aria-valuetext", width + " pixels");
}

workspace.addEventListener("pointerdown", event => {
  const divider = event.target.closest(".divider");
  if (!divider || event.button !== 0) return;
  divider.setPointerCapture(event.pointerId);
  divider.classList.add("dragging");
  divider.onpointermove = e => resizeDock(frame.getBoundingClientRect().right - e.clientX);
  divider.onlostpointercapture = () => {
    divider.classList.remove("dragging");
    divider.onpointermove = null;
  };
});
workspace.addEventListener("dblclick", event => {
  if (event.target.matches(".divider")) {
    s.dockFraction = .5;
    resizeDock();
  }
});
workspace.addEventListener("keydown", event => {
  if (!event.target.matches(".divider")) return;
  const width = Number(event.target.getAttribute("aria-valuenow"));
  const target = { ArrowLeft: width + 32, ArrowRight: width - 32, Home: 380, End: frame.clientWidth }[event.key];
  if (target !== undefined) {
    event.preventDefault();
    resizeDock(target);
  }
});
