// All destinations and samples are authored locally. Nothing here contacts a host.
Object.assign(paths, {
  grid:"M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
  down:"m6 9 6 6 6-6", up:"M12 20V4m-7 7 7-7 7 7",
  stop:"M6 6h12v12H6z", play:"m6 4 14 8-14 8Z",
  book:"M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5Q17 3 12 6v14",
  edit:"m4 16 12-12q1-1 2 0l2 2q1 1 0 2L8 20l-5 1ZM14 6l4 4",
  star:"M12 2l3 6.5 7 1-5 5 1 7-6-3.5-6 3.5 1-7-5-5 7-1z",
  copy:"M9 9h11v12H9zM5 15H3V3h11v2",
  gear:"M5 7h16M3 17h16M3 7h2m14 10h2M11 7a3 3 0 1 1-6 0 3 3 0 0 1 6 0ZM19 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z",
  quote:"M4 6h6v6l-4 6H4l3-6H4zM14 6h6v6l-4 6h-2l3-6h-3z",
  people:"M15 20v-2q0-5-6-5t-6 5v2M12.5 7a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0ZM17 4q5 3 0 6m0 3q5 0 5 6",
  split:"M3 4h18v16H3zM12 4v16",
  image:"M3 4h18v16H3zM3 17l6-6 5 5 3-3 4 4M17 8a1 1 0 1 1-2 0 1 1 0 1 1 2 0Z",
  more:"M5 12h.2M12 12h.2M19 12h.2",
  archive:"M3 4h18v4H3zM5 8v12h14V8m-9 4h4",
  share:"M5 12v8h14v-8M12 15V3m-5 5 5-5 5 5",
  check:"m4 12 5 5L20 6", dot:"M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0Z",
  filter:"M3 5h18l-7 8v5l-4 2v-7z", merge:"M6 19V4m-3 3 3-3 3 3M18 16C18 8 6 13 6 6m15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z"
});
const screens = new Map();
// A selection can have a deep link while keeping its parent screen's number.
const variants = new Map();
const sections = new Map();
function group(name, symbol, entries) {
  sections.set(name,symbol);
  for (const [id,label,description,view,choices={}] of entries) {
    if (screens.has(id)) throw Error("Duplicate screen " + id);
    screens.set(id,{id,label,description,view,group:name,number:String(screens.size+1).padStart(2,"0")});
    for (const [key,render] of Object.entries(choices)) variants.set(id+"/"+key,render);
  }
}
const to = (route,content,cls="",hint="") =>
  `<a href="#${route}" class="${cls}" ${hint?`aria-label="${hint}" title="${hint}"`:""}>${content}</a>`;
const ic = (route,symbol,label,cls="") => to(route,glyph(symbol),"icon "+cls,label);
const act = (route,text,icon="",cls="") => to(route,(icon?glyph(icon):"")+text,"btn "+cls);
const cta = (route,text,icon="") => act(route,text,icon,"primary");
const actions = (...items) => `<div class="actions">${items.join("")}</div>`;
const strip = (...items) => `<div class="strip">${items.join("")}</div>`;
const by = (type,body) => `<span class="${type}">${body}</span>`;
const tag = (symbol,text,tone="") => status(symbol,text,tone);
const avatar = (text,cls="") => by("avatar "+cls,text);
const projectMark = (letter="H") => by("tile p"+letter,letter);
const meta = text => `<small>${text}</small>`;
const titleBlock = (name,sub="") => `<div class="intro"><h1>${name}</h1>${sub?`<p>${sub}</p>`:""}</div>`;
const sectionTitle = (title,end="") => `<div class="line"><h2>${title}</h2>${end}</div>`;
const panel = content => `<div class="panel">${content}</div>`;
const stack = (...rows) => `<div class="stack">${rows.join("")}</div>`;
const paper = (body,cls="") => `<article class="paper ${cls}">${body}</article>`;
const notice = (icon,title,details="",tone="info") => `<div class="notice ${tone}">${glyph(icon)}<div><b>${title}</b>${details?`<div>${details}</div>`:""}</div></div>`;
const item = (route,symbol,title,sub="",end="",cls="") => {
  const content = `${symbol && (paths[symbol]?glyph(symbol):symbol)}<span class="label"><b>${title}</b>${sub?meta(sub):""}</span>${end || (route?glyph("next"):"")}`;
  return route ? to(route,content,"item "+cls) : `<div class="item ${cls}">${content}</div>`;
};
const listOf = (...rows) => `<div class="rows">${rows.join("")}</div>`;
const tabs = (selected,rows) => `<nav class="tabs">${rows.map(([route,label,icon])=>
  to(route,(icon?glyph(icon):"")+label,route===selected?"selected":"")).join("")}</nav>`;
const field = (label,value,hint="",multi=false) => `<label class="field">${label}${multi?
  `<textarea rows="3" spellcheck="false">${value}</textarea>`:`<input value="${value}" autocomplete="off">`}${hint?meta(hint):""}</label>`;
