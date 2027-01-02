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
function boardBody(origin) {
  return `<div class="board ${origin==="task-list"?"as-list":""}">${lanes.map(([name,symbol,tasks],index)=>
    `<section><div class="lane-head">${glyph(symbol)}<b>${name}</b>${meta(tasks.length)}${!index?ic("brief","plus","Add a brief"):""}</div>
      ${tasks.map(([id,title,sub,status,route])=>
        `<a href="#${cardPath(route,id,origin)}" class="ticket${id===12?" pick":""}"${id===12?' aria-current="true"':""}><small>#${id}</small>
        <div class="label"><b>${title}</b>${meta(sub)}</div>
        <div>${tag(id===12?"chat":symbol,status,id===12?"accent":id===9?"positive":index===2?"caution":"muted")}
        ${id===12?avatar("M"):""}</div></a>`).join("")}</section>`
  ).join("")}</div>`;
}
function boardPane(mode) {
  return pane(bar(crumb("Tasks"),actions(ic("import","share","Import a handoff"),cta("brief","New task","plus"))),
    `<div class="board-main">${strip(searchBox("","Search 8 tasks"),actions(ic("task-list","filter","Filter"),
      tabs(mode,[["board","Board","board"],["task-list","List","list"]]),ic("docked","context","Show beside conversation")))}
    ${boardBody(mode)}</div>`);
}

// Stages can be shared. A card's identity and the route back cannot.
const cardPath=(stage,id,origin)=>stage+"/"+id+"/"+origin;
const taskOrigins={board:"Board","task-list":"List",docked:"Kanban"};
const cardLinks=new Map();
for(const origin of Object.keys(taskOrigins)) {
  for(const [,symbol,tasks] of lanes) {
    for(const card of tasks) {
      const [id,,,,stage]=card;
      const path=cardPath(stage,id,origin);
      cardLinks.set(path,origin);
      variants.set(path,()=>openCard(origin,card,symbol));
    }
  }
}
const briefDraft=(goal,scope,checks)=>stack(sectionTitle("Goal"),"<p>"+goal+"</p>")+
  stack(sectionTitle("Scope"),"<p>"+scope+"</p>")+
  stack(sectionTitle("Suggested checks",meta("Not confirmed")),
    listOf(...checks.map(text=>item("","dot",text))));
const planReview=(steps,critique)=>stack(speakerLine("ChatGPT","Planner","Proposed steps"),
  listOf(...steps.map((text,i)=>item("",meta("0"+(i+1)),text))))+
  stack(speakerLine("Claude","Independent critic","Fresh context"),critique);
const cardDetails={
  16:()=>briefDraft("Show how a client can recognize an invalid task limit.",
    "Update the README only. Use the existing error response without changing the endpoint.",
    ["Include a request for GET /tasks?limit=0.","Show the 400 status and the response body."]),
  15:()=>briefDraft("Let clients request only completed or incomplete tasks with the completed parameter.",
    "Keep the existing response shape and insertion order.",
    ["Return only matching tasks for true and false.","Omit the parameter to list every task.","Reject an invalid value with 400."]),
  14:()=>planReview(["Parse the incoming list of tasks.","Validate every title before inserting any tasks.","Write the batch in input order."],
    notice("eye","Check for partial imports","Add a test with an invalid title in the last row. The task list should be unchanged after rejection.")),
  13:()=>planReview(["Trim spaces at the start and end of a title.","Keep repeated spaces inside the title.","Test both creation and edits."],
    notice("passed","Internal spaces preserved","The earlier plan collapsed all whitespace. Plan 2 keeps both spaces in <code>Part&nbsp;&nbsp;A</code>.","good")),
  11:()=>stack(sectionTitle("Goal"),"<p>Offer an optional due-date sort on GET /tasks. Leave the default order unchanged.</p>")+
    stack(sectionTitle("Confirmed checks"),listOf(item("","check","Sort dated tasks earliest first."),
      item("","check","Place undated tasks last."),item("","check","Without a sort parameter, keep insertion order.")))+
    stack(sectionTitle("Proposed delegation"),speakerLine("ChatGPT","Built-in agent","Managed"),
      listOf(item("","branch","main · 61ad804","New checkout · ~/code/hono-crud-11"),
        item("","retry","Node test runner","Three checks · One correction allowed")),
      meta("Awaiting approval. No checkout or run started.")),
  10:()=>stack(sectionTitle("Work items"),listOf(
    item("","passed","01 · Validate new tasks","POST /tasks rejects an empty title on main.",tag("passed","Integrated","positive")),
    item("","branch","02 · Validate edits","Apply the same rule to title updates.",tag("play","Ready","accent"))))+
    notice("branch","Ready for a claim","Item 01 is integrated. A worker can now take item 02 in a separate checkout."),
  9:()=>notice("passed","Verified on main","GET /tasks returns the saved tasks in insertion order.","good")+
    stack(sectionTitle("Integration record"),listOf(
      item("","branch","hono-crud-9 → main","Commit 8d27c1a · List tasks"),
      item("","passed","2 checks passed","An empty list returns an array. Saved tasks keep their original order.")))
};
// The conversation belongs to #12, even when a different card is open.
const dockedChat={rail:"board",extra:tag("lock","Private chat · #12 · Limit task results","muted"),
  placeholder:"Draft a follow-up…"};
