// The catalogue reads computed token values so samples follow theme and text scaling.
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
      ${state==="Selected"?'aria-current="true"':""}>${modelMark(sessions[0].model)}<span class="clip">Limit task results</span><small>2m</small></div>
      <small>${state}</small></div>`).join("");
  $("#models").innerHTML = [...modelMarks.keys(),"Multiple models"].map(model =>
    `<span class="status">${modelMark(model)}${model}</span>`).join("");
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

catalogue();
palette();
root.addEventListener("appearance",palette);
motion();
chapter();
window.addEventListener("hashchange", chapter);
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