const searchBox = (value,placeholder) => `<label class="search">${glyph("search")}<input type="search" value="${value}" placeholder="${placeholder}" aria-label="${placeholder}"></label>`;
const tick = (text,checked=true) => `<label class="tick"><input type="checkbox" ${checked?"checked":""}>${text}</label>`;
const footer = (left,right) => `<footer class="bottom">${left}${right}</footer>`;
const crumb = (name,project="hono-crud") => `<div class="crumb">${project?to("project",project)+meta("/"):""}<b>${name}</b></div>`;
const bar = (title,tools="") => `<header class="bar">${title}${tools}</header>`;
const pane = (top,body,bottom="",cls="") => `<section class="pane ${cls}">${top}<div class="scroll">${body}</div>${bottom}</section>`;
const heading = (title,back="session") => bar(`<b>${title}</b>`,ic(back,"close","Close panel"));
const dock = (title,body,bottom="",back="session") => pane(heading(title,back),paper(body),bottom,"dock");
const currentReason = {
  chat:"Exploring",receipt:"Preparing project",blocked:"Check attachment",stream:"Reading tests",retry:"Reply interrupted",saved:"Brief saved",
  brief:"Draft brief",plan:"Plan review",delegate:"Awaiting approval",approved:"Approved",
  active:"Running checks",stop:"Running checks",failed:"Correcting · 1 of 1",paused:"Needs your decision",
  unavailable:"Checks unavailable",private:"Ready to review","integrate-private":"Private review",share:"Ready to share",interrupted:"Check worker",
  applied:"Waiting for commit",commit:"Waiting for commit",verify:"Verify commit",done:"Integrated",moved:"Target changed"
};
function sidebar(active,session,person,requested) {
  const labels = ["session","chat","context","side","split","compare","history"];
  const sandbox = ["empty","sandbox-send","sandbox-brief"].includes(active)?
    `<details open><summary>${glyph("down")}${projectMark("S")}<strong>sandbox</strong></summary>${to(active,glyph("chat")+by("clip",active==="sandbox-send"?"Hono backend":"New chat")+meta("now"),"thread chosen")}</details>`:"";
  const blocks = projectKeys.map((key,i)=>{
    const code=["H","O","R"][i];
    const reason = requested?"Changes requested":currentReason[active] || "1 open finding";
    const rows = sessions.map(({title,model,time,project,pinned,task},j)=>key!==project?"":to(labels[j],
      `${modelMark(model)}<span class="clip">${title}</span><small>${pinned?glyph("pin"):""}${time}</small>${task?by("cue","#12 · "+reason):""}`,
      "thread"+(session===j?" chosen":""),`${title} · ${model}`)).join("");
    return `<details open><summary>${glyph("down")}${projectMark(code)}<strong>${key}</strong>${!i?by("collapsed",reason):""}</summary>${rows}</details>`;
  }).join("");
  return `<aside class="library">
    ${bar(to("projects","<b>Projects</b>"),actions(ic("search","search","Search workspace"),ic("attach","plus","Add project")))}
    <div class="scroll">
    ${to("new",glyph("plus")+"New chat"+meta("Ctrl N"),"new-chat")}
    ${sandbox}${blocks}
    <div class="loose">${meta("Chats")}${to("plain",modelMark("ChatGPT")+by("clip","How the JVM works")+meta("4h"),"thread"+(active==="plain"?" chosen":""))}</div></div>
    ${to("inbox",glyph("inbox")+"Review inbox"+meta("F8"),"return")}
    ${to("settings",avatar(person[0])+by("label","<b>"+person+"</b>"+meta(person==="Maya"?"Reviewer":"Project owner"))+glyph("gear"),"identity")}
    </aside>`;
}
const railItems = [
  ["projects","folder","Projects"],["search","search","Search and commands"],["inbox","inbox","Review inbox"],
  ["session","chat","Conversations"],["board","board","Tasks"],["sessions","grid","Sessions"],
  ["files","code","Files"],["changes","changes","Changes"],["terminal","terminal","Terminal"],
  ["room","people","Project room"],["notes","edit","Notes"]
];
function workspace(active,main,{rail=active,side="",session=-1,person="Simon",wide=false,requested=false}={}) {
  const icons = railItems.map(([route,symbol,name])=>ic(route,symbol,name,(route===rail?"on ":"")+(route==="inbox"?"ping":""))).join("");
  return `<div class="workspace ${side?"paired":""} ${wide?"wide":""}">
    <nav class="rail">${to("new",mark(),"icon","New chat")}${icons}<span></span>${ic("settings","gear","Configuration")}</nav>
    ${sidebar(active,session,person,requested)}
    <div class="stage">${main}${side}</div>
    <nav class="mobile">${ic("projects","folder","Projects")}${ic("inbox","inbox","Review inbox")}${ic("new","plus","New chat")}${ic("board","board","Tasks")}${ic("search","search","Search workspace")}${ic("settings","gear","Configuration")}</nav>
  </div>`;
}
function pageView(active,title,content,{tools="",bottom="",project="hono-crud",cls="",...options}={}) {
  return workspace(active,pane(bar(crumb(title,project),tools),paper(content,cls),bottom),options);
}
const taskFiles = (route="changes") => listOf(...files.map(({name},i)=>item(i && route==="changes"?"tests":route,fileIcons.icon(name),"src/"+name,"",totals(i)+glyph("next"))));
const taskPrompt = "Add a limit to GET /tasks. Keep the default order and reject zero.";
const checkRows = [
  ["GET /tasks","200 · a, b, c"], ["GET /tasks?limit=2","200 · a, b"], ["GET /tasks?limit=0","400"]
];
function checks(state="pass") {
  return `<div class="checks">${checkRows.map(([query,answer],i)=>{
    const proposed=state==="proposal", bad=state==="fail" && i===2, unknown=state==="missing";
    return strip(tag(proposed?"dot":unknown?"pause":bad?"error":"passed","<code>"+query+"</code>",unknown||proposed?"muted":bad?"negative":"positive"),
      by("outcome",unknown?"Unavailable":bad?"200 · a, b, c":answer));
  }).join("")}</div>`;
}
function finding() {
  return to("finding",strip(avatar("M")+"<b>Maya</b>"+by("caution","Open"),by("accent","src/app.js:17"))+
    "<p>Can we document the 400 response in the README?</p>","comment");
}
