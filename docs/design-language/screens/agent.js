const pendingRows=()=>listOf(
  item("permission","lock","Run the route tests?","Codex · ~/code/hono-crud-12",tag("pause","Permission","caution")),
  item("question","chat","How should an empty list respond?","Built-in agent · hono-crud",meta("4m")),
  item("protected","lock","Read protected configuration?","Built-in agent · orbit-web",meta("8m")));
const nativeProfiles=[
  {key:"codex",name:"Codex",icon:modelMark("ChatGPT"),transport:"App Server",
    path:"/usr/local/bin/codex",args:"app-server",policy:"Starts in read-only mode with on-request approvals."},
  {key:"omp",name:"Oh My Pi",icon:glyph("terminal"),transport:"ACP",
    path:"/home/simon/.local/bin/omp",args:"acp --approval-mode always-ask",policy:"Requests approval in always-ask mode."}
];
const launchFolders=[
  {key:"checkout",path:"code/hono-crud-12"},
  {key:"main",path:"code/hono-crud"},
  {key:"orbit",path:"work/orbit-web"}
];
const launchKey=(profile,folder)=>profile===nativeProfiles[0] && folder===launchFolders[0]?"":profile.key+"/"+folder.key;
const launchRoute=(id,profile,folder)=>[id,launchKey(profile,folder)].filter(Boolean).join("/");
const agentsList=(selected=nativeProfiles[0],folder=launchFolders[0])=>listOf(
  ...nativeProfiles.map(p=>item(launchRoute("trust",p,folder),p.icon,p.name,"Native · "+p.transport,
    tag("passed","Found","positive"),p===selected?"chosen":"")),
  item("terminal","terminal","Codex","Interactive terminal",tag("passed","Found","positive")),
  item("profile",modelMark("Claude"),"Claude Agent","Native · ACP",tag("pause","Missing","muted")));
function launchReview(profile,folder) {
  const back=launchRoute("launcher",profile,folder);
  // Only the default case has a matching session in the sample transcript.
  const start=launchKey(profile,folder)
    ? `<button class="btn primary" data-simulate-launch>${glyph("play")}Trust and start</button>`
    : cta("native","Trust and start","play");
  return dock("Trust and start",
    `<div class="speaker">${profile.icon}<b>${profile.name}</b>${meta("Native · "+profile.transport)}</div>`+
    listOf(item("","terminal","Executable",profile.path),item("","code","Arguments",profile.args),
      item("","folder","Working folder","/home/simon/"+folder.path))+
    notice("lock","Direct · Your operating system access","This program may read files, run commands and contact services on launch. A worktree keeps edits separate but cannot restrict access.","warn")+
    meta(profile.policy+" Its account is separate from Magenta chat."),footer(act(back,"Cancel"),start),back);
}
function launchPage(id,profile=nativeProfiles[0],folder=launchFolders[0]) {
  const options=launchFolders.map(f=>`<option value="${launchRoute(id,profile,f)}" ${f===folder?"selected":""}>~/${f.path}</option>`);
  const body=stack(titleBlock("Start a coding agent","Programs found on this device. None have been started."),
    `<label class="field">Working folder<select data-launch-folder>${options.join("")}</select></label>`,
    searchBox("","Filter by agent or connection"),agentsList(profile,folder),
    actions(act("profile","Add profile","plus"),act("agents","Configure agents","gear")));
  const review=cta(launchRoute("trust",profile,folder),"Review "+profile.name,"arrow");
  const controls=id==="trust"?{side:launchReview(profile,folder)}:
    {cls:"reading",bottom:footer(meta("Uses the CLI’s own account"),review)};
  return pageView(id,"Coding agents",body,{rail:"terminal",project:folder.path.split("/").at(-1),...controls});
}
function launchVariants(id) {
  const choices={};
  for(const profile of nativeProfiles) for(const folder of launchFolders) {
    const key=launchKey(profile,folder);
    if(key) choices[key]=()=>launchPage(id,profile,folder);
  }
  return choices;
}
document.addEventListener("change",e=>{
  if(!e.target.matches(".viewer [data-launch-folder]")) return;
  const query=$(".viewer .stage input[type=search]").value;
  history.replaceState(null,"","#"+e.target.value);
  route();
  $(".viewer .stage input[type=search]").value=query;
  $(".viewer [data-launch-folder]").focus();
});
document.addEventListener("click",e=>{
  const button=e.target.closest(".viewer [data-simulate-launch]");
  if(!button) return;
  const back=button.closest("footer").querySelector("a");
  back.textContent="Back to launcher";
  button.outerHTML=`<span role="status">Launch simulated</span>`;
  back.focus();
});
const cliDraft="Review the tests for the limit parameter. Don’t change any files.";
function cliHead(id) {
  return bar(crumb("Codex","hono-crud-12"),actions(tabs(id,[["cli-chat","Chat","chat"],["terminal","Terminal","terminal"]]),ic("sessions","close","Fold session")));
}
function cliText() {
  return `<div class="term">
    <div>${modelMark("ChatGPT")} <b>Codex</b> <span>Direct · ~/code/hono-crud-12</span></div>
    <pre><b>›</b> ${cliDraft}

<span>•</span> Inspecting the route and test suite
  ├─ Read src/app.js
  └─ Read src/app.test.js

<span>•</span> <b>3 cases covered</b>

  GET /tasks          keeps insertion order
  GET /tasks?limit=2  returns a, b
  GET /tasks?limit=0  rejects zero

I didn’t run the suite. The test for a negative
limit is still missing.</pre>
    <div class="prompt-line">› <i></i></div></div>`;
}
const agentCompose=(name)=>`<div class="draft">${panel(stack(field("Message to "+name,""),strip(meta("Ctrl Enter to send"),cta("permission","Send","up"))))}</div>`;
const cliSession=(id)=>workspace(id,pane(cliHead(id),id==="terminal"?cliText():
  `<div class="conversation">${notice("terminal","Live terminal · Same Codex process","Only text you send here is passed to the terminal. Switch views with Alt G.")}
  ${me(cliDraft)}${stack(speakerLine("ChatGPT","Codex","Direct · Terminal"),tag("code","Read 2 files","muted"),
    "<p>The tests cover the default order, two results and zero. I didn’t run the suite. The test for a negative limit is still missing.</p>")}</div>`,
  id==="terminal"?footer(tag("terminal","Direct · Process running","positive"),act("cli-chat","Chat · Alt G","chat")):agentCompose("Codex"),
  id==="terminal"?"console":"dialogue"),{rail:"terminal"});
