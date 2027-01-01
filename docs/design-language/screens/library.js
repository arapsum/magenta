function library(id,body,tools="") {
  return pageView(id,"Library",tabs(id,[["search","Search","search"],["history","Archived","archive"],["bookmarks","Bookmarks","star"],["notes","Notes","edit"],["prompts","Prompts","book"]])+body,
    {project:"",rail:id==="notes"?"notes":"search",tools});
}
const librarySearch = () => stack(searchBox("limit","Chats, tasks, notes or commands"),
  actions(act("search","hono-crud","folder"),act("history","Archived","archive"),act("bookmarks","Bookmarked","star"),act("search","Save search","pin")),
  sectionTitle("Best matches",meta("3 results")),
  listOf(item("session",modelMark("ChatGPT"),"Limit task results","ChatGPT · hono-crud",meta("2m"),"chosen"),
    item("brief","brief","#12 · Limit task results","Task · hono-crud",meta("Today")),
    item("notes","edit","Query parameters","Note · limit must be positive",meta("Yesterday"))),
  sectionTitle("Saved searches"),listOf(item("search","pin","API decisions","hono-crud · Bookmarked"),item("history","pin","Previous releases","Archived · Last month")));
const promptDraft="Review the {{route}} handler for {{risk}}. Suggest one regression test.";
const promptText="Review the GET /tasks handler for invalid limits. Suggest one regression test.";
function promptsBody() {
  return stack(searchBox("","Find a prompt by name or text"),sectionTitle("Project",meta("hono-crud")),
    listOf(item("fill","code","Review a route","route · risk",meta("2 variables"),"chosen"),
      item("fill","passed","Check response order","route",meta("1 variable"))),
    sectionTitle("Personal"),listOf(item("edit-prompt","book","Explain a test failure","language · output"),
      item("edit-prompt","book","Write release notes","changes")));
}
const fillPanel = () => dock("Review a route",field("Route","GET /tasks")+field("Risk","invalid limits")+
  stack(sectionTitle("Insertion preview",ic("edit-prompt","edit","Edit template")),panel("<p>"+promptText+"</p>"),
    meta("Insert this text into your current draft. You can edit it before sending.")),
  footer(act("once","Run once","play"),cta("inserted","Insert in draft","arrow")),"prompts");
