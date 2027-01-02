// Run with Node. Render every fixed sample and check its destinations without a browser.
const assert = require("node:assert/strict");
const {readFileSync,existsSync} = require("node:fs");
const {join} = require("node:path");
const {createContext,runInContext} = require("node:vm");
const base = join(__dirname,"..");
const read = file => readFileSync(join(base,file),"utf8");
const page = read("screens.html");
const brand = page.match(/<svg .*?class="monogram".*?<\/svg>/)[0];
const noop = ()=>{};
const document = {
  documentElement:{dataset:{},dispatchEvent:noop},
  body:{append:noop},createElement:()=>({setAttribute:noop}),addEventListener:noop,
  querySelectorAll:()=>[],querySelector:selector=>{
    assert.equal(selector,".monogram");
    return {outerHTML:brand};
  }
};
const context=createContext({document,window:{addEventListener:noop},location:{search:""},
  getComputedStyle:noop,URLSearchParams,Event});
const scripts = [...page.matchAll(/<script defer src="([^"]+)"/g)].map(m=>m[1]);
const viewer=read(scripts.pop());
for (const file of scripts) runInContext(read(file),context,{filename:file});
const scenes=runInContext("screens",context);
const variants=runInContext("variants",context);
const tour=JSON.parse(viewer.match(/const walkthrough = (\[.*?\]);/)[1]);
assert.equal(tour.length,new Set(tour).size);
for (const id of tour) assert(scenes.has(id),"Missing walkthrough step "+id);