function openCard(origin,[id,title,,status,stage],symbol) {
  const back=act(origin,"Back to "+taskOrigins[origin],"back","board-return");
  const docked=origin==="docked";
  if(stage==="session") {
    const requested=revisionReceipt.active;
    return chatPage("session",readyReply(),{requested,side:taskPane(true,requested,back),
      ...(docked?dockedChat:{placeholder:"Draft a private follow-up…"})});
  }
  const heading={brief:"Brief",plan:id===13?"Plan 2":"Plan 1",delegate:"Delegation preview",queue:"Build queue",done:"Integration"};
  const tone=stage==="done"?"positive":stage==="brief"?"muted":stage==="delegate"||id===13?"caution":"accent";
  const headingRow=strip(meta("hono-crud · #"+id),tag(symbol,status,tone));
  const body=stack(headingRow,titleBlock(title))+cardDetails[id]();
  const preview=by("strip inspection-title","<b>"+heading[stage]+"</b>"+tag("eye","Read-only","muted"));
  const detail=pane(bar(back,preview),paper(body,"reading"),"",docked?"dock":"");
  return docked?chatPage("docked",readyReply(),{...dockedChat,side:detail}):
    workspace(origin,detail,{rail:"board",wide:origin==="board"});
}

// Compact docks hide the conversation. Keep its last visible offset even
// when a card visit moves the hidden conversation into a new layout.
function readingPosition(thread) {
  // A layout change can hide the thread before the scroll event arrives.
  if(thread.clientHeight) thread.dataset.reading=thread.scrollTop;
  return Number(thread.dataset.reading||0);
}
function mountDockedConversation() {
  const workspace=$(".viewer .workspace");
  const thread=$(".dialogue .scroll",workspace);
  thread.onscroll=()=>readingPosition(thread);
  const close=$("[data-close-board]",workspace);
  if(!close) return;

  // Closing the dock changes the layout in place. Preserve the live reply,
  // composer selection and model throughout the transition.
  const dock=close.closest(".dock");
  const expand=$('.dialogue .bar [href="#board"]',workspace);
  const reopen=document.createElement("button");
  reopen.type="button";
  reopen.className="btn quiet";
  reopen.title="Reopen Kanban";
  reopen.setAttribute("aria-label",reopen.title);
  reopen.innerHTML=glyph("board")+"Kanban";
  function showBoard(open) {
    const top=readingPosition(thread);
    dock.hidden=!open;
    workspace.classList.toggle("paired",open);
    $('.rail [href="#board"]',workspace).classList.toggle("on",open);
    $('.rail [href="#session"]',workspace).classList.toggle("on",!open);
    if(open) reopen.replaceWith(expand);
    else expand.replaceWith(reopen);
    thread.scrollTop=top;
    $(open?".board-main input":".dialogue textarea",workspace).focus({preventScroll:true});
  }
  close.onclick=()=>showBoard(false);
  reopen.onclick=()=>showBoard(true);
}

// Only a visit from a card and back shares state. A standalone gallery
// example must never inherit the search or draft from another sample.
const boardVisit=(()=>{
  let visit;
  return path=>{
    const origin=cardLinks.get(path);
    const previous=visit;
    visit=null;
    const returning=previous?.origin===path;
    if(!origin && !returning) return path==="docked"?mountDockedConversation:undefined;
    const board=$(".viewer .board");
    const fromCard=origin && board && $(`.ticket[href="#${path}"]`,board);
    if(origin) {
      visit={origin,path};
      if(fromCard) Object.assign(visit,{query:$(".board-main input").value,
        left:board.scrollLeft,top:board.scrollTop,paneTop:board.closest(".scroll").scrollTop});
    }
    // Reuse the actual conversation, including its model, selection and draft.
    const keepChat=(fromCard && origin==="docked") || (returning && path==="docked");
    const chat=keepChat && $(".viewer .dialogue");
    const scroll=chat && readingPosition($(".scroll",chat));
    return ()=>{
      if(chat) {
        $(".viewer .dialogue").replaceWith(chat);
        $(".scroll",chat).scrollTop=scroll;
      }
      if(origin==="docked" || path==="docked") mountDockedConversation();
      if(origin) {
        $(".viewer .board-return").focus({preventScroll:true});
        return;
      }
      const grid=$(".viewer .board");
      if(previous.query!==undefined) {
        $(".board-main input").value=previous.query;
        grid.scrollLeft=previous.left;
        grid.scrollTop=previous.top;
        grid.closest(".scroll").scrollTop=previous.paneTop;
      }
      const card=$(`.ticket[href="#${previous.path}"]`,grid);
      card.focus({preventScroll:true});
      card.scrollIntoView({block:"nearest",inline:"nearest"});
    };
  };
})();

// A browser can stop scrolling as soon as a sliver of the next card appears.
// Observe while focused to reveal it on the first layout and after a resize.
function mountBoard(grid) {
  // List rows grow with their content, so the enclosing pane owns the viewport.
  const viewport=grid.matches(".as-list")?grid.closest(".scroll"):grid;
  if(viewport===grid) grid.addEventListener("scroll",()=>grid.classList.toggle("scrolled",grid.scrollTop>0));
  const follow=new ResizeObserver(()=>{
    const card=$(".ticket:focus-visible",grid);
    if(!card || !card.isConnected) return follow.disconnect();
    card.scrollIntoView({block:"nearest",inline:"nearest",behavior:"instant"});
  });
  grid.addEventListener("focusin",({target})=>{
    if(target.matches(".ticket")) follow.observe(viewport);
  });
  grid.addEventListener("focusout",()=>follow.disconnect());
}
