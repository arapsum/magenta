// A column describes the decision on a brief. Delivery is always separate.
const lanes = [
  ["Brief","brief",[
    [16,"Document error responses","Capture the 400 example.","Draft","brief"],
    [15,"Filter by completion","Add a query parameter.","Draft","brief"]]],
  ["Plan review","eye",[
    [14,"Import tasks","Validate a batch before writing.","Critique ready","plan"]]],
  ["Your decision","pause",[
    [13,"Normalize task titles","Preserve meaningful whitespace.","Revised plan","plan"],
    [11,"Sort by due date","No change to the default order.","Brief ready","delegate"]]],
  ["Brief approved","passed",[
    [12,"Limit task results","GET /tasks · 3 checks passed","1 open finding","session"],
    [10,"Reject empty titles","Validate the request body.","1 of 2 integrated","queue"],
    [9,"List tasks","Keep insertion order.","Integrated","done"]]]
];
function boardBody(asList=false) {
  return `<div class="board ${asList?"as-list":""}">${lanes.map(([name,symbol,tasks],index)=>
    `<section><div class="lane-head">${glyph(symbol)}<b>${name}</b>${meta(tasks.length)}${!index?ic("brief","plus","Add a brief"):""}</div>
      ${tasks.map(([id,title,sub,status,route])=>to(route,
        `<small>#${id}</small><div class="label"><b>${title}</b>${meta(sub)}</div>
        <div>${tag(id===12?"chat":symbol,status,id===12?"accent":id===9?"positive":index===2?"caution":"muted")}
        ${id===12?avatar("M"):""}</div>`,"ticket"+(id===12?" pick":""))).join("")}</section>`
  ).join("")}</div>`;
}
function boardPane(mode) {
  return pane(bar(crumb("Tasks"),actions(ic("import","share","Import a handoff"),cta("brief","New task","plus"))),
    `<div class="board-main">${strip(searchBox("","Search 8 tasks"),actions(ic("task-list","filter","Filter"),
      tabs(mode,[["board","Board","board"],["task-list","List","list"]]),ic("docked","context","Show beside conversation")))}
    ${boardBody(mode==="task-list")}</div>`);
}
const taskTitle=(state,revision="Brief 2")=>stack(strip(meta("hono-crud · #12 · "+revision),state),titleBlock("Limit task results"));
const taskTabs=id=>tabs(id,[["saved","Brief","brief"],["plan","Plan","list"],["queue","Build","branch"],["checks","Checks","passed"]]);
const scopeSummary=()=>stack(sectionTitle("Goal"),"<p>"+taskPrompt+"</p>",sectionTitle("Constraints"),"<p>Preserve the JSON array. Keep the existing order. No new dependencies.</p>");
const checklist=()=>stack(sectionTitle("Confirmed checks",meta("3 cases")),
  listOf(...checkRows.map(([input,expected],i)=>item("brief","check",input,i?"Request · Suggested test":"src/app.test.js · lists tasks",meta(expected)))));
const taskDock=(id,content,bottom,top=taskTabs(id),requested=false)=>chatPage(id,requested?readyReply():requestView(),{
  side:pane(bar(top,ic("board","close","Return to board")),paper(content),bottom,"dock"),rail:"board",requested});