const destinations=new Set();
for (const id of [...scenes.keys(),...variants.keys()]) {
  assert.match(id,/^[a-z-]+(?:\/(?:[a-z-]+|[1-9]\d*))*$/);
  const scene=scenes.get(id.split("/")[0]);
  const html=(variants.get(id)||scene.view)();
  const privateChat="Private chat · #12 · Limit task results";
  const docked=id==="docked" || id.endsWith("/docked");
  assert.equal(html.includes(privateChat),docked,id+" private conversation scope");
  if(docked) assert(html.includes(privateChat+'</span><textarea'),id+" must label the draft outside the placeholder");
  if(docked || scene.id==="session") {
    assert(html.includes("<b>Built-in agent</b><small>ChatGPT · #12</small>"),id+" recorded author");
    assert(html.includes('<span class="model-name"><span class="muted">ChatGPT</span> 6.3 Astra</span>'),id+" next provider and model");
  }
  assert(!html.includes("[object Object]") && !html.includes('d="undefined"'),id);
  assert(!html.includes("<header class=\"bar\"><footer"),"Decision in header on "+id);
  assert(!/<(?:script|iframe|form)\b|https?:\/\//.test(html),id+" must be offline");
  assert(scene.label && scene.description && /class="(?:pane |welcome")/.test(html),id);
  for (const [,target] of html.matchAll(/href="([^"]+)"/g)) {
    const route=target.slice(1);
    assert(target.startsWith("#") && (scenes.has(route)||variants.has(route)),id+" → "+target);
    destinations.add(route.split("/")[0]);
  }
  for (const [,src] of html.matchAll(/src="([^"]+)"/g)) {
    assert(existsSync(join(base,src)),id+" missing asset "+src);
  }
}
assert.deepEqual([...scenes.keys()].filter(id=>!destinations.has(id)),[]);
const guide = read("screens/README.md");
for (const [,id] of guide.matchAll(/screens\.html(?:\?[\w=&-]+)?#([a-z-]+)/g)) {
  assert(id==="print" || scenes.has(id),"Broken screen map link "+id);
}
for (const [,start,end,name] of guide.matchAll(/^\| (\d+)–(\d+) \| ([^|]+) \|/gm)) {
  const pages = [...scenes.values()].filter(s=>s.group===name).map(s=>s.number);
  assert.equal(pages[0],start,name);
  assert.equal(pages.at(-1),end,name);
}
const screen=id=>(variants.get(id)||scenes.get(id).view)();
assert.match(screen("docked"),/<button [^>]*data-close-board [^>]*aria-label="Close board"/,
  "Close board must act on the existing conversation");
assert.match(screen("session"),/aria-label="Close panel"/,"The standalone task keeps its inspector");
const cardRoutes=new Map();
for(const id of ["board","docked","task-list"]) {
  const lane=screen(id).split("</section>").find(section=>section.includes("<b>Brief approved</b>"));
  assert(lane,id+" must distinguish brief approval from integration");
  for(const status of ["1 open finding","1 of 2 integrated","Integrated"]) {
    assert(lane.includes(status),id+" lost delivery status "+status);
  }
  const cards=[...screen(id).matchAll(/href="#([^"]+)" class="ticket[^"]*"[^>]*><small>#(\d+)<\/small>.*?<b>(.*?)<\/b>.*?class="status[^"]*">.*?<\/svg>([^<]+)/gs)];
  assert.deepEqual(cards.map(([,route,number])=>number),["16","15","14","13","11","12","10","9"]);
  for(const [index,[card,route,number,title,status]] of cards.entries()) {
    assert.equal(card.includes('aria-current="true"'),number==="12",route+" current task");
    const stage=["brief","brief","plan","plan","delegate","session","queue","done"][index];
    assert.equal(route,stage+"/"+number+"/"+id);
    const panel=screen(route).split('class="pane ').at(-1).split('</section>')[0];
    for(const text of ["#"+number,title,status,'href="#'+id+'" class="btn board-return"']) {
      assert(panel.includes(text),route+" lost "+text);
    }
    const header=panel.split("</header>")[0];
    assert.equal(header.match(/Read-only/g)?.length||0,number==="12"?0:1,route+" inspection label");
    if(number!=="12") assert(!panel.includes("#12") && !panel.includes("Limit task results"),route);
    if(id==="docked") assert(screen(route).includes("ChatGPT · #12"),route+" lost the adjacent session");
    cardRoutes.set(route,number);
  }
}
for(const id of ["brief","plan","delegate","queue","done","session"]) {
  assert(!screen(id).includes("inspection-title"),id+" should keep its standalone header");
}
for(const [agent,name,path,transport,args] of [
  ["codex","Codex","/usr/local/bin/codex","App Server","app-server"],
  ["omp","Oh My Pi","/home/simon/.local/bin/omp","ACP","acp --approval-mode always-ask"]
]) {
  for(const [folder,cwd] of [["checkout","code/hono-crud-12"],["main","code/hono-crud"],["orbit","work/orbit-web"]]) {
    const suffix=agent==="codex" && folder==="checkout"?"":"/"+agent+"/"+folder;
    const launch=screen("launcher"+suffix);
    const confirm=screen("trust"+suffix).split('class="pane dock"')[1];
    for(const label of [name,"Native · "+transport,path,args,"/home/simon/"+cwd,'href="#launcher'+suffix+'"']) {
      assert(confirm.includes(label),agent+" launch review missing "+label);
    }
    assert(launch.includes('href="#trust'+suffix+'"') && launch.includes("Review "+name));
    assert.equal(confirm.includes('href="#native"'),!suffix);
  }
}
assert(screen("agents").includes('href="#trust/omp/checkout"'));
assert.match(screen("moved"),/Current main<\/b><small>2b40c1d[\s\S]*href="#delegate\/current"/);
assert.match(screen("delegate"),/main · 61ad804/);
const fresh=screen("delegate/current");
assert.match(fresh,/main · 2b40c1d[\s\S]*All 3 checks must run again/);
const freshPanel=fresh.split('class="pane dock"')[1];
assert.match(freshPanel,/<details[\s\S]*Brief 2[\s\S]*GET \/tasks\?limit=0[\s\S]*400[\s\S]*<\/details>/);
assert(!freshPanel.includes('href="#saved"'),"Inspecting the brief must retain the new base");
assert.doesNotMatch(fresh,/61ad804|href="#(?:active|checks|worktrees)"/);
assert.match(screen("finding"),/href="#integrate"/);
assert.match(screen("integrate"),/href="#integrate\/request"[^>]*>Request changes/);
const request=screen("integrate/request").split('class="pane dock"')[1];
for(const detail of ["#12 · Brief 2","Built-in agent","src/app.js:17","f31b20d","data-request-note",
  "data-send-request disabled",'href="#integrate"']) assert(request.includes(detail),detail);
assert.doesNotMatch(request,/href="#applied"/);
const requested=screen("integrate/requested");
assert.match(requested,/Changes requested[\s\S]*data-request-text/);
assert.doesNotMatch(requested,/Ready to review|href="#applied"|data-send-request/);
const receipt=runInContext("revisionReceipt",context);
assert(!receipt.active && !receipt.submit(" \n "));
const message="Document the 400 response.\nKeep <script> and & as text.";
assert(receipt.submit(message));
for(const [route,number] of cardRoutes) {
  assert.equal(screen(route).includes("data-request-text"),number==="12",route+" request belongs to #12 only");
}
const body={};
receipt.mount(body);
assert.equal(body.textContent,message);
assert(!screen("integrate/requested").includes(message),"Never interpolate owner input into markup");
assert.match(screen("integrate"),/Ready to review/,"The gallery sample remains independent");
for(const id of ["session","saved","integrate","finding"]) {
  const original=screen(id),after=screen(id+"/requested").split('class="pane dock"')[1];
  assert(!original.includes("data-request-text"),id+" should start without a receipt");
  assert.equal(after.split("data-request-text").length,2,id+" should have one receipt");
  for(const value of ["#12 · Brief 2","Changes requested","f31b20d","Sent to Built-in agent","src/app.js:17"]) {
    assert(after.includes(value),id+" lost "+value);
  }
  assert.doesNotMatch(after,/Ready to review|Review and apply|href="#applied"|href="#delegate"/);
  if(id!=="session")assert(after.includes('href="#session"'));
  if(id!=="integrate")assert(after.includes('href="#integrate"'));
  if(id!=="saved")assert(after.includes("Maya") && after.includes("Open"));
}
for(const [id,name,role] of [["revoke","Maya","Reviewer"],["revoke/ravi","Ravi","Viewer"]]) {
  for(const from of ["people","invite","revoke","revoke/ravi"]) {
    const row=screen(from).split('href="#'+id+'"')[1].split("</a>")[0];
    assert(row.includes(name) && row.includes(role),from+" → "+name);
  }
  const confirmation=screen(id).split('class="pane dock"')[1];
  assert(confirmation.includes(role+" · API team"));
  assert(confirmation.includes("Revoke "+name+"’s access?"));
  assert(confirmation.includes('data-revoke="'+name.toLowerCase()+'">Revoke '+name+"’s access"));
}
const fileIcons=runInContext("fileIcons",context);
for (const [path,kind] of Object.entries({
  "src/app.test.js":"javascript","src\\main.TS":"typescript","README.MD":"markdown",
  "tasks.csv":"table","list-layout.svg":"vector","request.txt":"text",
  "package.json":"nodejs","team-prompts.json":"json",".env.local":"config",
  "dir.js/LICENSE":"file","sample.unknown":"file"
})) {
  assert.equal(fileIcons.type(path),kind,path);
  const mark=fileIcons.icon(path);
  assert.match(mark,/aria-hidden="true"/);
  for (const [,src] of mark.matchAll(/src="([^"]+)"/g)) assert(existsSync(join(base,src)),path);
}
for (const id of ["files","markdown","data"]) {
  const [tree,editor]=screen(id).split('<div class="document">');
  const tabs=editor.split("</nav>")[0];
  for (const path of ["app.js","README.md","tasks.csv"]) {
    const name=fileIcons.icon(path)+path;
    assert(tree.includes(name) && tabs.includes(name),id+" tree and tab for "+path);
  }
}
for (const id of ["quick","code-search","changes","tests","git"]) {
  assert(screen(id).includes(fileIcons.icon("app.js")),id+" needs the source file icon");
}
// A recorded reply and a future destination can legitimately differ.
for (const id of ["plain","split","models","pair","compare"]) {
  const html=screen(id);
  assert(!html.includes("GPT-6.3"),id+" needs the catalog name for Astra");
  if(id!=="pair") assert(html.includes("<b>ChatGPT</b><small>6.3 Astra"),id+" reply author");
  if(id==="split" || id==="compare") assert(html.includes("<b>Claude</b><small>Sonnet"),id+" second author");
  const choices=[...html.matchAll(/<button [^>]*class="model-trigger"[^>]*aria-label="Choose model · ([^·]+) · ([^·]+) · ([^"]+)"[^>]*>(.*?)<\/button>/gs)];
  assert.equal(choices.length,({split:2,pair:2,compare:0})[id]??1,id+" named destinations");
  for(const [,provider,name,level,visible] of choices) {
    assert(visible.includes(">"+provider+"</span> "+name+"</span>"),id+" visible provider and model");
    assert(visible.includes(">"+level+"</span>"),id+" visible effort");
  }
}
for(const [id,first,second] of [["split","Original","Branch"],["compare","ChatGPT · 6.3 Astra","Claude · Sonnet"]]) {
  const html=screen(id);
  const controls=html.match(/<div class="pane-switch segment" role="group".*?<\/div>/s)?.[0];
  assert(controls,id+" should name both panes before the first pane");
  assert(controls.includes('aria-pressed="true"') && controls.includes(first+"</button>"),id+" first pane");
  assert(controls.includes('aria-pressed="false"') && controls.includes(second+"</button>"),id+" second pane");
  if(id==="compare") {
    const sources=[...html.matchAll(/<span class="stacked-author">([^<]+) ·<\/span>Complete/g)];
    assert.deepEqual(sources.map(m=>m[1]),["ChatGPT","Claude"],"Identify each compact footer even between answers");
  }
}
const picker=screen("models");
assert(picker.includes('class="picker"') && !picker.includes('class="pane dock"'));
assert.match(picker,/6\.2 Sol · Low/);
assert.equal((picker.match(/data-star=/g)||[]).length,4,"Current model shortcuts");
const setup=screen("pair");
assert.equal((setup.match(/class="model-trigger"/g)||[]).length,2,"Separate comparison pickers");
assert.match(setup,/comparison-setup[\s\S]+<textarea[\s\S]+Only this text goes to each provider[\s\S]+First model[\s\S]+Second model[\s\S]+href="#compare"/,
  "Keep the editable question, disclosure and both choices before the comparison action");
for (const id of ["receipt","sandbox-send"]) {
  assert(screen(id).includes("Waiting to send") && screen(id).includes("Stop"));
}
for (const id of ["guest","guest-posted"]) {
  assert(!/Approve and apply|class="library"|href="#launcher"/.test(screen(id)),id);
}
for (const id of ["moved","unavailable","paused","failed","uncertain"]) {
  assert(!screen(id).includes("Approve and apply"),id);
}
for (const [,file] of page.matchAll(/href="(screens\/[^"]+\.css)"/g)) {
  assert(!/#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(/i.test(read(file)),file+" needs a palette role");
}
console.log(scenes.size+" screens · "+tour.length+" walkthrough steps · all destinations resolved");
