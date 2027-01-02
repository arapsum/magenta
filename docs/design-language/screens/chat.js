const me = text => `<div class="mine">${text}</div>`;
const speakerLine = (model,name,sub) => `<div class="speaker">${model?modelMark(model):mark()}<b>${name}</b>${meta(sub)}</div>`;
const replyActions = () => actions(ic("side","quote","Quote in side chat"),ic("bookmarks","star","Bookmark reply"),
  ic("split","branch","Branch and compare"),ic("details","eye","Reply details"),ic("notes","edit","Save to notes"));
// A reply records its own model, independently of the next message.
function modelLine(name,level) {
  const model=modelPicker.lookup(name);
  return speakerLine(model.agent,model.agent,model.name+(level==null?"":" · "+model.efforts[level]));
}
const answer = (content,author=speakerLine("ChatGPT","ChatGPT","GPT-6.3 · High")) =>
  `<div class="answer">${author}${content}${replyActions()}</div>`;
function composer({draft="",placeholder="Ask a question or describe a change…",project=true,folder="hono-crud",temporary=false,busy=false,send="receipt",picker,extra="",stop="new"}={}) {
  return `<div class="compose">
    ${extra}<textarea rows="2" placeholder="${placeholder}" aria-label="Message" spellcheck="false">${draft}</textarea>
    <div class="compose-tools">
      ${modelPicker.trigger(picker)}
      ${actions(temporary?tag("lock","Temporary"):actions(ic("attachments","plus","Attach files"),ic("prompts","book","Prompt library"),
        project?to("context",glyph("folder")+by("optional",folder),"scope","Project context · "+folder):ic("attach","folder","Attach project")),
        busy?act(stop,"Stop","stop"):ic(send,"up","Send message","send"))}
    </div></div>`;
}
function dialogue(name,body,options={}) {
  const {project=true,tab="",tools=actions(ic("find","search","Find in chat"),ic("split","split","Split"),ic("board","context","Open board")),head=""}=options;
  return pane(bar(crumb(name,project?(options.folder||"hono-crud"):""),tools),head+`<div class="conversation">${body}</div>`,
    `<div class="draft">${composer(options)}</div>`,"dialogue "+tab);
}
function chatPage(id,body,opts={}) {
  return workspace(id,dialogue(opts.name||"Limit task results",body,opts),{rail:"session",session:opts.project===false?-1:0,...opts});
}
const requestView = author => me(taskPrompt)+answer(`<p>Right now, <code>GET /tasks</code> returns every task in insertion order. The existing test covers the default response.</p>
  <p>I’d keep that test and add two more cases.</p>${checks("proposal")}${actions(cta("brief","Create task","brief"),act("pair","Compare answers","split"))}`,author);
function readyReply() {
  return me(taskPrompt)+`<div class="answer">${to("activity",glyph("next")+"Worked for 1m 42s · 2 files","status muted")}
    ${speakerLine("","Built-in agent","ChatGPT · #12")}
    <p>I added <code>limit</code> to <code>GET /tasks</code>. Without it, the route returns all tasks in their original order.</p>
    <p>The first run let zero through. I fixed the guard and added a regression test. A zero limit now returns <code>400</code>.</p>
    ${taskFiles()}${to("checks",tag("passed","3 checks passed","positive")+glyph("next"),"status")}
  </div>`;
}
function taskPane(shared=true,requested=false,back="") {
  const head=back?bar(back,actions(act("changes","Changes"),act("checks","Checks"),ic("integrate","expand","Expand review"))):
    bar(tabs("session",[["session","Task","brief"],["changes","Changes","changes"],["checks","Checks","passed"]]),
      actions(ic("integrate","expand","Expand review"),ic("chat","close","Close panel")));
  const summary=requested?taskTitle(commitPath())+revisionReceipt.card():
    stack(strip(meta("hono-crud · #12"),tag("inbox","Ready to review","accent")),titleBlock("Limit task results"),
      tag("branch","hono-crud-12 → main","muted"));
  return pane(head,paper(
    summary+item(requested?"saved":"approved","brief","Approved brief","","","divider")+
    stack(sectionTitle("Runner checks",meta("f31b20d")), checks(),to("failed",tag("clock","Passed after one correction")+" "+glyph("next"),"status muted"))+
    stack(sectionTitle("Review",meta(shared?"Shared excerpt only":"Private")),
      shared?finding():notice("lock","Only you can see this result","Share a revision to ask a teammate for feedback."))),
    footer(shared?tag("chat","1 open finding"):act("share","Share revision","share"),
      cta(shared?"integrate":"integrate-private",requested?"Owner review":"Review and apply","arrow")),"dock");
}
const resultChat={picker:{showProvider:true},placeholder:"Draft a private follow-up…"};
const resultTask=(requested=false)=>chatPage("session",readyReply(),{
  ...resultChat,side:taskPane(true,requested),requested});