function savedTask(requested=false) {
  const summary=requested?taskTitle(tag("brief","Approved brief","muted"))+revisionReceipt.card():
    taskTitle(tag("brief","Brief","accent"));
  const actions=requested?footer(act("session","View task","back"),cta("integrate","Owner review","arrow")):
    footer(act("plan","Plan & review"),cta("delegate","Review delegation","arrow"));
  return taskDock("saved",summary+scopeSummary()+checklist(),actions,taskTabs("saved"),requested);
}
const reviewBase={reviewed:"61ad804",current:"2b40c1d"};
function delegation(base) {
  const fresh=base!==reviewBase.reviewed;
  // The standalone brief links to the original authorization. Inspect it here
  // so the owner can check the scope without losing the rebased target.
  const briefSummary="Goal, constraints and three confirmed checks";
  const brief=fresh?`<details class="fresh-brief">
    <summary class="item">${glyph("brief")}<span class="label"><b>Brief 2</b>${meta(briefSummary)}</span>${glyph("down")}</summary>
    ${paper(scopeSummary()+stack(sectionTitle("Expected results"),checks("proposal")))}
  </details>`:item("saved","brief","Brief 2",briefSummary);
  const details=taskTitle(tag("lock","Owner decision","accent"))+
    (fresh?listOf(item("","branch","main · "+base,"New checkout · ~/code/hono-crud-12"),
      item("","retry","Node test runner","All 3 checks must run again · No other commands"),brief):
      listOf(brief,item("worktrees","branch","main · "+base,"New checkout · ~/code/hono-crud-12"),
        item("checks","passed","Node test runner","3 confirmed cases · No other commands")))+
    stack(speakerLine("ChatGPT","Built-in agent","Managed"),"<p>Read this project and edit the separate checkout. No protected files, publishing or edits to main.</p>",
      notice("retry","One correction allowed","Rerun all three checks once. Pause on another failure or any request outside the brief."));
  // The existing attempt and its report belong to the previous checkout.
  const decision=fresh?footer(
    '<button class="btn" data-fresh="Approved">Approve only</button>',
    `<button class="btn primary" data-fresh="Delegated">${glyph("play")}Approve and delegate</button>`):
    footer(act("approved","Approve only"),cta("active","Approve and delegate","play"));
  return taskDock("delegate",details,decision,fresh?"<b>Fresh review</b>":"<b>Review delegation</b>");
}
document.addEventListener("click",e=>{
  const button=e.target.closest(".viewer [data-fresh]");
  if(!button) return;
  const bottom=button.closest("footer");
  bottom.innerHTML=`<span role="status">${button.dataset.fresh} · main ${reviewBase.current} · Simulation</span>`+
    act("moved","Back to review","back");
  $("a",bottom).focus();
});
function proposedChecks(){
  return `<div class="suggestions">${checkRows.map(([query,expected],i)=>stack(
    strip(meta(i?"Request · No matching test":"src/app.test.js · lists tasks"),ic("brief","close","Remove check "+(i+1))),
    `<div>${field("Request",query)}${field("Expected",expected)}</div>`
  )).join("")}</div>`;
}
const runSteps=(last,warning="")=>`<ol class="steps">${[
  ["Prepare checkout","main · 61ad804 → hono-crud-12"],
  ["Implement brief","src/app.js · src/app.test.js"],
  ["Run confirmed checks","3 cases · Node test runner"],
  ["Review result","Owner approval required"]
].map(([label,text],i)=>`<li class="${i===last?"now":""}">${glyph(i<last?"passed":i===last?"clock":"dot")}<span class="label"><b>${label}</b>${meta(i===last&&warning?warning:text)}</span>${meta(i<=last?["4s","58s","19s",""][i]:"")}</li>`).join("")}</ol>`;
const runSession=()=>me(taskPrompt)+stack(speakerLine("","Built-in agent","Managed · #12"),"<p>I’ve added a guard for invalid limits and kept the default route unchanged. I’m running the three confirmed cases against this checkout.</p>",
  taskFiles("files"),runSteps(2),act("activity","View activity","list"));
