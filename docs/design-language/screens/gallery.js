// The catalogue and the full-size viewer render the same workspace.
const review = $("#review");
const pager = $("#pager");
const narrow = $("#narrow");
const views = [...screens.values()];
const walkthrough = ["new","receipt","brief","delegate","active","failed","session","share","finding","integrate","verify","done"];
let lastFilter = "", lastQuery = "", lastScroll = 0, returnTo = "";
let selected;
const fit = new ResizeObserver(entries => {
  for (const entry of entries) {
    entry.target.firstElementChild.style.transform = "scale(" + entry.contentRect.width / 1360 + ")";
  }
});
function preview(scene) {
  return `<a href="#${scene.id}" class="preview" data-scene="${scene.id}">
    <div class="frame"><div class="app" aria-hidden="true" inert></div></div>
    <div class="legend"><small>${scene.number}</small><b>${scene.label}</b>${glyph("arrow")}</div>
    <p>${scene.description}</p></a>`;
}
function drawIndex() {
  const term = lastQuery.toLowerCase().trim();
  const candidates = lastFilter==="tour" ? walkthrough.map(id=>screens.get(id)).filter(Boolean) :
    views.filter(s=>!lastFilter || s.group===lastFilter);
  const matches = candidates.filter(s=>[s.label,s.description,s.group,s.number].join(" ").toLowerCase().includes(term));
  const headline = lastFilter==="tour"?"From request to commit":lastFilter||"All screens";
  $("#heading").textContent = headline;
  $("#result-count").textContent = matches.length+" of "+views.length;
  $$(".index-nav button").forEach(b=>b.setAttribute("aria-pressed",b.dataset.group===lastFilter));
  const grid = $(".cards");
  fit.disconnect();
  grid.innerHTML = matches.map(preview).join("") || `<p>No matching screens. Try “chat” or “agent”.</p>`;
  for (const node of $$(".preview",grid)) {
    // Insert after parsing the outer link. Disable navigation inside thumbnails.
    $(".app",node).innerHTML = screens.get(node.dataset.scene).view();
    fit.observe($(".frame",node));
  }
}
function catalogue() {
  const filter = (key,title,symbol,count) => `<button data-group="${key}">${glyph(symbol)}${title}${meta(count)}</button>`;
  pager.innerHTML = `<span>Screen review</span>`;
  $("#detail").textContent = "Select a screen to explore";
  review.innerHTML = `<div class="index-nav">
    ${searchBox("","Find a screen")}
    <nav>${filter("","All screens","grid",views.length)}
    ${filter("tour","Walkthrough","play",walkthrough.length)}
    ${[...sections].map(([name,symbol])=>filter(name,name,symbol,views.filter(s=>s.group===name).length)).join("")}
    </nav>
    <div class="hint">${glyph("keyboard")}<span>← → &nbsp; Browse screens<br>Esc &nbsp; Return to index</span></div></div>
    <div class="sheets"><div class="line"><h1 id="heading"></h1><small id="result-count"></small>${cta("new","Start walkthrough","play")}</div>
      <div class="cards"></div></div>`;
  const search = $(".index-nav input");
  search.value = lastQuery;
  search.oninput = () => {lastQuery = search.value; drawIndex();};
  for (const b of $$("[data-group]")) b.onclick = ()=>{
    lastFilter=b.dataset.group;
    lastQuery=search.value="";
    drawIndex();
    $(".sheets").scrollTop=0;
  };
  $(".sheets .primary").onclick = () => {lastFilter="tour";lastQuery="";lastScroll=0;};
  drawIndex();
  $(".sheets").scrollTop=lastScroll;
  if (returnTo) $(`[data-scene="${returnTo}"]`)?.focus({preventScroll:true});
}
function browse(scene) {
  if ($(".sheets")) lastScroll=$(".sheets").scrollTop;
  returnTo=scene.id;
  fit.disconnect();
  const tour=lastFilter==="tour" && walkthrough.includes(scene.id);
  const options=tour?walkthrough.map(id=>screens.get(id)):views;
  const i=options.indexOf(scene);
  const prev=options[i-1]?.id||"all", next=options[i+1]?.id||"all";
  pager.innerHTML=`${ic("all","grid","Screen index · Esc")}
    ${ic(prev,"back","Previous screen")}
    <select aria-label="Choose screen">${options.map(s=>`<option value="${s.id}" ${s===scene?"selected":""}>${s.number} &nbsp; ${s.label}</option>`).join("")}</select>
    ${ic(next,"arrow","Next screen")}${meta((tour?"Walkthrough · ":"")+(i+1)+" / "+options.length)}`;
  $("select",pager).onchange=e=>location.hash=e.target.value;
  $("#detail").textContent = scene.description;
  review.innerHTML=`<div class="app" tabindex="-1" role="region" aria-label="${scene.label}">${scene.view()}</div>`;
  $(".app").focus({preventScroll:true});
  $(".scroll:has(.latest)")?.scrollTo(0,1e5);
}
function route() {
  selected=screens.get(location.hash.slice(1));
  review.className=selected?"viewer":"index";
  narrow.hidden=!selected;
  document.title=(selected?.label||"Screen review")+" · Magenta";
  if(selected) browse(selected);
  else catalogue();
}
narrow.onclick=()=>{
  const compact=root.classList.toggle("narrow");
  narrow.setAttribute("aria-pressed",compact);
};
window.addEventListener("hashchange",route);
document.addEventListener("keydown",e=>{
  if(e.key==="Escape" && selected) {location.hash="all";return;}
  if(!selected || e.target.matches("input,textarea,select")) return;
  if(e.key==="ArrowLeft" || e.key==="ArrowRight") {
    e.preventDefault();
    $$("#pager a")[e.key==="ArrowLeft"?1:2].click();
  }
  if(e.key==="F8") {e.preventDefault();location.hash="inbox";}
  if(e.altKey && e.key.toLowerCase()==="g" && ["terminal","cli-chat"].includes(selected.id)) {
    e.preventDefault();location.hash=selected.id==="terminal"?"cli-chat":"terminal";
  }
});
route();
