// The catalogue reads computed token values so samples follow theme and text scaling.
const $ = (query, element = document) => element.querySelector(query);
const $$ = (query, element = document) => [...element.querySelectorAll(query)];
const root = document.documentElement;
const theme = getComputedStyle(root);
const token = name => theme.getPropertyValue("--" + name).trim();
const paths = {
  sidebar: "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M9 4v16",
  context: "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M15 4v16",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6",
  inbox: "m3 13 3-8h12l3 8v6H3ZM3 13h5l2 3h4l2-3h5",
  changes: "M9 5h12M9 12h12M9 19h12M3 5h2m-1-1v2m-1 6h2m-2 7h2m-1-1v2",
  terminal: "m5 6 6 6-6 6m8 0h7",
  agent: "m12 2 2.6 7.4L22 12l-7.4 2.6L12 22l-2.6-7.4L2 12l7.4-2.6Z",
  chat: "M21 11.5A9 9 0 0 1 8 19.6L3 21l1.5-4.6A9 9 0 1 1 21 11.5Z",
  expand: "M14 4h6v6M20 4l-6 6M4 14v6h6m-6 0 6-6",
  restore: "M20 10h-6V4m0 6 7-7M4 14h6v6m0-6-7 7",
  branch: "M6 4v11m0 0a3 3 0 1 0 0 6 3 3 0 1 0 0-6ZM9 18Q18 18 18 9m0 0a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l3 2",
  brief: "M6 3h9l4 4v13q0 1-1 1H6q-1 0-1-1V4q0-1 1-1Zm8 0v5h5M9 12h6m-6 4h4",
  code: "m8 6-6 6 6 6m8-12 6 6-6 6",
  passed: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-13 0 3 3 5-6",
  error: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM9 9l6 6M15 9l-6 6",
  pause: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM10 9v6m4-6v6",
  lock: "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2m2 0V7a4 4 0 0 1 8 0v3m-4 5v2",
  retry: "M3 10a9 9 0 1 1 2 8M3 4v6h6",
  next: "m9 6 6 6-6 6",
  fold: "m6 3 6 6 6-6M6 21l6-6 6 6",
  unfold: "m6 9 6-6 6 6M6 15l6 6 6-6",
  back: "M20 12H4m7-7-7 7 7 7",
  close: "M6 6l12 12M6 18 18 6",
  plus: "M4 12h16M12 4v16",
  arrow: "M4 12h16m-7-7 7 7-7 7",
  keyboard: "M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M9 15h6",
  sun: "M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
  moon: "M21 14A9.4 9.4 0 0 1 10 3a9 9 0 1 0 11 11Z"
};
function glyph(name) {
  return `<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${paths[name]}"/></svg>`;
}

function status(symbol, label, tone = "") {
  return `<span class="status ${tone}">${glyph(symbol)}${label}</span>`;
}

function row(sample, note) {
  return `<div class="catalogue-row">${sample}<small>${note}</small></div>`;
}

function palette() {
  $("#palette").replaceChildren();
  const names = ["canvas", "chrome", "surface", "raised", "hover", "selected", "line", "edge", "boundary",
    "ink", "text", "muted", "accent", "focus", "primary", "primary-hover", "on-primary",
    "positive", "positive-surface", "caution", "caution-surface", "negative", "negative-surface", "sky", "sea"];
  for (const name of names) {
    const box = document.createElement("figure");
    box.innerHTML = `<span class="swatch"></span>${name}<code>${token(name)}</code>`;
    box.firstChild.style.backgroundColor = token(name);
    $("#palette").append(box);
  }
}

