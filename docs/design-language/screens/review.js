const reportTag = (id,good) => strip(tag(good?"passed":"error",good?"3 of 3 passed":"1 failed · 2 passed",good?"positive":"negative"),meta(id));
const reportCard = good=>panel(stack(reportTag(good?"f31b20d":"8c05bf2",good),checks(good?"pass":"fail")));
function failure(paused) {
  const id=paused?"paused":"failed";
  return chatPage(id,runSession(),{side:dock("Runner checks",
    taskTitle(tag(paused?"pause":"retry",paused?"Needs your decision":"Correcting · 1 of 1","caution"))+
    stack(notice("error","GET /tasks?limit=0","Expected 400. The handler returned 200 and all three tasks.","bad"),
      strip(meta(paused?"Correction · 5ee218a":"First run · 8c05bf2"),meta("Node runner · 3 cases")),checks("fail"))+
    (paused?notice("pause","Correction used","The second candidate still fails. The worker has stopped. Review your brief before authorizing another attempt.","warn"):
      stack(notice("retry","One correction in progress","Fix the guard inside the original scope, then run all three checks again."),act("paused","View a second failure","error"))),
    footer(meta("Apply blocked"),paused?cta("saved","Review brief"):act("stop","Stop correction","stop")),"active")});
}
const commitPath=()=>tag("branch","hono-crud-12 → main","muted");
function patchRows(index=0,focus=false) {
  const {lines,first}=files[index];
  let n=first;
  return `<div class="code-lines patch">${lines.map(line=>{
    const num=line[0]==="-"?"":n++;
    const cls=focus && num===17?"highlight":line[0]==="+"?"added":line[0]==="-"?"removed":"";
    return `<div class="${cls}"><span>${num}</span><code>${syntax(line)}</code>${focus&&num===17?glyph("chat"):""}</div>`;
  }).join("")}</div>`;
}
function patchMain(index=0,focus=false,extra="",back="session",pending=false) {
  const header=bar(crumb(pending?"Pending edit":"Review #12"),actions(totals(pending?0:undefined),ic(back,"restore","Return to task")));
  const body=`<div class="patch-view">${strip(pending?tag("edit","AgentFS"):fileTabs(index?"tests":"changes",[["changes","app.js"],["tests","app.test.js"]]),
    meta(pending?"Working copy":"f31b20d"))}${strip(fileLabel("src/"+files[index].name),totals(index))}${patchRows(index,focus)}${extra}</div>`;
  return pane(header,body);
}
// Keep the simulated owner decision local to this gallery tab and candidate.
// The index and print layout always render their original, unsent samples.
const revisionReceipt=(()=>{
  const revision="f31b20d", recipient="Built-in agent";
  const key="magenta:request:"+location.pathname+":hono-crud:12:"+revision+":src/app.js:17";
  const example="Document GET /tasks?limit=0 in the README.\nInclude a curl example and the expected 400 response.";
  let text="";
  try { text=sessionStorage.getItem(key)||""; } catch { /* File previews may block storage. */ }
  function submit(value) {
    if(!value.trim()) return false;
    text=value;
    try { sessionStorage.setItem(key,text); } catch { /* Keep the in-memory receipt. */ }
    return true;
  }
  function card() {
    return `<section class="request-receipt" aria-label="Revision request">
      ${strip(tag("retry","Changes requested","caution"),"<code>"+revision+"</code>")}
      <p data-request-text></p>
      ${strip(tag("agent","Sent to "+recipient,"muted"),meta("src/app.js:17"))}
    </section>`;
  }
  function mount(node) {
    // A direct link to a requested state has a sample until the owner sends one.
    text ||= example;
    node.textContent=text;
  }
  return {revision,recipient,submit,card,mount,get active(){return !!text;}};
})();
function decisionContents(requested) {
  const title=requested?taskTitle(commitPath())+revisionReceipt.card():taskTitle(tag("passed","Ready to review","positive"));
  const evidence=listOf(item("checks","passed","All three checks passed","f31b20d · After one correction"),item("log","branch","main · 61ad804","Clean · No conflicts"));
  return title+(requested?evidence:stack(commitPath(),evidence))+
    stack(sectionTitle("1 open finding",meta("Current revision")),finding())+
    (requested?meta("No files applied. No new run started."):
      notice("merge","Apply both files to main?","This updates your local files and leaves Maya’s finding open. Committing is a separate step.")+
      actions(act("moved","Recheck target","retry"),act("private","Return to task","back")));
}
const narrowPatch=(pending)=>`<div class="compact-only">${strip(fileLabel("src/app.js",pending?"src/app.js":"src/app.js · f31b20d"),totals(pending?0:undefined))}${patchRows(0,!pending)}${pending?"":act("tests","Review test file","code")}</div>`;
const inspector = (id,details,bottom,focus=false,requested=false)=>workspace(id,patchMain(0,focus,"","session",id==="edits"),{
  side:dock(id==="integrate"?"Owner approval":"Review change",details+narrowPatch(id==="edits"),bottom,requested?"session":"changes"),
  rail:"changes",session:0,requested});
