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
const tour=JSON.parse(viewer.match(/const walkthrough = (\[.*?\]);/)[1]);
assert.equal(tour.length,new Set(tour).size);
for (const id of tour) assert(scenes.has(id),"Missing walkthrough step "+id);

const destinations=new Set();
for (const [id,scene] of scenes) {
  assert.match(id,/^[a-z-]+$/);
  const html=scene.view();
  assert(!html.includes("[object Object]") && !html.includes('d="undefined"'),id);
  assert(!html.includes("<header class=\"bar\"><footer"),"Decision in header on "+id);
  assert(!/<(?:script|iframe|form)\b|https?:\/\//.test(html),id+" must be offline");
  assert(scene.label && scene.description && /class="(?:pane |welcome")/.test(html),id);
  for (const [,target] of html.matchAll(/href="([^"]+)"/g)) {
    assert(target.startsWith("#") && scenes.has(target.slice(1)),id+" → "+target);
    destinations.add(target.slice(1));
  }
  for (const [,src] of html.matchAll(/src="([^"]+)"/g)) {
    assert(existsSync(join(base,src)),id+" missing asset "+src);
  }
}
assert.deepEqual([...scenes.keys()].filter(id=>!destinations.has(id)),[]);
const guide = read("screens/README.md");
for (const [,id] of guide.matchAll(/screens\.html(?:\?tour=1)?#([a-z-]+)/g)) {
  assert(id==="print" || scenes.has(id),"Broken screen map link "+id);
}
for (const [,start,end,name] of guide.matchAll(/^\| (\d+)–(\d+) \| ([^|]+) \|/gm)) {
  const pages = [...scenes.values()].filter(s=>s.group===name).map(s=>s.number);
  assert.equal(pages[0],start,name);
  assert.equal(pages.at(-1),end,name);
}
const screen=id=>scenes.get(id).view();
const picker=screen("models");
assert(picker.includes('class="picker"') && !picker.includes('class="pane dock"'));
assert.match(picker,/6\.2 Sol · Low/);
assert.equal((picker.match(/data-star=/g)||[]).length,4,"Current model shortcuts");
assert.equal((screen("pair").match(/class="model-trigger"/g)||[]).length,2,"Separate comparison pickers");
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
