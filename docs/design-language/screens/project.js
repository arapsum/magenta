const projectTabs = id=>tabs(id,[["project","Overview","folder"],["files","Files","code"],["changes","Changes","changes"],["board","Tasks","board"],["notes","Notes","edit"]]);
const folderList=()=>listOf(item("project",projectMark(),"hono-crud","~/code/hono-crud",meta("main")),
  item("attach",projectMark("O"),"orbit-web","~/work/orbit-web",meta("fix/login")),
  item("attach",projectMark("R"),"relay","~/code/relay",meta("main")),
  item("empty","folder","sandbox","~/code/sandbox",meta("Empty")));
const appFile=["files","app.js"], readmeFile=["markdown","README.md"], dataFile=["data","tasks.csv"];
const editorTabs=[appFile,readmeFile,dataFile];
const sourceFiles=[appFile,["tests","app.test.js"],["files","server.js"]];
const rootFiles=[readmeFile,dataFile,["instructions","AGENTS.md"]];
const treeEntries=(id,entries)=>entries.map(([route,name])=>
  to(route,fileIcons.icon(name)+name,editorTabs.some(([tab,text])=>id===tab&&name===text)?"current":"")).join("");
const fileTree=(id)=>`<div class="tree">${strip(meta("EXPLORER"),ic("quick","search","Quick open"))}
  <details open><summary>${glyph("down")}${glyph("folder")}src</summary>
  ${treeEntries(id,sourceFiles)}</details>
  ${treeEntries(id,rootFiles)}
  ${to("file-stars",glyph("star")+"Bookmarks")}</div>`;
const fileTools=()=>actions(ic("quick","search","Quick open"),ic("code-search","list","Search project"),ic("file-stars","star","File bookmarks"));
function codeLines(source,first,from,toLine) {
  return `<div class="code-lines">${source.map((s,i)=>{
    const n=i+first;
    return `<div class="${n>=from && n<=toLine?"highlight":""}"><span>${n}</span><code>${syntax(s)}</code></div>`;
  }).join("")}</div>`;
}
const jsSource=files[0].lines.filter(l=>!l.startsWith("-")).map(l=>l.slice(1));
function editor(id,content,name,bottom="") {
  return workspace(id,pane(bar(crumb("Files"),fileTools()),`<div class="editor">${fileTree(id)}
    <div class="document">${bar(fileTabs(id,editorTabs))}
    ${strip(meta(name),actions(ic("file-stars","star","Bookmark line"),ic("changes","changes","View changes")))}${content}</div></div>`,
    bottom||footer(tag("branch","main · Read only","muted"),act("context","Attach selection","plus"))),{rail:"files",wide:true});
}
const readme = `<h1>Tasks API</h1><p>A small Hono service for managing an ordered list of tasks.</p>
  <h2>List tasks</h2><p><mark>Returns every task in insertion order.</mark> Each task includes its ID, title and completion state.</p>
  <pre>GET /tasks</pre><h2>Running tests</h2><p>Run <code>npm test</code> to exercise the routes against an in-memory store.</p>`;
const dataTable = `<table><thead><tr><th>ID</th><th>Task</th><th>Minutes</th><th>State</th></tr></thead><tbody>
  <tr><td>a</td><td>Seed fixtures</td><td>12</td><td>Done</td></tr><tr><td>b</td><td>Review route</td><td>24</td><td>Open</td></tr>
  <tr><td>c</td><td>Write tests</td><td>18</td><td>Open</td></tr></tbody></table>`;
const excerpt=()=>stack(strip(fileLabel("src/app.js","src/app.js · 10–14"),ic("files","expand","View source")),codeLines(jsSource.slice(2,7),10,10,14));
const attachPanel=()=>dock("Attach project",searchBox("","Find a folder")+folderList()+act("empty","Choose local folder","folder")+
  notice("lock","Your draft stays here","Switching folders removes excerpts from the previous project."),
  footer(act("plain","Detach"),cta("chat","Attach hono-crud")),"plain");