function revisionRequest() {
  const details=taskTitle(tag("edit","Draft","accent"))+
    stack(speakerLine("ChatGPT","To "+revisionReceipt.recipient,"Revision "+revisionReceipt.revision),finding())+
    `<label class="field">What would address this finding?
      <textarea data-request-note rows="5" required spellcheck="false" placeholder="Describe the revision and how to check it."></textarea>
      ${meta("This request won’t apply files or start another run.")}</label>`+
    narrowPatch(false);
  const send=`<button class="btn primary" data-send-request disabled>${glyph("up")}Send request</button>`;
  return workspace("integrate",patchMain(0,true),{rail:"changes",session:0,
    side:dock("Request changes",details,footer(act("integrate","Cancel"),send),"integrate")});
}
function mountRevisionRequest(note) {
  const panel=note.closest(".dock");
  const send=$("[data-send-request]",panel);
  note.focus();
  note.oninput=()=>send.disabled=!note.value.trim();
  send.onclick=()=>{
    if(!revisionReceipt.submit(note.value)) return;
    note.readOnly=true;
    $(".field small",panel).textContent="Changes requested · No files applied or runs started.";
    $(".status",panel).outerHTML=tag("check","Sent · Simulation","positive");
    $("footer",panel).innerHTML=act("saved","View brief")+act("session","View task")+cta("integrate","Owner review");
    $("footer .primary",panel).focus();
    history.replaceState(null,"","#integrate/requested");
  };
}
const latest=()=>stack(sectionTitle("Latest run",meta("Node · Isolated runner")),reportCard(true),
  meta("Same three checks · Brief 2 · No network"));