function catalogue() {
  for (const node of $$("[data-icon]")) node.outerHTML = glyph(node.dataset.icon);
  for (const [role, text] of Object.entries({
    title: "Project settings", heading: "Review changes", prose: "The route keeps the original order.",
    row: "Limit task results", control: "Request changes", meta: "Attempt 2 · 3 minutes ago", code: "GET /tasks?limit=0"
  })) {
    $("#types").insertAdjacentHTML("beforeend",row(`<div>${text}</div>`,role));
    const sample = $("#types").lastChild.firstChild;
    sample.style.font = token(role);
    sample.style.letterSpacing = role === "code" ? "0" : "";
    const type = getComputedStyle(sample);
    $("#types").lastChild.lastChild.append(" · " + type.fontSize + " / " + type.lineHeight + " · " + type.fontWeight);
  }

  for (const step of [1,2,3,4,5,6,8]) {
    $("#steps").insertAdjacentHTML("beforeend",`<figure><span class="step"></span><code>${step * 4}</code></figure>`);
    $("#steps").lastChild.firstChild.style.height = token("space-" + step);
  }
  for (const name of ["small","control","surface","window"]) {
    const size = token("radius-" + name);
    $("#corners").insertAdjacentHTML("beforeend",`<figure><span class="corner"></span>${name} · ${parseFloat(size)*16}</figure>`);
    $("#corners").lastChild.firstChild.style.borderRadius = size;
  }

  $("#rows").innerHTML = ["Idle", "Hover", "Selected", "Focus"].map(state =>
    `<div><div class="session-row ${state==="Hover"?"example-hover":state==="Focus"?"example-focus":""}"
      ${state==="Selected"?'aria-current="true"':""}>${glyph("agent")}<span class="clip">Limit task results</span><small>2m</small></div>
      <small>${state}</small></div>`).join("");
  $("#states").innerHTML = [
    ["clock","Starting","muted","Waiting for a worker"],
    ["retry","Correcting · 1 of 1","caution","One correction in progress"],
    ["error","Check failed","negative","Expected 400, received 200"],
    ["pause","Interrupted","caution","Inspect the saved checkout"],
    ["passed","3 checks passed","positive","Runner evidence for this candidate"],
    ["inbox","Ready for review","accent","The owner can decide"],
    ["branch","Waiting for commit","muted","The local files changed"]
  ].map(([symbol,label,tone,note]) => row(status(symbol,label,tone),note)).join("");
  $("#symbols").innerHTML = Object.keys(paths).map(name => status(name,name)).join("");
  $("#shortcuts").innerHTML = [["Tab","Move to the next control"],["←  →","Move between tool tabs"],["Esc","Return one level"],
    ["F8","Visit a pending decision"],["Ctrl + Tab","Leave terminal input"],["Shift + Esc","Hide a live terminal"]]
    .map(([key,operation])=>row(`<span><kbd>${key}</kbd></span>`,operation)).join("");
}

function appearance(name) {
  root.dataset.theme = name;
  for (const b of $$("[data-theme-choice]")) b.setAttribute("aria-pressed",b.dataset.themeChoice === name);
  palette();
}

const reduced = matchMedia("(prefers-reduced-motion: reduce)");
function motion() {
  $("#reduce").disabled = reduced.matches;
  root.dataset.motion = reduced.matches || $("#reduce").checked ? "reduced" : "system";
  $("#timing").innerHTML = ["feedback","disclosure","panel"].map(role =>
    `<div class="catalogue-row">${role}<code>${token(role)}</code><div class="track"><div data-time="${role}"></div></div></div>`).join("");
  $("#play").disabled = root.dataset.motion === "reduced";
}

function confirmation(open, applied = false) {
  $("#try-confirm").hidden = open;
  $("#confirmation").hidden = !open;
  $("#feedback").textContent = applied ? "Sample applied locally. Waiting for a commit." : "Sample only. No files will change.";
  $(open ? "#cancel-example" : "#try-confirm").focus();
}

function chapter() {
  const pages = $$("main > section");
  const current = pages.find(item => item.id === location.hash.slice(1)) || pages[0];
  for (const item of pages) item.hidden = item !== current;
  for (const link of $$(".guide nav a")) {
    if (link.hash === "#" + current.id) link.setAttribute("aria-current","page");
    else link.removeAttribute("aria-current");
  }
  window.scrollTo(0,0);
}

// Icon-only controls have native pointer hints. Show the same name to keyboard users.
const hint = document.createElement("span");
hint.className = "key-hint";
hint.hidden = true;
hint.setAttribute("aria-hidden","true");
document.body.append(hint);
function showHint() {
  const control = document.activeElement;
  hint.hidden = true;
  if (!control.matches("button[aria-label]:focus-visible, a[aria-label]:focus-visible") || control.innerText.trim()) return;
  const box = control.getBoundingClientRect();
  hint.textContent = control.getAttribute("aria-label");
  hint.hidden = false;
  hint.style.left = Math.max(8,Math.min(box.left,innerWidth-hint.offsetWidth-8))+"px";
  hint.style.top = (box.bottom + 8 + hint.offsetHeight < innerHeight ? box.bottom + 8 : box.top-hint.offsetHeight-8)+"px";
}
document.addEventListener("focusin",()=>requestAnimationFrame(showHint));
document.addEventListener("focusout",()=>{hint.hidden = true;});
document.addEventListener("scroll",()=>{hint.hidden = true;},true);
window.addEventListener("resize",()=>{hint.hidden = true;});

catalogue();
appearance(new URLSearchParams(location.search).get("theme") === "dark" ? "dark" : "light");
motion();
chapter();
window.addEventListener("hashchange", chapter);
for (const button of $$("[data-theme-choice]")) button.onclick = () => appearance(button.dataset.themeChoice);
$("#reduce").onchange = motion;
reduced.addEventListener("change",motion);
$("#play").onclick = () => {
  for (const bar of $$("[data-time]")) {
    bar.animate([{transform:"translateX(-100%)"},{transform:"translateX(0)"}],
      {duration:parseFloat(token(bar.dataset.time)),easing:token("ease")});
  }
};
$("#try-confirm").onclick = () => confirmation(true);
$("#apply-example").onclick = () => confirmation(false,true);
$("#cancel-example").onclick = () => confirmation(false);
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && !$("#behaviour").hidden && !$("#confirmation").hidden) confirmation(false);
});
