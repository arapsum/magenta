const preferences=[
  ["settings","Setup and readiness","passed"],["providers","Providers","chat"],["catalog","Models","agent"],
  ["agents","Coding agents","terminal"],["prompts","Prompts","book"],["appearance","Appearance","sun"],
  ["keys","Keyboard","keyboard"],["diagnostics","Diagnostics","list"]
];
function config(id,title,body,tools="",bottom="") {
  const menu=preferences.map(([route,label,symbol])=>to(route,glyph(symbol)+label,route===id?"current":"")).join("");
  return `<div class="config"><div class="settings-menu">${bar(actions(mark(),"<b>Configuration</b>"))}
    <nav>${menu}</nav>${act("session","Back to workspace","back","quiet")}</div>
    ${pane(bar(crumb(title,""),actions(to("settings",glyph("gear"),"icon small-settings","Configuration"),tools,ic("session","close","Back to workspace"))),
      paper(body),bottom)}</div>`;
}
function welcome(body) {
  return `<div class="welcome">${bar(actions(mark(),"<b>Magenta</b>"),act("settings","Configuration","gear","quiet"))}
    <div class="scroll">${paper(body,"reading")}</div>${footer(tag("lock","On this device","muted"),act("new","Explore workspace","arrow","quiet"))}</div>`;
}
const accountRow=()=>item("disconnect",modelMark("ChatGPT"),"ChatGPT","Simon · Browser sign-in",tag("passed","Connected","positive"));
const readyPanel=()=>stack(sectionTitle("Chat",tag("passed","Ready","positive")),listOf(accountRow(),
    item("catalog","agent","GPT-6.3","High effort · Chat and images"),item("providers","lock","Account storage","System keyring · Available")));
const setupIntro=()=>`<div class="welcome-intro">${mark()}${titleBlock("Welcome to Magenta","Start a conversation, open a local project or bring your own coding agent.")}</div>`;
const providerList=()=>listOf(item("providers",modelMark("ChatGPT"),"ChatGPT","OpenAI · Browser sign-in",tag("passed","Active","positive"),"chosen"),
  item("switch",modelMark("Claude"),"Claude","Anthropic · API key",meta("Preview")),item("local","terminal","Ollama","Local server · Text only",meta("Preview")));
const providerDetail=(name,desc,body)=>config("providers","Providers",titleBlock("Chat providers","Manage where new messages go.")+providerList()+stack(sectionTitle(name),meta(desc),body));
const signIn=()=>stack(sectionTitle("Connect ChatGPT"),notice("lock","Continue in your browser","Return here after authorizing Magenta. Never paste a password or code into a conversation."),
  actions(cta("waiting","Open browser","arrow"),act("providers","Other providers")));