group("Projects and files","folder",[
  ["projects","Projects","Identify the folder and branch before switching projects.",()=>pageView("projects","Workspace",
    titleBlock("Projects","Local folders on this device")+searchBox("","Filter by name or path")+folderList()+
    stack(sectionTitle("Recently opened"),listOf(item("session",modelMark("ChatGPT"),"Limit task results","hono-crud · 2 minutes ago"),item("worktrees","branch","hono-crud-12","Separate checkout · 5 minutes ago"))),
    {project:"",tools:actions(ic("organize","gear","Organize projects"),cta("attach","Add project","plus"))})],
  ["organize","Organize projects","Pin, group or hide a project without touching its files.",()=>pageView("organize","Manage projects",
    stack(sectionTitle("Pinned"),listOf(item("project",projectMark(),"hono-crud","~/code/hono-crud",glyph("pin"),"chosen")))+
    stack(sectionTitle("Studio",tag("clock","1 running","accent")),listOf(item("project",projectMark("O"),"orbit-web","~/work/orbit-web"),item("project",projectMark("R"),"relay","~/code/relay")))+
    stack(sectionTitle("Hidden projects"),item("projects","folder","sandbox","~/code/sandbox",by("accent","Restore"))),
    {rail:"projects",project:"",side:dock("Project preferences",field("Display name","hono-crud","~/code/hono-crud")+
    choice("Group",["None","Studio","New group…"])+choice("Colour",["Blue","Green","Amber"])+tick("Pin above recent projects")+
    listOf(item("projects","eye","Hide from sidebar","Keep tasks and bookmarks"),item("forget","close","Forget project","Remove local shortcut and preferences")),
    footer(act("projects","Cancel"),cta("projects","Save changes")),"projects")})],
  ["forget","Forget a project","Explain the effect on bookmarks and saved work before removing a shortcut.",()=>pageView("forget","Projects",
    titleBlock("Forget hono-crud?","~/code/hono-crud")+notice("folder","The folder stays on disk","This removes the local shortcut, project preferences and file bookmarks. Conversations, branches, worktrees and tasks stay in place.","warn")+
    actions(act("organize","Keep project"),act("projects","Forget project","","danger")),{rail:"projects",project:"",cls:"reading"})],
  ["attach","Attach or switch folder","Keep the draft while changing context for the next turn.",()=>chatPage("attach",jvm(),{project:false,name:"How the JVM works",draft:"How are requests handled here?",side:attachPanel()})],
  ["empty","Empty folder","Allow an immediate question or brief and explain the Git prerequisite.",()=>chatPage("empty",
    stack(titleBlock("Start in sandbox","~/code/sandbox · No files yet"),notice("folder","You can start here","Ask for a scaffold or save a brief. Delegating to a separate checkout needs a Git repository with a first commit."),
      actions(act("sandbox-brief","Draft a task","brief"),act("attach","Change folder","folder"))),
    {name:"New chat",session:-1,folder:"sandbox",send:"sandbox-send",draft:"Create a Hono backend that demonstrates CRUD.",tools:tag("folder","sandbox")})],
  ["sandbox-send","Send in an empty folder","Acknowledge the scaffold request with the selected folder and Stop visible.",()=>chatPage("sandbox-send",
    me("Create a Hono backend that demonstrates CRUD.")+stack(strip(tag("clock","Preparing project · sandbox","accent"),meta("Local · Waiting to send")),
    notice("folder","Checking the empty folder","No existing files are required to start this request.")),
    {name:"Hono backend",session:-1,folder:"sandbox",busy:true,stop:"empty",placeholder:"Preparing your request…",tools:tag("folder","sandbox")})],
  ["sandbox-brief","Brief without Git","Save a useful brief even when a separate checkout is unavailable.",()=>pageView("sandbox-brief","New task",
    field("Goal","Create a Hono backend that demonstrates CRUD.","",true)+field("Check","Create a task and read it back.")+
    notice("branch","Delegation needs an initial commit","This folder has no Git repository. Save the brief now or keep working in the conversation.","warn"),
    {project:"sandbox",rail:"board",cls:"reading",bottom:footer(act("empty","Cancel"),cta("empty","Save brief","check"))})],
  ["project","Project overview","Return to active work, local files and the review room.",()=>pageView("project","Overview",projectTabs("project")+
    strip(titleBlock("hono-crud","~/code/hono-crud"),act("worktrees","main","branch"))+
    stack(sectionTitle("Needs your attention",to("inbox","Review inbox →","accent")),listOf(item("integrate","changes","Limit task results","#12 · 3 checks passed · 1 open finding",totals()),item("question","chat","Define the empty response","Built-in agent · Waiting for your answer")))+
    `<div class="columns">${stack(sectionTitle("Development"),listOf(item("files","folder","Browse files","src · README.md"),item("log","clock","Git history","61ad804 · main"),item("instructions","brief","Instructions","Used in project chats")))}
    ${stack(sectionTitle("Team"),listOf(item("room","people","Project room","Maya · Reviewer"),item("sessions","terminal","Sessions","2 active"),item("queue","list","Build queue","1 dependency")))}</div>`,
    {rail:"projects",tools:actions(act("launcher","Start agent","terminal"),cta("chat","New chat","plus"))})],
  ["files","File explorer","Preview source and select an exact range to attach.",()=>editor("files",codeLines(jsSource,8,10,14),"hono-crud-12 / src / app.js",
    footer(tag("branch","hono-crud-12 · f31b20d","muted"),cta("context","Attach lines 10–14","plus")))],
  ["quick","Quick open","Jump to a file or line with the keyboard.",()=>pageView("quick","Quick open",
    searchBox("app:17","Search filenames or enter path:line")+stack(sectionTitle("Matching files",meta("2 results")),
    listOf(item("files",fileIcons.icon("app.js"),"app.js","src · Line 17",meta("Enter"),"chosen"),item("tests",fileIcons.icon("app.test.js"),"app.test.js","src")))+
    stack(sectionTitle("Preview",meta("src/app.js")),codeLines(jsSource.slice(6,14),14,17,17)),
    {rail:"files",cls:"reading",tools:act("code-search","Search contents","search")})],
  ["code-search","Search project contents","Inspect matches in context before opening a file.",()=>pageView("code-search","Search project",
    searchBox("limit","Search files")+actions(act("code-search","Match case","check"),act("code-search","Whole word","filter"))+
    stack(sectionTitle(fileLabel("src/app.js"),meta("3 matches")),codeLines(jsSource.slice(3,10),11,12,12),act("files","Open at line 12","code"))+
    stack(sectionTitle(fileLabel("src/app.test.js"),meta("2 matches")),listOf(item("tests","code","returns the first two tasks in order","Line 29 · GET /tasks?limit=2"),
      item("tests","code","rejects a zero limit","Line 37 · GET /tasks?limit=0"))),{rail:"files",tools:act("quick","Quick open","search")})],
  ["file-stars","File bookmarks","Name a line and return to it within the right checkout.",()=>pageView("file-stars","File bookmarks",
    field("Name this line","Reject invalid limits","hono-crud-12 · src/app.js:17")+actions(cta("files","Save bookmark","star"))+
    stack(sectionTitle("Saved lines"),listOf(item("files",fileIcons.icon("app.js"),"List handler","src/app.js:10",glyph("star")),item("tests",fileIcons.icon("app.test.js"),"Default order test","src/app.test.js:22",glyph("star")))),{rail:"files",cls:"reading"})],
  ["markdown","Markdown and annotations","Link feedback to the selected passage of a plan or document.",()=>editor("markdown",
    paper(readme+panel(stack(fileLabel("README.md","README.md · Line 6"),field("Annotation","Document the optional limit and the 400 response."),actions(cta("chat","Add to draft","plus")))),"reading"),"README.md · Preview")],
  ["data","Table preview","Scan a CSV as rows and columns or return to the source.",()=>editor("data",paper(
    strip(sectionTitle(fileLabel("tasks.csv")),meta("3 rows · 4 columns"))+dataTable+actions(act("chart","View chart","changes"),act("files","Source","code"))),"tasks.csv · Table")],
  ["chart","Chart from a table","Compare a numeric column and keep the original values visible.",()=>pageView("chart","Reply data",
    strip(titleBlock("Time per task"),fileLabel("tasks.csv"))+choice("Column",["Minutes"])+panel(`<div class="chart">
    <div>Seed fixtures<meter min="0" max="24" value="12"></meter>12</div><div>Review route<meter min="0" max="24" value="24"></meter>24</div><div>Write tests<meter min="0" max="24" value="18"></meter>18</div></div>`)+dataTable,{rail:"files",tools:act("data","View table","grid")})],
  ["context","Next-turn context","Review the exact attachment, instructions and target folder.",()=>chatPage("context",requestView(),{folder:"hono-crud-12",draft:"Check how this guard handles zero.",side:dock("Project context",
    strip(tag("folder","hono-crud-12"),act("attach","Switch"))+item("instructions","brief","Project instructions","Included",glyph("next"))+
    excerpt()+actions(act("files","Remove excerpt","close"),act("blocked","Recheck file","retry"))+meta("Detaching ends future file access. Earlier messages stay in this chat."),
    footer(act("plain","Detach"),cta("chat","Keep selection","check")),"chat")})],
  ["instructions","Project instructions","Separate reusable project guidance from a one-off request.",()=>pageView("instructions","Instructions",
    titleBlock("Project instructions","hono-crud · Sent with project requests when enabled.")+tick("Include project instructions")+
    field("Guidance","Keep the JSON response shape stable. Use Node’s test runner. Avoid new dependencies unless the owner approves.","Saved with this project.",true)+
    item("context","eye","Preview next request","One excerpt and these instructions"),{bottom:footer(act("project","Cancel"),cta("context","Save instructions")),cls:"reading"})],
  ["attachments","File and image attachments","Check the contents and destination before adding an attachment.",()=>chatPage("attachments",requestView(),{side:dock("Attachments",
    listOf(item("attachments",fileIcons.icon("request.txt"),"request.txt","UTF-8 · 89 bytes",glyph("check"),"chosen"),item("image",fileIcons.icon("list-layout.svg"),"list-layout.svg","Image preview"))+sectionTitle("Text preview")+panel("<p>Keep the response order stable. Reject a limit of zero and return a short JSON error.</p>")+meta("Review this text for private details before sending."),
    footer(meta("Inserts unsent text"),cta("chat","Insert as text","plus")),"chat")})],
  ["image","Image preview","Inspect a selected design attachment before including it.",()=>chatPage("image",requestView(),{side:dock("Image preview",titleBlock(fileLabel("list-layout.svg"),"Mock task list · 960 × 540")+
    `<div class="illustration"><svg viewBox="0 0 320 180" aria-label="Wireframe with a narrow toolbar and three task rows" role="img">
    <rect x="30" y="16" width="260" height="148" rx="8"/><path d="M30 46h260M46 31h54m144 0h26M88 70h138m-138 32h90m-90 32h120"/><circle cx="60" cy="70" r="7"/><circle cx="60" cy="102" r="7"/><circle cx="60" cy="134" r="7"/></svg></div>`+
    notice("eye","Visible to ChatGPT","Check the image for private details before sending."),footer(act("attachments","Back"),cta("chat","Attach image","plus")),"chat")})]
]);