const jvm = author => me("How does the JVM work?")+answer(`<p>The JVM runs Java bytecode. It loads your classes, verifies the instructions, then starts executing them.</p>
  <div class="flow">${["Source","Bytecode","Machine code"].join(glyph("arrow"))}</div>
  <h2>What happens as it runs?</h2><p>Frequently used methods can be compiled to native code by the just-in-time compiler. Other methods may stay interpreted.</p>
  <p>The garbage collector reclaims memory when objects are no longer reachable.</p>`,author);
function home() {
  return pane(bar(crumb("New chat",""),actions(act("temporary","Temporary chat","lock"),ic("tabs","down","Open tabs"))),
    `<div class="home">${mark()}<h1>Good morning, Simon</h1><p>What would you like to work on?</p>
      ${composer({project:false,send:"plain"})}
      ${actions(act("attach","Open project","folder"),act("launcher","Start agent","terminal"),act("prompts","Use a prompt","book"))}
    </div>`,`<div class="resume">${sectionTitle("Continue working",to("search","All chats "+glyph("arrow"),"status muted"))}
      ${listOf(item("session",modelMark("ChatGPT"),"Limit task results","hono-crud · #12",tag("chat","1 open finding","accent")),
        item("split",modelMark("Claude"),"Fix sign-in redirect","orbit-web",meta("8m")))}</div>`,"dialogue");
}
const chatTabs = selected=>tabs(selected,[["plain",modelMark("ChatGPT")+"JVM"],["session",modelMark("ChatGPT")+"Limit task results"],["new","New chat","chat"]]);
const choice = (title,labels,index=0) => `<label class="field">${title}<select>${labels.map((l,i)=>`<option ${i===index?"selected":""}>${l}</option>`).join("")}</select></label>`;
const modelChoice = (title,model,level) => stack(
  strip("<b>"+title+"</b>",tag("passed","Connected","positive")),modelPicker.trigger({name:model,level,showProvider:true}));
const codeBox = (file,code) => `<div class="source"><div>${tag("code",file)}${ic("attachments","expand","View source")}</div><pre>${code}</pre></div>`;
const askSide = () => dock("Side chat",notice("lock","Temporary · ChatGPT","Only this excerpt and your side messages go to the provider.")+
  `<blockquote>Keep the <b>default order</b> when <code>limit</code> is missing.</blockquote>`+
  stack(me("What determines the order?"),answer("<p>A JavaScript <code>Map</code> iterates in insertion order. Updating an existing key keeps its position.</p>")),
  footer(meta("Outside local history"),act("chat","Quote in draft","quote")),"chat");
const comparePane=(model,reply,n)=>pane(bar(modelLine(model),ic("pair","gear","Change comparison")),
  paper(tag("reasoning",n?"High effort":"Low effort","muted")+`<div class="answer"><h2>${reply}</h2>
    <p>${n?"Return all tasks when the parameter is absent. Validate the value before slicing the ordered list.":"Limit the iterator directly so the handler can stop as soon as it has enough results."}</p>
    ${codeBox("JavaScript",syntax(n?"return c.json(items.slice(0, n))":"if (results.length === limit) break"))}
    <p>${n?"A zero or negative value should return a 400 response.":"Test the default order as well as a zero limit. Both cases should stay explicit."}</p></div>`),
  footer(tag("passed",by("stacked-author",modelPicker.lookup(model).agent+" ·")+"Complete","positive"),act("chat","Use in draft","quote")));
const paneSwitch=(label,...names)=>`<div class="pane-switch segment" role="group" aria-label="${label}">
  ${names.map((name,i)=>`<button type="button" aria-pressed="${!i}">${name}</button>`).join("")}</div>`;