group("Library","book",[
  ["search","Workspace search","Search across chats, tasks and notes or reuse a saved filter.",()=>library("search",librarySearch(),act("commands","Commands","keyboard"))],
  ["commands","Action palette","Jump to a command with its project and shortcut visible.",()=>pageView("commands","Commands",
    searchBox("","Type a command")+stack(sectionTitle("Recently used"),listOf(item("quick","search","Quick open","hono-crud",meta("Ctrl P"),"chosen"),
    item("launcher","terminal","Start coding agent","hono-crud"),item("brief","plus","Create task","hono-crud")))+
    stack(sectionTitle("Workspace"),listOf(item("inbox","inbox","Review inbox","",meta("F8")),item("tabs","list","Switch tab","",meta("Ctrl Tab")),item("settings","gear","Configuration"))),{rail:"search",cls:"reading"})],
  ["history","Archived chats","Restore a conversation or manage its saved copy.",()=>library("history",stack(
    searchBox("","Search archive"),sectionTitle("December",meta("3 conversations")),
    listOf(item("export",modelMark("DeepSeek"),"Queue retry policy","relay · 12 messages",meta("22 Dec")),item("export",modelMark("ChatGPT"),"API naming decisions","hono-crud · 8 messages",meta("18 Dec")),item("export",modelMark("Claude"),"Login redirect","orbit-web · 4 messages",meta("6 Dec"))),
    actions(act("plain","Restore chat","retry"),act("export","Export","share"),act("delete","Delete","","danger"))))],
  ["export","Export a conversation","Review the included material before making a local copy.",()=>pageView("export","Export chat",
    titleBlock("How the JVM works","ChatGPT · 4 messages · No project")+choice("Format",["Markdown","JSON"])+
    stack(tick("Include timestamps"),tick("Include reply details",false),notice("lock","Check the export before sharing","A saved copy can contain private questions and provider responses."))+
    stack(sectionTitle("Preview",fileLabel("jvm.md")),panel(stack("<h3>How the JVM works</h3>","<p>The JVM runs Java bytecode. It loads your classes, verifies the instructions, then starts executing them.</p>"))),
    {project:"",bottom:footer(act("delete","Delete chat","","danger"),cta("plain","Save a copy","share")),cls:"reading"})],
  ["delete","Delete saved chat","Explain what remains before removing the conversation.",()=>chatPage("delete",jvm(),{project:false,name:"How the JVM works",side:dock("Delete chat",titleBlock("Delete “How the JVM works”?","All four saved messages will be removed from this device.")+
    notice("archive","Keep a copy instead","Archive hides this chat from the sidebar. You can restore it later.")+
    "<p>Saved notes and project files stay in place. This cannot remove a provider’s copy.</p>"+act("history","Archive chat","archive"),
    footer(act("plain","Cancel"),act("new","Delete permanently","","danger")),"plain")})],
  ["bookmarks","Bookmarked messages","Return directly to a saved answer and its surrounding discussion.",()=>library("bookmarks",stack(
    searchBox("","Search bookmarked messages"),sectionTitle("hono-crud"),
    listOf(item("session","star","The first run let zero through. I fixed the guard and added a regression test.","Limit task results · ChatGPT · Today"),item("side","star","JavaScript Map iterates in insertion order.","API conventions · Claude · Yesterday")),
    sectionTitle("Personal"),item("plain","star","The JVM runs Java bytecode.","How the JVM works · ChatGPT · Tuesday")))],
  ["notes","Working notes","Edit a private note beside its source reply.",()=>chatPage("notes",readyReply(),{side:dock("Working notes",
    strip(tag("lock","Private · hono-crud"),act("revisions","History","clock"))+field("Note title","Query parameters")+
    field("Note","Limit must be positive. Keep insertion order when no parameter is supplied. Add an example to the README.","Revision 3 · Saved locally",true)+
    stack(sectionTitle("Linked reply"),item("session",modelMark("ChatGPT"),"Limit task results","The first run let zero through…")),
    footer(act("revisions","All revisions"),cta("session","Save note","check")))})],
  ["revisions","Note history","Compare a prior saved note with the latest revision.",()=>pageView("revisions","Query parameters",
    titleBlock("Revision history","Private note · Linked to Limit task results")+
    listOf(item("notes","edit","Revision 3","Today · 10:43",meta("Current")),item("notes","clock","Revision 2","Yesterday · 16:22",meta("Selected"),"chosen"),item("notes","clock","Revision 1","Yesterday · 14:07"))+
    stack(sectionTitle("Revision 2"),panel("<p>Limit must be positive. Keep insertion order when no parameter is supplied.</p>"),actions(act("notes","Restore as new revision","retry"),act("session","Open source","chat"))),{rail:"notes"})],
  ["prompts","Prompt library","Browse reusable personal and project templates.",()=>library("prompts",promptsBody(),actions(ic("transfer","share","Transfer prompts"),act("edit-prompt","New prompt","plus")))],
  ["edit-prompt","Template editor","Name a template and review the variables found in its text.",()=>pageView("edit-prompt","Edit prompt",
    titleBlock("Review a route","Project template · hono-crud")+field("Name","Review a route")+field("Template",promptDraft,"Wrap each variable name in double braces.",true)+
    stack(sectionTitle("Detected variables"),listOf(item("","code","route","Required"),item("","code","risk","Required"))),
    {bottom:footer(act("prompts","Cancel"),cta("fill","Save and preview","check")),cls:"reading"})],
  ["fill","Fill variables","Read the final text before inserting a prompt.",()=>pageView("fill","Prompt library",promptsBody(),{side:fillPanel()})],
  ["inserted","Unsent insertion","Review the expanded prompt in the composer before sending.",()=>chatPage("inserted",requestView(),{draft:promptText})],
  ["once","Run once","Confirm the one-time request and its destination separately.",()=>chatPage("once",requestView(),{side:dock("Run once",titleBlock("Review a route","Fresh conversation · About 22 input tokens")+
    speakerLine("ChatGPT","ChatGPT","GPT-6.3 · High")+panel("<p>"+promptText+"</p>")+choice("Access",["Chat only · No tools","Project review · Read-only · hono-crud"])+notice("lock","Chat only","This request starts a separate chat without attachments or tools. Your existing draft stays here."),
    footer(act("fill","Back"),cta("inbox","Run once","play")),"fill")})],
  ["transfer","Transfer templates","Inspect duplicate names and choose what to import.",()=>pageView("transfer","Prompt library",titleBlock("Import templates",fileLabel("team-prompts.json","team-prompts.json · 2 templates"))+
    choice("Destination",["Personal library","hono-crud"])+listOf(item("",tick(""),"Review a route","New template · 2 variables",tag("passed","Ready","positive")),
    item("",tick("",false),"Write release notes","Already in your library",tag("pause","Skipped","caution")))+
    notice("lock","Only templates will be imported","Review the text before inserting a shared prompt."),{bottom:footer(act("prompts","Export library","share"),cta("prompts","Import 1 template")),cls:"reading"})]
]);