const nativeSession=()=>pane(bar(crumb("Codex","hono-crud-12"),actions(act("handoff","Hand off","arrow"),ic("sessions","close","Fold session"))),
  `<div class="conversation">${me(cliDraft)}${stack(speakerLine("ChatGPT","Codex","Direct · App Server"),
    listOf(item("files",fileIcons.icon("app.js"),"Read src/app.js","Lines 8–27",tag("passed","Done","positive")),item("tests",fileIcons.icon("app.test.js"),"Read src/app.test.js","3 cases",tag("passed","Done","positive"))),
    "<p>I found three cases. I can run the existing suite before I summarize the gaps.</p>",
    item("permission","lock","Run npm test?","Waiting for your permission",glyph("next"),"chosen"))}</div>`,agentCompose("Codex"),"dialogue");
const questionPane=()=>dock("Question · Attempt 1",titleBlock("How should an empty list respond?","Built-in agent · hono-crud · #13")+
  notice("pause","Waiting for your answer","The handler currently returns an empty array. Should this change for an empty result?")+
  field("Answer","Keep 200 and return an empty JSON array.","This reply goes only to the waiting request. It grants no extra access.",true),
  footer(act("inbox","Later"),cta("sessions","Send answer","up")),"inbox");
group("Agents and inbox","terminal",[
  ["sessions","Session board","Return to running, waiting, finished and interrupted sessions.",()=>pageView("sessions","Session board",
    titleBlock("Sessions","Across all projects on this device")+
    stack(sectionTitle("Waiting for you",act("inbox","Inbox","inbox")),pendingRows())+
    stack(sectionTitle("Running",meta("2 sessions")),listOf(
      item("active",modelMark("ChatGPT"),"Limit task results","hono-crud-12 · Built-in agent",tag("clock","Checking","accent")),
      item("terminal","terminal","Codex terminal","hono-crud-12 · Direct",meta("Live"))))+
    stack(sectionTitle("Recently active"),listOf(item("resume","pause","Review queue retries","relay · Oh My Pi",tag("retry","Interrupted","caution")),
      item("session","passed","Task response review","hono-crud · 2 files",meta("Unread")))),
    {project:"",tools:cta("launcher","Start agent","plus")})],
  ["inbox","Review inbox","Open one pending decision without approving anything.",()=>pageView("inbox","Review inbox",strip(titleBlock("Review inbox"),act("activity","Activity","clock"))+
    stack(sectionTitle("Requests",meta("3 waiting")),pendingRows())+
    stack(sectionTitle("Ready to review"),listOf(item("integrate","changes","Limit task results","hono-crud · 3 checks passed · 1 open finding",totals()),
      item("edits","code","Built-in edits","hono-crud · 1 staged edit awaiting approval")))+
    stack(sectionTitle("Recovery"),listOf(item("interrupted","pause","Check the worker","Last saved during tests · hono-crud-12"),item("save-error","error","Review decision needs saving","No need to apply again"))),
    {project:"",tools:act("question","Next request · F8","next")})],
  ["activity","Activity history","Inspect a timeline and jump back to a recorded attempt.",()=>pageView("activity","Activity",
    strip(titleBlock("Activity"),act("sessions","All sessions","grid"))+tabs("activity",[["activity","This task"],["sessions","All projects"]])+
    stack(sectionTitle("Today",meta("hono-crud · #12")),listOf(
      item("checks","passed","All three cases passed","f31b20d · Correction 1 of 1",meta("10:34")),
      item("failed","error","Zero returned 200","8c05bf2 · First report",meta("10:33")),
      item("files","changes","Changed two files","src/app.js · src/app.test.js",meta("10:33")),
      item("active","play","Started managed attempt","hono-crud-12 · Built-in agent",meta("10:32")),
      item("approved","check","Simon approved Brief 2","Three checks · One correction allowed",meta("10:32")),
      item("saved","brief","Saved a short brief","From Limit task results",meta("10:29")))),{rail:"sessions"})],
["launcher","Agent launcher","Choose an installed program, connection and working folder.",()=>launchPage("launcher"),launchVariants("launcher")],
  ["trust","Review direct launch","Read the full executable path, arguments and access before starting.",()=>launchPage("trust"),launchVariants("trust")],
  ["native","Native coding session","Read tool activity and return to a pending CLI request.",()=>workspace("native",nativeSession(),{rail:"terminal"})],
  ["permission","One-time permission","Match the command to the requesting agent and checkout.",()=>workspace("permission",nativeSession(),
    {rail:"terminal",side:dock("Permission requested",speakerLine("ChatGPT","Codex","Direct · Request 8")+titleBlock("Run the project tests?","/home/simon/code/hono-crud-12")+
      codeBox("Shell","npm test")+notice("terminal","Runs project code","Scripts can use your account permissions. Approval covers this request once.","warn"),
      footer(act("native","Decline"),cta("native","Allow once","check")),"native")})],
  ["terminal","Live terminal","Inspect the direct CLI and switch to Chat with Alt G.",()=>cliSession("terminal")],
  ["cli-chat","Chat with the terminal","Keep the same process and review text before sending it.",()=>cliSession("cli-chat")],
  ["handoff","Agent handoff","Check the outgoing reply, recipient and unfinished draft.",()=>workspace("handoff",nativeSession(),
    {rail:"terminal",side:dock("Hand off reply",strip(speakerLine("ChatGPT","Codex","Source"),tag("arrow","Oh My Pi","accent"))+
      field("Text to share","The tests cover default order, two results and zero. Please check the negative case.","The rest of the session and permissions stay behind.",true)+
      choice("Destination",["Oh My Pi · hono-crud-12","Claude Agent · hono-crud"])+
      notice("edit","This launch already has a draft","“Inspect the pagination tests…” Replacing it only prepares a new draft.","warn"),
      footer(act("native","Keep draft"),cta("launcher","Replace draft")),"native")})],
  ["question","Reply to a worker","Answer just the waiting question without changing permissions.",()=>pageView("question","Review inbox",pendingRows(),{rail:"inbox",side:questionPane()})],
  ["protected","Protected file request","Require separate consent for a sensitive read and block protected writes.",()=>pageView("protected","Review inbox",pendingRows(),
    {rail:"inbox",project:"",side:dock("Protected read",titleBlock("Read .env.local?","Built-in agent · orbit-web")+
      notice("lock","This file may contain secrets","Contents could be sent to ChatGPT. Approval for ordinary files does not cover this read. Protected writes remain blocked.","warn")+
      field("Safer reply","Use the public example configuration instead.","",true),footer(act("sessions","Allow this read"),cta("inbox","Decline and reply")),"inbox")})],
  ["resume","Native session recovery","Ask the CLI to restore a saved session without replaying a prompt.",()=>pageView("resume","Session recovery",
    titleBlock("Review queue retries","Oh My Pi · relay · Last active yesterday")+listOf(item("","terminal","Direct · ACP","/usr/local/bin/omp acp --approval-mode always-ask"),
      item("","folder","Checkout","/home/simon/code/relay"))+notice("retry","Ask the agent to restore this session?","The previous process ended. The agent may have retained its history. Magenta will not resend the prompt.")+
    actions(cta("resume-failed","Try to resume","retry"),act("sessions","Keep closed")),{rail:"sessions",project:"relay",cls:"reading"})],
  ["resume-failed","Resume unavailable","Keep the saved summary when the CLI can no longer restore the session.",()=>pageView("resume-failed","Session recovery",
    titleBlock("Review queue retries","Oh My Pi · relay")+notice("error","Session no longer available","The agent could not find this session. No request was replayed.","bad")+
    stack(sectionTitle("Last saved activity"),item("activity","clock","Read queue tests","Yesterday · 16:32"))+
    actions(act("sessions","Back to sessions"),cta("launcher","Prepare new session","plus")),{rail:"sessions",project:"relay",cls:"reading"})]
]);