const gitTabs=id=>tabs(id,[["git","Changes","changes"],["log","History","clock"],["worktrees","Worktrees","branch"]]);
group("Checks and recovery","passed",[
  ["failed","First check failure","Compare expected and actual output during the one permitted correction.",()=>failure(false)],
  ["paused","Second failure","Pause the attempt and return the decision to the owner.",()=>failure(true)],
  ["unavailable","Runner unavailable","Keep missing evidence distinct from a failed or passing test.",()=>pageView("unavailable","Checks",
    taskTitle(tag("pause","Unavailable","caution"))+notice("error","Isolation could not be established","The runner couldn’t prepare a restricted checkout. No tests ran. No correction was used.","warn")+
    panel(stack(strip(meta("Candidate f31b20d"),meta("Brief 2")),checks("missing")))+
    actions(act("activity","View diagnostics","list"),act("saved","Review brief","brief")),{rail:"inbox",bottom:footer(tag("lock","Apply blocked","caution"),act("inbox","Return to inbox"))})],
  ["checks","Both run reports","Compare the immutable first report with the corrected candidate.",()=>pageView("checks","Verification",
    taskTabs("checks")+taskTitle(tag("passed","Ready to review","positive"))+latest()+
    stack(sectionTitle("First run",act("failed","See failure","eye")),reportCard(false)),
    {rail:"changes",bottom:footer(act("unavailable","Missing evidence"),cta("private","Review privately","lock"))})],
  ["record","Record a manual check","Keep an owner-entered result distinct from isolated runner evidence.",()=>pageView("record","Submitted build",
    titleBlock("Record a test result","Direct work · task/12-limit · f31b20d")+
    field("Command","npm test")+choice("Outcome",["Passed","Failed","Unavailable"])+
    field("Observations","3 tests passed in the separate checkout.","Recorded by Simon for this commit.",true)+
    notice("eye","Owner-entered result","This records your observation. It cannot replace the required checks for a managed attempt."),
    {rail:"board",cls:"reading",bottom:footer(act("queue","Cancel"),cta("queue","Record result","check"))})],
  ["private","Private result","Choose whether to share a review excerpt before integration.",()=>chatPage("private",readyReply(),{side:taskPane(false)})],
  ["interrupted","Interrupted work","Identify the last saved step and check for a live writer first.",()=>pageView("interrupted","Recovery",
    taskTitle(tag("pause","Worker status unknown","caution"))+notice("pause","Check the worker before retrying","Magenta closed while the checks were running. The checkout may still have a writer. No automatic restart was attempted.","warn")+
    listOf(item("activity","clock","Last saved step","Attempt 1 · Checking candidate · 10:33"),item("worktrees","branch","hono-crud-12","Claim retained · ~/code/hono-crud-12"))+
    actions(cta("reclaim","Inspect worker","eye"),act("files","Read files","folder")),{rail:"inbox",cls:"reading"})],
  ["reclaim","Reclaim a checkout","Release a stopped writer’s claim while keeping the edited files.",()=>pageView("reclaim","Recovery",
    taskTitle(tag("passed","Worker stopped","positive"))+notice("passed","No active writer found","The checkout has two saved edits. Releasing this claim keeps the branch and all files.","good")+
    taskFiles()+actions(act("interrupted","Keep claim"),cta("queue","Release claim","check")),{rail:"inbox",cls:"reading"})],
  ["save-error","Decision save failed","Retry the record without repeating an operation on disk.",()=>pageView("save-error","Review recovery",
    titleBlock("Your changes are on disk","hono-crud · #12 · Candidate f31b20d")+
    notice("error","The decision record didn’t save","The patch was applied. Retrying only saves the decision. It will leave the files alone.","bad")+
    taskFiles()+actions(cta("applied","Retry save","retry"),act("git","Inspect Git","branch")),{rail:"inbox",cls:"reading"})],
  ["uncertain","Unconfirmed apply","Inspect Git when shutdown interrupted the integration record.",()=>pageView("uncertain","Review recovery",
    titleBlock("Did the patch reach main?","hono-crud · #12 · f31b20d")+notice("pause","Apply status unknown","The app closed during integration. Compare the working tree and index to the recorded patch before continuing.","warn")+
    listOf(item("log","branch","Original base","main · 61ad804"),item("changes","changes","Recorded patch","2 files",totals()))+actions(cta("git","Inspect local changes","branch")),{rail:"inbox",cls:"reading"})]
]);
group("Changes and Git","changes",[
  ["changes","Review a patch","Review the implementation and follow a finding to its exact line.",()=>workspace("changes",patchMain(0,true,actions(act("finding","1 finding · Line 17","chat"),act("tests","Next file","arrow"),cta("integrate","Owner review","merge"))),{rail:"changes",session:0})],
  ["tests","Review the tests","Read the regression tests before checking the result.",()=>workspace("tests",patchMain(1,false,
    actions(act("changes","Previous file","back"),act("checks","Runner checks","passed"),cta("integrate","Owner review","merge")),"changes"),{rail:"changes",session:0})],
  ["edit-permission","Built-in edit request","Offer one edit or ordinary edits for the current run.",()=>chatPage("edit-permission",requestView(),{side:dock("File access",
    titleBlock("Edit src/app.js?","Built-in agent · hono-crud")+notice("edit","Stage an edit for review","The original file remains untouched until you apply the change.")+
    choice("Grant access",["This edit only","Ordinary edits for this run"])+meta("Protected reads require separate permission. Protected writes remain blocked."),
    footer(act("inbox","Decline"),cta("edits","Allow selected")),"inbox")})],
  ["edits","Staged built-in edits","Review a recoverable proposal separately from Git staging.",()=>inspector("edits",
    titleBlock("Pending edit","Built-in agent · Stored in AgentFS")+notice("eye","Original file unchanged","Magenta rechecks the file before applying the edit to your project.")+
    listOf(item("changes",fileIcons.icon("app.js"),"src/app.js","One staged edit",totals(0)),item("edit-permission","lock","Permission","This edit only")),
    footer(act("inbox","Discard","","danger"),cta("git","Apply edit","check")))],
  ["worktrees","Worktrees","Identify each checkout, branch and writer before switching.",()=>pageView("worktrees","Local Git",gitTabs("worktrees")+
    titleBlock("Worktrees","hono-crud · 2 checkouts")+listOf(item("project","folder","~/code/hono-crud","main · 61ad804",tag("passed","Clean","positive")),
    item("session","branch","~/code/hono-crud-12","task/12-limit · f31b20d",meta("#12 · Simon")))+
    stack(sectionTitle("New checkout"),field("Branch name","task/docs"),field("Working folder","~/code/hono-crud-docs"),actions(act("claim","Review checkout","branch"))),{rail:"changes"})],
  ["log","Local commit history","Compare a working branch to its base before reviewing the patch.",()=>pageView("log","Local Git",gitTabs("log")+
    strip(titleBlock("History","Local commits only"),act("worktrees","task/12-limit","branch"))+stack(
      sectionTitle("Ahead of main",totals()),listOf(item("changes","branch","Reject zero and verify list order","Built-in agent · Today",meta("f31b20d")),
        item("failed","branch","Add an optional limit","Built-in agent · Today",meta("8c05bf2"))))+
    stack(sectionTitle("main"),listOf(item("files","branch","Add task routes and seed tests","Simon · Yesterday",meta("61ad804")),item("markdown","branch","Document the API","Simon · Monday",meta("17f0ec4"))),
    actions(act("changes","Compare branches","changes"))),{rail:"changes"})],
  ["integrate","Owner approval","Review the exact candidate and unresolved finding before local apply.",()=>inspector("integrate",decisionContents(),footer(act("integrate/request","Request changes"),cta("applied","Approve and apply","merge")),true),
    {request:revisionRequest,requested:()=>inspector("integrate",decisionContents(true),
      footer(act("saved","View brief","brief"),cta("session","View task","back")),true,true)}],
  ["integrate-private","Approve privately","Review a private change without publishing it to a room.",()=>inspector("integrate-private",
    taskTitle(tag("lock","Private","muted"))+commitPath()+latest()+notice("merge","Apply both files to main?","The target is clean at 61ad804. No revision has been published. A separate local commit will still be required."),
    footer(act("private","Go back"),cta("applied","Approve and apply","merge")))],
  ["moved","Target changed","Preserve local work and require fresh evidence on the new base.",()=>inspector("moved",taskTitle(tag("lock","Apply blocked","caution"))+
    notice("branch","main moved after review","The checks cover an older base. No files have been changed.","warn")+
    listOf(item("log","clock","Reviewed base",reviewBase.reviewed),item("log","branch","Current main",reviewBase.current),item("checks","passed","Previous report","f31b20d · No longer eligible")),
    footer(act("log","History"),cta("delegate/current","Prepare fresh review","retry")))],
  ["applied","Applied locally","Keep the pending commit visible after approval.",()=>pageView("applied","Integration",taskTitle(tag("clock","Waiting for commit","accent"))+
    notice("passed","Applied to your working tree","Review the staged set and commit locally. Dependent work waits for commit verification.","good")+taskFiles()+
    stack(sectionTitle("Discussion"),finding()),{rail:"changes",bottom:footer(act("uncertain","Inspect apply status"),cta("git","Review local changes","changes"))})],
  ["git","Stage a hunk","Distinguish index contents from working-tree changes.",()=>pageView("git","Local Git",gitTabs("git")+
    strip(titleBlock("Changes","main · 2 files"),totals())+listOf(item("tests",fileIcons.icon("app.test.js"),"Staged · src/app.test.js","1 hunk",totals(1)),item("changes",fileIcons.icon("app.js"),"Unstaged · src/app.js","1 hunk",totals(0),"chosen"))+
    stack(strip(sectionTitle(fileLabel("src/app.js")),act("commit","Stage hunk","plus")),patchRows(0)),
    {rail:"changes",bottom:footer(meta("1 file staged"),actions(act("git","Unstage tests"),cta("commit","Stage all and review","arrow")))})],
  ["commit","Confirm local commit","Show the exact staged set and keep publishing separate.",()=>pageView("commit","Commit to main",
    titleBlock("Review staged changes","main · 2 files · +26 −1")+taskFiles()+field("Commit summary","Support optional limits on the task list")+
    field("Description","Preserve insertion order and reject invalid limits. Cover both cases in the route tests.","",true)+notice("branch","Local commit","This records the staged changes in the current repository. Nothing is pushed."),
    {rail:"changes",cls:"reading",bottom:footer(act("git","Back"),cta("verify","Commit 2 files","check"))})],
  ["verify","Verify project commit","Match the recorded patch to the project commit before releasing dependencies.",()=>pageView("verify","Integration",
    taskTitle(tag("clock","Verification pending","accent"))+listOf(item("log","branch","main · a721bf0","Support optional limits on the task list"),
    item("changes","changes","Candidate f31b20d","Based on 61ad804",totals()))+notice("eye","One dependent item is waiting","Verify that the commit contains the approved change before starting the next item."),
    {rail:"changes",bottom:footer(act("log","Inspect history"),cta("done","Verify commit","check"))})],
  ["done","Integrated change","Unlock the next item and preserve unresolved review feedback.",()=>pageView("done","Integration",
    taskTitle(tag("passed","Integrated","positive"))+notice("passed","Verified on main · a721bf0","Both files match the approved change. The next item is ready to claim.","good")+
    listOf(item("queue","brief","02 · Update API examples","Ready to claim"),item("finding","chat","Maya’s documentation finding","Still open on revision f31b20d"))+
    actions(cta("queue","View build queue","arrow"),act("board","Back to board","board")),{rail:"changes"})]
]);