function compareAnswers(...answers) {
  const labels=answers.map(([name])=>{
    const {agent}=modelPicker.lookup(name);
    return modelMark(agent)+agent+" · "+name;
  });
  return `<div class="twins comparison">${paneSwitch("Answer",...labels)}${answers.map(a=>comparePane(...a)).join("")}</div>`;
}
function mountPaneSwitch(twins) {
  const control=$(".pane-switch",twins), buttons=$$("button",control);
  const panes=$$(".pane",twins), scroller=twins.closest(".scroll")||twins;
  let selected=0;
  function mark(i) {
    selected=i;
    buttons.forEach((button,j)=>button.setAttribute("aria-pressed",i===j));
  }
  function reveal(i,enter=false) {
    mark(i);
    if(control.offsetHeight) panes[i].scrollIntoView({block:"start",inline:"nearest"});
    if(enter) {
      const heading=$(".bar",panes[i]);
      heading.tabIndex=-1;
      heading.focus({preventScroll:true});
    }
  }
  buttons.forEach((button,i)=>{
    const pane=panes[i];
    pane.id="paired-pane-"+i;
    pane.setAttribute("aria-label",button.textContent);
    button.setAttribute("aria-controls",pane.id);
    button.onclick=()=>reveal(i,true);
    pane.addEventListener("focusin",()=>mark(i));
  });
  // A scroll can leave a live editor or action in the pane that just went
  // out of view. Park focus on the switch, never on a different live action.
  control.tabIndex=-1;
  control.onkeydown=e=>{
    if(e.altKey||e.ctrlKey||e.metaKey) return;
    if(e.target===control && e.key==="Tab") {
      e.preventDefault();
      const targets=$$("a,button,textarea",panes[selected]);
      const next=(e.shiftKey?targets.reverse():targets).find(el=>{
        const r=el.getBoundingClientRect();
        return r.width && [r.top+1,r.bottom-1].every(y=>el.contains(document.elementFromPoint(r.left+r.width/2,y)));
      });
      if(next) next.focus({preventScroll:true});
      else reveal(selected,true);
      return;
    }
    // The second button precedes the first pane in reading order.
    if(e.key==="Tab" && !e.shiftKey && e.target===buttons[1] && e.target.matches("[aria-pressed=true]")) {
      e.preventDefault();
      reveal(1,true);
      return;
    }
    if(!["ArrowLeft","ArrowRight","Home","End"].includes(e.key)) return;
    e.stopPropagation();
    e.preventDefault();
    const i=Number(e.key==="ArrowRight"||e.key==="End");
    buttons[i].focus({preventScroll:true});
    reveal(i);
  };
  // Prefer the focused tool while visible. Manual scrolling follows the reading area.
  function sync() {
    if(!control.offsetHeight) return;
    const top=control.getBoundingClientRect().bottom, bottom=scroller.getBoundingClientRect().bottom;
    // In a tall view both headings may fit even at the end of the scroll.
    const active=panes.findIndex((pane,i)=>pane.contains(document.activeElement)||
      (buttons[i]===document.activeElement && buttons[i].matches("[aria-pressed=true]")));
    if(active>=0) {
      const el=buttons[active]===document.activeElement?$(".bar",panes[active]):document.activeElement;
      const r=el.getBoundingClientRect();
      if(r.top>=top && r.bottom<=bottom) return mark(active);
    }
    mark(Number(panes[1].getBoundingClientRect().top<=(top+bottom)/2));
    if(active>=0 && active!==selected && panes[active].contains(document.activeElement)) {
      control.focus({preventScroll:true});
    }
    if(document.activeElement===control) destination=selected;
  }
  let readingOffset=0;
  scroller.addEventListener("scroll",()=>{
    if(control.offsetHeight) readingOffset=scroller.scrollTop;
    sync();
  });
  // A switch button vanishes at desktop width. Hand focus to its own pane.
  let destination;
  control.addEventListener("focusin",e=>destination=e.target===control?selected:buttons.indexOf(e.target));
  control.addEventListener("focusout",e=>{
    if(e.relatedTarget || control.offsetHeight) destination=undefined;
  });
  // Widening may make a whole transcript fit and clamp its scrollTop to 0.
  const offsets=new Map();
  for(const chat of $$(".dialogue>.scroll",twins)) {
    chat.addEventListener("scroll",()=>{
      if(control.offsetHeight && chat.scrollHeight>chat.clientHeight) offsets.set(chat,chat.scrollTop);
    });
  }
  let stacked=!!control.offsetHeight;
  const follow=new ResizeObserver(()=>{
    if(!twins.isConnected) return follow.disconnect();
    if(!control.offsetHeight && destination!==undefined) {
      if(document.activeElement===document.body || control.contains(document.activeElement)) reveal(destination,true);
      destination=undefined;
    }
    const focused=$(":scope>.pane :focus, .model-trigger[aria-expanded=true]",twins);
    if(!stacked && control.offsetHeight) {
      for(const [chat,offset] of offsets) chat.scrollTop=offset;
      // A passive reader can be partway through either answer.
      if(scroller!==twins && !focused) scroller.scrollTop=readingOffset;
      else if(selected || focused) reveal(selected);
    }
    stacked=!!control.offsetHeight;
    // Align a heading below the sticky switch. A nearest-edge scroll alone
    // can snap back to the preceding conversation or show its answer instead.
    focused?.scrollIntoView({block:stacked && focused.closest(".bar")?"start":"nearest",inline:"nearest"});
    sync();
  });
  follow.observe(scroller);
}
group("Conversations","chat",[
  ["new","New chat","Start with a question, a folder or an installed agent.",()=>workspace("new",home(),{rail:"session"})],
  ["plain","Standalone conversation","Keep personal chats independent of the last project.",()=>chatPage("plain",jvm(modelLine("6.3 Astra",2)),{picker:{showProvider:true},project:false,name:"How the JVM works",send:"plain",head:chatTabs("plain"),tools:actions(ic("slash","terminal","Typed commands"),ic("tabs","down","Open tabs"),ic("attach","folder","Attach project"),ic("export","more","Manage chat"))})],
  ["chat","Project conversation","Turn a suggestion into a task without starting work.",()=>chatPage("chat",requestView(),{tools:actions(act("brief","Create task","brief"),ic("board","board","Board"),ic("files","context","Files"))})],
  ["session","Result and task","Reopen the exact task, check report and finding from the session.",resultTask,
    {requested:()=>resultTask(true)}],
  ["receipt","Prompt received","Acknowledge Enter locally, before the project or provider is ready.",()=>chatPage("receipt",me(taskPrompt)+
    stack(strip(tag("clock","Preparing project · hono-crud","accent"),meta("Local · Waiting to send")),
    notice("folder","Checking attached context","The prompt is here. ChatGPT hasn’t received it yet.")),{busy:true,stop:"chat",placeholder:"Preparing your request…"})],
  ["blocked","Attachment unavailable","Keep the exact draft, folder and selection when preparation fails.",()=>chatPage("blocked",notice("error","Couldn’t read src/app.js · lines 8–19","Nothing was sent. The file moved after you attached it.","bad")+actions(act("context","Choose excerpt","code"),act("receipt","Retry","retry")),
    {draft:taskPrompt,extra:tag("error","src/app.js · 8–19","negative")})],
  ["stream","Streaming reply","Follow tool activity and stop the current turn.",()=>chatPage("stream",me(taskPrompt)+stack(
    speakerLine("ChatGPT","ChatGPT","GPT-6.3 · High"),listOf(item("files",fileIcons.icon("app.js"),"Read src/app.js","Lines 8–28",tag("passed","Done","positive")),
      item("activity","clock","Checking existing tests","src/app.test.js",meta("3s"))),
    `<p>The list currently returns the values in insertion order. I’m checking how the route handles invalid input…</p>`),{busy:true,stop:"retry"})],
  ["retry","Interrupted reply","Resume the conversation with the same provider after a network failure.",()=>chatPage("retry",me(taskPrompt)+stack(speakerLine("ChatGPT","ChatGPT","GPT-6.3 · High"),"<p>The list currently returns the values in insertion order…</p>",
    notice("error","Connection lost","Partial reply saved. Retrying sends the request to ChatGPT again.","bad"),actions(cta("stream","Retry with ChatGPT","retry"),act("chat","Edit request","edit"))))],
  ["temporary","Temporary chat","Explain retention before sending a chat without project tools.",()=>chatPage("temporary",notice("lock","Outside local history","ChatGPT receives your messages and may retain them. Closing this chat discards the local copy.")+
    me("What is a stable sort?")+answer("<p>Equal items keep their original order. A list sorted by priority will keep earlier arrivals first within each priority.</p>"),
    {project:false,temporary:true,name:"Temporary chat",tools:act("new","Discard","close"),send:"temporary"})],
  ["side","Quote and side chat","Read a formatted excerpt and bring a follow-up back to the main draft.",()=>chatPage("side",requestView(),{side:askSide()})],
  ["split","Branch and split","Compare a new direction with the original conversation.",()=>workspace("split",
    `<div class="twins">${paneSwitch("Conversation",glyph("chat")+"Original",glyph("branch")+"Branch")}
    ${dialogue("Original",requestView(modelLine("6.3 Astra",2)),{picker:{showProvider:true},tools:ic("chat","restore","Return to original")})}
    ${dialogue("Branch · Cursor pagination",me("What if the list grows to a million tasks?")+answer("<p>Use a stable cursor. Return the last task ID with each page and start the next query after it.</p><blockquote>Keep insertion order across pages.</blockquote><p>That would change the response shape, so I’d propose it separately.</p>",modelLine("Sonnet",2)),{picker:{showProvider:true},tools:ic("chat","close","Close branch")})}</div>`,{wide:true,rail:"session",session:0})],
  ["tabs","Open tabs","Find a conversation, jump to a task or reopen a closed tab.",()=>chatPage("tabs",jvm(),{name:"How the JVM works",project:false,side:dock("Open tabs",
    searchBox("","Filter tabs")+stack(sectionTitle("Open",meta("3 tabs")),listOf(item("plain",modelMark("ChatGPT"),"How the JVM works","No project",meta("Current")),
      item("session",modelMark("ChatGPT"),"Limit task results","hono-crud · #12"),item("new","chat","New chat","Unsent draft")))+
    stack(sectionTitle("Recently closed"),item("split","branch","Cursor pagination","hono-crud",glyph("retry"))),footer(act("activity-view","Activity view","list"),act("new","New chat","plus")),"plain")})],
  ["models","Model and effort","Pick a model beside your draft. Open Low to compare reasoning levels.",()=>chatPage("models",
    requestView(modelLine("6.3 Astra",2)),{picker:{name:"6.2 Sol",level:0,preview:true,showProvider:true},tools:actions(act("pair","Compare models","split"),ic("providers","gear","Manage providers"))})],
  ["pair","Set up comparison","Inspect the shared question and choose independent effort for each answer.",()=>pageView("pair","Compare models",
    field("Question",taskPrompt,"Only this text goes to each provider. No project files, tools or history.",true)+
    `<div class="columns">${panel(modelChoice("First model","6.3 Astra",2))}${panel(modelChoice("Second model","Sonnet",0))}</div>`+
    notice("eye","Two separate requests","Each provider handles its own request. You can stop either answer separately."),
    {cls:"comparison-setup",project:"",rail:"session",bottom:footer(act("chat","Cancel"),cta("compare","Compare answers","split"))})],
  ["compare","Compare answers","Review the question once and set effort independently for each model.",()=>workspace("compare",pane(
    bar(crumb("Compare models",""),act("pair","Edit question","edit")),
    stack(panel(stack(tag("lock","Only this question goes to both providers","muted"),"<p>"+taskPrompt+"</p>")),
    compareAnswers(["6.3 Astra","Slice the result",2],["Sonnet","Stop at the limit",0]))),
    {wide:true,rail:"session"})],
  ["details","Reply details","Inspect the provider, usage and recorded timing for one reply.",()=>chatPage("details",requestView(),{side:dock("Reply details",speakerLine("ChatGPT","ChatGPT","GPT-6.3 · High")+
    listOf(item("","clock","First output","After sending",meta("1.8s")),item("","passed","Completed","Total generation",meta("14s")),
    item("","list","Tokens","Input · Output",meta("1,204 · 362")),item("context","folder","hono-crud","1 excerpt · Instructions on"))+
    act("activity","View activity","list"),"","chat")})],
  ["slash","Typed commands","Show the model’s commands and explain when a folder is required.",()=>chatPage("slash",
    jvm(),{project:false,head:chatTabs("plain"),name:"How the JVM works",draft:"/",extra:listOf(
    item("plain","chat","/explain","Explain text or an image",meta("Tab"),"chosen"),item("attach","brief","/plan","Attach a project to continue"),item("attach","changes","/review","Review current changes · Project required"))})],
  ["activity-view","Activity display","Choose how much tool detail to show for this tab.",()=>chatPage("activity-view",readyReply(),{side:dock("Activity view",
    titleBlock("Limit task results","Only this conversation tab will change.")+listOf(item("session","check","Standard","Fold completed steps.","","chosen"),
    item("session","eye","Quiet","Hide successful steps after the final reply."),item("activity","list","Expanded","Show completed timelines."))+
    notice("inbox","Requests stay visible","Live work, failed steps and pending decisions remain accessible in every view."))})],
  ["find","Find in chat","Follow a matching passage without losing the conversation.",()=>chatPage("find",me(taskPrompt)+answer("<p>Use <mark>limit</mark> to cap the response. Leave it out to return the whole list.</p>")+me("Should we allow a negative limit?")+
    answer("<p>Reject negative values and zero. They can share the same 400 response.</p>"),{head:strip(searchBox("limit","Find in conversation"),actions(meta("2 of 3"),ic("chat","up","Previous match"),ic("chat","down","Next match"),ic("chat","close","Close find")))})]
]);