group("Setup and settings","gear",[
  ["welcome","First launch","Start with chat, a local folder or a CLI without signing in first.",()=>welcome(setupIntro()+
    listOf(item("connect",modelMark("ChatGPT"),"Connect ChatGPT","Sign in with your browser to start chatting."),
      item("attach","folder","Open a project","Explore files and plan your first task."),
      item("launcher","terminal","Start a coding agent","Use a CLI already installed on this computer."))+
    actions(act("providers","Choose another provider","gear","quiet")))],
  ["connect","Connect ChatGPT","Prepare browser sign-in without collecting credentials in Magenta.",()=>welcome(setupIntro()+signIn())],
  ["waiting","Waiting for authorization","Keep the browser step, time limit and cancel action visible.",()=>welcome(
    titleBlock("Finish signing in","Complete authorization in the newest browser tab.")+
    panel(stack(strip(tag("clock","Waiting for browser","accent"),meta("4m 32s remaining")),meta("This request expires in five minutes.")))+
    actions(act("welcome","Cancel"),act("auth-error","Trouble signing in?","lock"),act("settings","Check connection","retry")))],
  ["auth-error","Sign-in recovery","Separate an expired browser session from a locked system keyring.",()=>welcome(
    titleBlock("Chat setup needs attention")+notice("clock","Sign-in expired","Start a fresh request. The previous browser tab can no longer connect your account.","warn")+
    actions(cta("waiting","Start again","retry"))+stack(sectionTitle("Device storage"),item("settings","lock","Keyring locked","Unlock it on this device, then retry.",by("accent","Retry keyring"))))],
  ["settings","Setup and readiness","Check chat readiness separately from file access and worker support.",()=>config("settings","Setup and readiness",
    titleBlock("Your workspace","Simon · This device")+readyPanel()+stack(sectionTitle("Project tools",meta("hono-crud")),
      listOf(item("attach","folder","Project folder","~/code/hono-crud",tag("passed","Readable","positive")),
      item("delegate","lock","Managed worker","Isolated test runner",tag("passed","Available","positive")),
      item("agents","terminal","Direct coding agents","Use their own accounts",meta("3 profiles")))),
    act("diagnostics","Diagnostics","list"))],
  ["providers","Chat providers","Identify the active provider and its capabilities.",()=>providerDetail("ChatGPT","Connected as Simon",stack(
    listOf(item("catalog","agent","GPT-6.3 · High","Chat, image input and project tools")),actions(act("disconnect","Disconnect"),act("connect","Reconnect","retry"))))],
  ["switch","Provider change pending","Show the current destination while a restart is pending.",()=>providerDetail("Claude","API key available at launch · Preview",
    stack(notice("retry","Restart to use Claude","ChatGPT remains active until the next launch. Failed requests stay with the original provider.","warn"),
    meta("Messages and supported images will go to Anthropic. API usage may incur charges."),actions(act("providers","Keep ChatGPT"),act("catalog","Review models","agent"))))],
  ["local","Local provider unavailable","Explain why local-only mode must be confirmed before a request.",()=>providerDetail("Ollama","127.0.0.1:11434 · Preview",
    stack(notice("lock","Local-only mode unconfirmed","Disable the server’s cloud features before connecting. No message was sent.","warn"),
    listOf(item("","terminal","Server setting","OLLAMA_NO_CLOUD=1")),actions(act("local","Check again","retry"),act("providers","Keep ChatGPT"))))],
  ["disconnect","Disconnect account","Clarify which histories and independent CLI accounts remain.",()=>config("providers","Disconnect",titleBlock("Disconnect ChatGPT?","Simon · This device")+
    notice("lock","Future requests will need sign-in","Your saved conversations, projects and notes stay here. Independent coding agents keep their own sign-in.")+
    actions(act("providers","Keep connected"),act("connect","Disconnect","","danger")))],
  ["catalog","Model defaults","Review supported inputs and the effort used for new conversations.",()=>config("catalog","Models",
    titleBlock("Models","ChatGPT · Default for new conversations")+searchBox("","Filter available models")+
    listOf(item("models",modelMark("ChatGPT"),"GPT-6.3","Text, images and project tools",tag("passed","Default","positive"),"chosen"),
      item("models",modelMark("ChatGPT"),"GPT-6.1","Text and images"))+
    choice("Default effort",["Low","Medium","High","Extra high"],2)+meta("Existing conversations keep their saved identity."),
    act("catalog","Refresh","retry"),footer(meta("Saved on this device"),cta("new","New chat","plus")))],
  ["agents","Agent profiles","Inspect installed programs and their connection method before launch.",()=>config("agents","Coding agents",
    titleBlock("Coding agents","Discovery checks paths without starting the programs.")+searchBox("","Search agents, paths and connections")+agentsList()+
    stack(sectionTitle("Codex · Native"),listOf(item("trust","terminal","/usr/local/bin/codex","app-server · Uses the CLI’s account")),
      actions(act("profile","Add profile","plus"),cta("launcher","Open launcher","arrow"))),act("agents","Rescan","retry"))],
  ["profile","Add agent profile","Review absolute paths and arguments without launching the program.",()=>config("agents","Add profile",
    titleBlock("New coding agent","Available to this device after saving.")+field("Profile name","Oh My Pi · Local")+
    choice("Connection",["ACP over stdio","Interactive terminal"])+field("Executable","/home/simon/.local/bin/omp","Choose a trusted program by absolute path.")+
    field("Arguments","acp\n--approval-mode\nalways-ask","One argument per line. Do not put secrets here.",true)+
    notice("lock","Launch requires review","Saving this profile does not run the program or authorize a project."),"",footer(act("agents","Cancel"),cta("agents","Save profile","check")))],
  ["appearance","Appearance","Preview theme, density and motion preferences.",()=>config("appearance","Appearance",titleBlock("Appearance","Preferences for this device")+
    choice("Colour scheme",["System","Light","Dark"])+
    stack(sectionTitle("Preview"),panel(stack(speakerLine("ChatGPT","ChatGPT","GPT-6.3"),"<p>The three checks passed. You can review the change now.</p>",actions(act("changes","View diff","changes"),cta("session","Open task","arrow")))))+
    choice("Interface density",["Comfortable","Compact"])+tick("Reduce motion",false)+meta("System reduced-motion preferences are respected."))],
  ["keys","Keyboard reference","Discover navigation, project and terminal shortcuts in one place.",()=>config("keys","Keyboard",
    titleBlock("Keyboard shortcuts")+searchBox("","Find an action")+stack(sectionTitle("Workspace"),listOf(
      ...[["commands","Action palette","F1"],["search","Find a conversation","Ctrl K"],["tabs","Next tab","Ctrl Tab"],["inbox","Next decision","F8"],["quick","Quick open","Ctrl P"]].map(([id,name,key])=>item(id,"keyboard",name,"",meta(key)))))+
    stack(sectionTitle("Live terminal"),listOf(item("cli-chat","terminal","Switch Chat and Terminal","",meta("Alt G")),item("sessions","terminal","Hide terminal","",meta("Shift Esc")))))],
  ["diagnostics","Diagnostics and save recovery","Retry an unsaved preference while keeping private inputs out of the report.",()=>config("diagnostics","Diagnostics",
    titleBlock("Diagnostics","Local preview · No automatic upload")+
    notice("error","Appearance couldn’t be saved","Your provider change is saved. Retry only the pending preference.","bad")+
    actions(act("appearance","Retry save","retry"))+
    stack(sectionTitle("Diagnostic summary"),listOf(item("","passed","Desktop","Linux · Wayland"),item("","clock","Last provider request","Connection interrupted · 14s"),item("","lock","Excluded","Message contents, paths, credentials and file data")),
    meta("Inspect the summary before sending it to anyone."),actions(act("diagnostics","Copy summary","copy"))))]
]);