group("Tasks and builds","board",[
  ["board","Kanban board","Separate approval of the brief from delivery of the change.",()=>workspace("board",boardPane("board"),{wide:true})],
  ["docked","Board beside chat","Stay in the session while opening cards from the project dock.",()=>chatPage("docked",readyReply(),{rail:"board",side:pane(
    bar(`<b>Kanban · 8</b>`,actions(ic("brief","plus","New task"),ic("board","expand","Expand board"),ic("session","close","Close board"))),
    `<div class="board-main">${searchBox("","Search tasks")}${boardBody()}</div>`,"","dock")})],
  ["task-list","Task list","Scan the same work by saved stage in a narrow window.",()=>workspace("task-list",boardPane("task-list"),{rail:"board"})],
  ["brief","Capture a brief","Confirm suggested checks from the request and existing tests.",()=>taskDock("brief",
    field("Title","Limit task results")+field("Goal",taskPrompt,"",true)+field("Constraints","Preserve JSON. No dependencies.")+
    stack(sectionTitle("Acceptance checks",act("brief","Add","plus")),proposedChecks(),tick("I’ve reviewed these three checks.")),
    footer(meta("Saving starts no work."),cta("saved","Save brief","check")),"<b>Create task · From selection</b>")],
  ["saved","Saved task","Choose direct delegation or request an optional plan and critique.",savedTask,
    {requested:()=>savedTask(true)}],
  ["plan","Plan and independent critique","Review a saved revision and its critic’s feedback together.",()=>taskDock("plan",
    taskTitle(tag("pause","Your decision","caution"),"Plan 2")+stack(speakerLine("ChatGPT","Planner","Brief 2"),
      "<p>1. Read the optional query parameter.</p><p>2. Reject invalid or non-positive values before slicing.</p><p>3. Run the default-order test and two new cases.</p>")+
    stack(speakerLine("Claude","Independent critic","Fresh context"),notice("passed","Revision covers zero","The first version allowed zero. This revision rejects it and tests the response.","good"),
      item("saved","clock","Revision 1","Show the earlier proposal"))+field("Request changes","Include a negative-value case."),
    footer(act("saved","Return for changes"),cta("delegate","Review delegation")))],
  ["delegate","Authorize a checkout","Inspect the worker, checkout, checks and one-correction limit.",
    ()=>delegation(reviewBase.reviewed),{current:()=>delegation(reviewBase.current)}],
  ["approved","Approved without launch","Offer a draft, a direct CLI handoff or an isolated managed run.",()=>taskDock("approved",
    taskTitle(tag("passed","Approved","positive"))+notice("check","Brief 2 approved","No checkout or agent started.","good")+scopeSummary()+
    listOf(item("inserted","chat","Prepare a project draft","Review before sending"),item("launcher","terminal","Prepare direct CLI","Runs with your account permissions"),item("queue","list","Split into work items","Set prerequisites and claims")),
    footer(act("saved","View brief"),cta("delegate","Review delegation")))],
  ["queue","Build queue","See prerequisites and claimed work before starting another item.",()=>pageView("queue","Build queue",
    taskTabs("queue")+strip(taskTitle(tag("passed","Approved","positive")),act("dependencies","Add item","plus"))+
    stack(sectionTitle("Work items",meta("0 of 2 integrated")),listOf(
      item("claim","branch","01 · Implement the limit","Ready to claim · main at 61ad804",tag("play","Ready","accent")),
      item("dependencies","lock","02 · Update API examples","Requires verified integration of 01",tag("lock","Blocked","caution"))))+
    notice("branch","Separate checkout per claim","A second agent can take an independent item. Only one writer can hold each claim."),
    {rail:"board",tools:actions(ic("record","passed","Record a manual check"),act("worktrees","Worktrees","branch"))})],
  ["dependencies","Edit prerequisites","Explain a dependency cycle before saving the item.",()=>pageView("dependencies","Build queue",
    titleBlock("Edit work item 01")+field("Title","Implement the limit")+field("Result","Endpoint and regression tests pass.")+
    stack(sectionTitle("Prerequisites"),tick("02 · Update API examples"),notice("error","This would create a cycle","Item 02 already needs 01. Remove 02 to save this item.","bad")),
    {rail:"board",cls:"reading",bottom:footer(act("queue","Cancel"),act("queue","Remove dependency"))})],
  ["claim","Claim work","Confirm one writer, branch and destination for an approved item.",()=>pageView("claim","Claim item 01",
    titleBlock("Implement the limit","hono-crud · #12 · Brief 2")+choice("Assignee",["Simon","Built-in agent"])+field("Base","main · 61ad804")+
    field("Branch","task/12-limit")+field("New worktree","~/code/hono-crud-12")+
    notice("branch","Reserve this work item","This creates a checkout and a claim. Starting a worker is a separate decision."),
    {rail:"board",cls:"reading",bottom:footer(act("queue","Back to queue"),cta("worktrees","Create and claim"))})],
  ["active","Managed session","Monitor the current attempt while the original checkout stays available.",()=>chatPage("active",runSession(),{busy:true,stop:"stop",
    side:dock("Current attempt",taskTitle(tag("clock","Running checks","accent"))+listOf(item("worktrees","branch","hono-crud-12","Separate checkout · 61ad804"),item("saved","brief","Brief 2","One correction available"))+checklist(),
    footer(meta("Attempt 1 · 1m 21s"),act("stop","Stop attempt","stop")),"sessions")})],
  ["stop","Stop a managed run","Name the exact attempt and explain what remains on disk.",()=>chatPage("stop",runSession(),{busy:true,stop:"stop",
    side:dock("Stop attempt",taskTitle(tag("clock","Running","accent"))+
      notice("pause","Stop attempt 1?","Cancel outstanding requests and wait for the worker to exit. The files in hono-crud-12 will remain available.","warn")+
      item("files","branch","~/code/hono-crud-12","2 edited files"),
    footer(act("active","Keep running"),act("interrupted","Stop attempt","stop","danger")),"active")})]
]);
