// Shared controls for the offline studies. No external fonts, scripts or icons.
const $ = (query, element = document) => element.querySelector(query);
const $$ = (query, element = document) => [...element.querySelectorAll(query)];
const root = document.documentElement;
const theme = getComputedStyle(root);
const token = name => theme.getPropertyValue("--" + name).trim();
const paths = {
  board: "M3 5h5v14H3ZM10 5h5v10h-5ZM17 5h4v7h-4Z",
  folder: "M3 6q0-2 2-2h5l2 3h7q2 0 2 2v9q0 2-2 2H5q-2 0-2-2ZM3 10h18",
  eye: "M2 12Q12-3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z",
  pin: "m10 3 11 11-3 1-3 1-2 4-9-9 4-2 1-3ZM8 16l-5 5",
  list: "M4 6h.1M4 12h.1M4 18h.1M9 6h11M9 12h11M9 18h11",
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

function appearance(name) {
  root.dataset.theme = name;
  for (const b of $$("[data-theme-choice]")) b.setAttribute("aria-pressed",b.dataset.themeChoice === name);
  root.dispatchEvent(new Event("appearance"));
}

// Give keyboard users the same identity hints as pointer users.
const hint = document.createElement("span");
hint.className = "key-hint";
hint.hidden = true;
hint.setAttribute("aria-hidden","true");
document.body.append(hint);
function showHint() {
  const control = document.activeElement;
  hint.hidden = true;
  if (!control.matches("button[aria-label]:focus-visible, a[aria-label]:focus-visible")) return;
  if (control.innerText.trim() && !control.dataset.hint) return;
  const box = control.getBoundingClientRect();
  hint.textContent = control.dataset.hint || control.getAttribute("aria-label");
  hint.hidden = false;
  if (control.dataset.hint && box.right + 16 + hint.offsetWidth < innerWidth) {
    hint.style.left = box.right + 8 + "px";
    hint.style.top = (box.top + (box.height - hint.offsetHeight)/2) + "px";
    return;
  }
  hint.style.left = Math.max(8,Math.min(box.left,innerWidth-hint.offsetWidth-8))+"px";
  hint.style.top = (box.bottom + 8 + hint.offsetHeight < innerHeight ? box.bottom + 8 : box.top-hint.offsetHeight-8)+"px";
}
document.addEventListener("focusin",()=>requestAnimationFrame(showHint));
document.addEventListener("focusout",()=>{hint.hidden = true;});
document.addEventListener("scroll",()=>{hint.hidden = true;},true);
window.addEventListener("resize",()=>{hint.hidden = true;});

for (const node of $$("[data-icon]")) node.outerHTML = glyph(node.dataset.icon);
appearance(new URLSearchParams(location.search).get("theme") === "dark" ? "dark" : "light");
for (const button of $$("[data-theme-choice]")) button.onclick = () => appearance(button.dataset.themeChoice);
