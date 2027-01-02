// Example catalog for the offline screen review. Choosing a sample never changes an account.
const modelPicker = (() => {
  Object.assign(paths,{
    reasoning:"M12 5a3 3 0 0 0-6 1 4 4 0 0 0-2 7 4 4 0 0 0 2 6 3 3 0 0 0 6-1Zm0 0a3 3 0 0 1 6 1 4 4 0 0 1 2 7 4 4 0 0 1-2 6 3 3 0 0 1-6-1M6 6l1 2m11-2-1 2M4 13l2-1m14 1-2-1m-6 3-3-2m3 2 3-2",
    fast:"m14 2-11 12h8l-1 8 11-12h-8z",
    plan:"m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15m6-12v15",
    mode:"m3 5 8 7-8 7zM13 5l8 7-8 7z"
  });
  const levels=["Low","Medium","High","xHigh","Max","Ultra"];
  const modes=["Read only","Ask before edits","Ask for risky things"];
  const agents=["Favorites","Claude","ChatGPT","DeepSeek"];
  const catalog=[
    ["6.3 Astra","ChatGPT",6],["6.2 Sol","ChatGPT",6],
    ["6.1 Terra","ChatGPT",5],["6 Luna","ChatGPT",4],
    ["5.5","ChatGPT",4,true],["5.4","ChatGPT",4,true],
    ["5.3 Codex","ChatGPT",4,true],["5.2","ChatGPT",4,true],["5.1","ChatGPT",3,true],
    ["Sonnet","Claude",3],["Opus","Claude",5],["Haiku","Claude",1],
    ["DeepSeek Chat","DeepSeek",0],["DeepSeek Reasoner","DeepSeek",3]
  ].map(([name,agent,count,legacy=false],id)=>({name,agent,efforts:levels.slice(0,count),legacy,id}));
  const favorites=new Set();
  const lookup=name=>catalog.find(model=>model.name===name);
  // Some catalog entries already include the provider in the model name.
  const shortName=m=>m.name.startsWith(m.agent+" ")?m.name.slice(m.agent.length+1):m.name;
  const description=(m,showProvider)=>m.agent+" · "+(showProvider?shortName(m):m.name);
  const effort=(m,level)=>m.efforts[Math.min(level,m.efforts.length-1)] || "Off";
  function label(m,level,showProvider) {
    const name=showProvider?by("model-name",by("muted",m.agent)+" "+shortName(m)):by("clip",m.name);
    return modelMark(m.agent)+name+by("muted",effort(m,level))+glyph("down");
  }
  function trigger({name="6.3 Astra",level=2,preview=false,showProvider=false}={}) {
    const m=lookup(name);
    return `<div class="model-control">
      <button type="button" class="model-trigger"${showProvider?" data-show-provider":""} data-choice="${m.id}" data-level="${level}"
        aria-label="Choose model · ${description(m,showProvider)} · ${effort(m,level)}" aria-haspopup="dialog"
        aria-expanded="${preview}">${label(m,level,showProvider)}</button>
      ${preview?menu(initial(m,level,showProvider)):""}</div>`;
  }
  function initial(m,level,showProvider) {
    return {agent:m.agent,model:m,level,showProvider,legacy:false,mode:2,fast:false,plan:false,query:"",sub:""};
  }
  const tool=(key,icon,hint,attrs="")=>`<button type="button" data-tool="${key}"
    title="${hint}" aria-label="${hint}" ${attrs}>${icon}</button>`;
  function providers(s) {
    return agents.map(agent=>{
      const icon=agent==="Favorites"?glyph("star"):modelMark(agent);
      const active=s.agent===agent;
      return tool(agent,icon+(s.showProvider && active?agent:""),agent,`aria-pressed="${active}"`);
    }).join("")+
      to("providers",glyph("plus"),"add-provider","Manage providers");
  }
  function matches(s) {
    return catalog.filter(m=>(s.agent==="Favorites"?favorites.has(m.id):m.agent===s.agent)
      && description(m).toLowerCase().includes(s.query));
  }
  function rows(s) {
    const list=matches(s);
    if(!list.length) return `<div class="picker-empty">${s.query?"No matching models":"Star a model to find it here."}</div>`;
    const row=(m,index)=>{
      const saved=favorites.has(m.id);
      const identity=description(m,s.showProvider);
      const name=s.showProvider && s.agent==="Favorites"?identity:m.name;
      return `<div class="model-row ${s.model===m?"active":""}">
        <button type="button" data-id="${m.id}" aria-pressed="${s.model===m}" aria-label="${identity}">
          ${s.agent==="Favorites"?modelMark(m.agent):""}${name}
          ${index<9?meta("Alt "+(index+1)):""}</button>
        ${tool("favorite",glyph("star"),(saved?"Unstar ":"Star ")+(s.showProvider?identity:m.name),`data-star="${m.id}" aria-pressed="${saved}"`)}
      </div>`;
    };
    const legacy=s.agent!=="Favorites" && !s.query ? list.filter(m=>m.legacy) : [];
    if(!legacy.length) return list.map(row).join("");
    const current=list.filter(m=>!m.legacy);
    return current.map(row).join("")+
      `<button type="button" data-tool="legacy" aria-expanded="${s.legacy}">
        ${glyph(s.legacy?"down":"next")}Legacy models ${by("count",legacy.length)}</button>`+
      (s.legacy?legacy.map((m,i)=>row(m,current.length+i)).join(""):"");
  }
  function controls(s) {
    const level=effort(s.model,s.level);
    return `<button class="picker-mode" data-tool="mode" aria-expanded="${s.sub==="mode"}">
      ${glyph("mode")}Mode <b>${modes[s.mode]}</b>${glyph("next")}</button>
      <div class="picker-options">
        ${tool("reasoning",glyph("reasoning")+level,"Reasoning · "+level,s.model.efforts.length?
          `aria-expanded="${s.sub==="reasoning"}"`:"disabled")}
        ${tool("fast",glyph("fast")+(s.fast?"On":"Off"),"Fast mode",`aria-pressed="${s.fast}"`)}
        ${tool("plan",glyph("plan")+(s.plan?"On":"Off"),"Plan mode",`aria-pressed="${s.plan}"`)}
      </div>`;
  }
  function menu(s) {
    return `<div class="picker" role="dialog" aria-label="Choose a model and effort">
      <div class="picker-main">
        <div class="picker-providers">${providers(s)}</div>
        <div class="picker-search">${glyph("search")}<input type="search" placeholder="Search models…" aria-label="Search models" autocomplete="off">
          ${tool("refresh",glyph("retry"),"Refresh sample models")}</div>
        <div class="picker-results">${rows(s)}</div>
        <div class="picker-controls">${controls(s)}</div>
        <div class="picker-keys"><span><kbd>↑ ↓</kbd> model</span><span><kbd>← →</kbd> effort</span>
          <span><kbd>Tab</kbd> agent</span><span><kbd>Esc</kbd> close</span></div>
      </div>
      <div class="picker-sub" hidden></div>
    </div>`;
  }

  // The thumbnail and print view use an inline sample. Live menus are placed over
  // the app so the home screen, comparison panels and scroll containers never crop them.
  let active;
  function close(restore=true) {
    if(!active) return;
    const {button,box,resize,events}=active;
    active=null;
    resize.disconnect();
    events.abort();
    box.remove();
    button.setAttribute("aria-expanded","false");
    if(restore) button.focus({preventScroll:true});
  }
  function open(button,expanded=false) {
    close(false);
    const app=button.closest(".app");
    const s=initial(catalog[button.dataset.choice],Number(button.dataset.level),button.hasAttribute("data-show-provider"));
    s.legacy=s.model.legacy;
    s.mode=Number(button.dataset.mode??2);
    s.fast=button.dataset.fast==="true";
    s.plan=button.dataset.plan==="true";
    button.setAttribute("aria-expanded","true");
    app.insertAdjacentHTML("beforeend",menu(s));
    const box=app.lastElementChild;
    const results=$(".picker-results",box), sub=$(".picker-sub",box);
    const search=$("input",box);
    const resize=new ResizeObserver(position);
    const events=new AbortController();
    active={button,box,resize,events};
    const gap=6;
    function position() {
      const base=app.getBoundingClientRect(), anchor=button.getBoundingClientRect();
      const width=app.clientWidth, height=app.clientHeight;
      const constrain=(v,max)=>Math.max(gap,Math.min(v,max-gap));
      const x=constrain(anchor.left-base.left,width-box.offsetWidth);
      const above=anchor.top-base.top-gap;
      const below=anchor.bottom-base.top+gap;
      // Short windows can fit a scrolling list on either side of the trigger.
      const upwards=above>=height-below || above>=410;
      const space=(upwards?above:height-below)-gap;
      box.style.maxHeight=Math.min(height-2*gap,Math.max(238,space))+"px";
      const y=constrain(upwards?above-box.offsetHeight:below,height-box.offsetHeight);
      box.style.left=x+"px";
      box.style.top=y+"px";
      if(!s.sub) return;
      const flip=width-x-box.offsetWidth < sub.offsetWidth+gap*2;
      const nested=flip && x < sub.offsetWidth+gap*2;
      box.classList.toggle("nested",nested);
      if(nested) return;
      sub.style.left=(flip?-sub.offsetWidth-gap:box.offsetWidth+gap)+"px";
      const target=$(`[data-tool="${s.sub}"]`,box).getBoundingClientRect();
      sub.style.top=(constrain(target.bottom-base.top-sub.offsetHeight/2,height-sub.offsetHeight)-y)+"px";
    }
    function focus(node) {
      node?.focus({preventScroll:true});
      node?.scrollIntoView({block:"nearest",inline:"nearest"});
    }
    function commit() {
      const m=s.model;
      button.innerHTML=label(m,s.level,s.showProvider);
      button.setAttribute("aria-label","Choose model · "+description(m,s.showProvider)+" · "+effort(m,s.level));
      Object.assign(button.dataset,{choice:m.id,level:s.level,mode:s.mode,fast:s.fast,plan:s.plan});
    }
    function updateControls() {
      $(".picker-controls",box).innerHTML=controls(s);
    }
    function submenu(key) {
      const previous=s.sub;
      s.sub=key;
      sub.hidden=!key;
      box.classList.remove("nested");
      updateControls();
      if(!key) {
        focus($(`[data-tool="${previous}"]`,box));
        return;
      }
      const reasoning=key==="reasoning";
      const labels=reasoning?s.model.efforts:modes;
      const current=reasoning?s.level:s.mode;
      sub.innerHTML=`<div>${tool("back",glyph("back"),"Back to models")}${reasoning?"Reasoning":"Mode"}</div>`+
        labels.map((text,i)=>`<button data-option="${i}" aria-pressed="${i===current}">${text}${i===current?glyph("check"):""}</button>`).join("");
      position();
      focus($('[aria-pressed="true"]',sub));
    }
    function refresh() {
      results.innerHTML=rows(s);
      position();
    }
    function switchAgent(agent) {
      s.agent=agent;
      s.query=search.value="";
      s.legacy=false;
      $(".picker-providers",box).innerHTML=providers(s);
      refresh();
      results.scrollTop=0;
      search.focus({preventScroll:true});
    }
    const pick=(index)=>{
      s.model=catalog[index];
      s.level=Math.max(0,Math.min(s.level,s.model.efforts.length-1));
      commit();
      close();
    };
    search.oninput=()=>{
      s.query=search.value.trim().toLowerCase();
      refresh();
    };
    box.onclick=e=>{
      const node=e.target.closest("button");
      if(!node) return;
      const {tool:key,id,option,star}=node.dataset;
      if(option!==undefined) {
        if(s.sub==="reasoning") s.level=Number(option);
        else s.mode=Number(option);
        commit();
        submenu("");
        return;
      }
      if(key==="back") return submenu("");
      if(key==="mode"||key==="reasoning") return submenu(s.sub===key?"":key);
      if(s.sub) submenu("");
      if(id!==undefined) return pick(id);
      if(agents.includes(key)) return switchAgent(key);
      if(key==="legacy") {
        s.legacy=!s.legacy;
        refresh();
        focus($('[data-tool="legacy"]',box));
      }
      if(key==="favorite") {
        const index=Number(star);
        if(favorites.has(index)) favorites.delete(index);
        else favorites.add(index);
        refresh();
        focus($(`[data-star="${star}"]`,box)||search);
      }
      if(key==="refresh") {
        refresh();
        node.replaceChildren();
        node.insertAdjacentHTML("afterbegin",glyph("passed"));
        setTimeout(()=>node.innerHTML=glyph("retry"),800);
      }
      if(key==="fast"||key==="plan") {
        s[key]=!s[key];
        commit();
        updateControls();
        focus($(`[data-tool="${key}"]`,box));
      }
    };
    box.onkeydown=e=>{
      const key=e.key;
      e.stopPropagation();
      if(e.isComposing || e.metaKey || e.ctrlKey) return;
      if(key==="Escape") {
        e.preventDefault();
        if(s.sub) submenu("");
        else close();
        return;
      }
      const choices=$$(s.sub?"[data-option]":"[data-id]",box);
      const index=choices.indexOf(e.target);
      if(key==="ArrowDown" || key==="ArrowUp") {
        e.preventDefault();
        const delta=key==="ArrowDown"?1:-1;
        const current=index<0?choices.findIndex(b=>b.getAttribute("aria-pressed")==="true"):index;
        const next=current<0?(delta===1?0:choices.length-1):(current+delta+choices.length)%choices.length;
        focus(choices[next]);
      }
      if(s.sub) return;
      if(key==="Tab" && e.target===search && !e.shiftKey) {
        e.preventDefault();
        switchAgent(agents[(agents.indexOf(s.agent)+1)%agents.length]);
      }
      if(e.altKey && /^[1-9]$/.test(key)) {
        e.preventDefault();
        choices[Number(key)-1]?.click();
      }
      if(key==="Enter" && e.target===search) {
        e.preventDefault();
        ($('[data-id][aria-pressed="true"]',results)||choices[0])?.click();
      }
      if((key==="ArrowLeft"||key==="ArrowRight") && !(e.target===search && search.value)) {
        e.preventDefault();
        // Browsing a row leaves the composer's model selected until activation.
        const level=s.level+(key==="ArrowRight"?1:-1);
        if(level<0 || level>=s.model.efforts.length) return;
        s.level=level;
        commit();
        updateControls();
        if(!e.target.isConnected) focus($(`[data-tool="${e.target.dataset.tool}"]`,box));
      }
    };
    const listen=(event,fn)=>document.addEventListener(event,fn,{capture:true,signal:events.signal});
    listen("pointerdown",e=>{
      if(!box.contains(e.target)&&!button.contains(e.target)) close(false);
    });
    listen("focusin",e=>{
      if(!box.contains(e.target)&&!button.contains(e.target)) close(false);
    });
    listen("scroll",e=>{
      if(app.contains(e.target) && !box.contains(e.target)) position();
    });
    resize.observe(app);
    resize.observe(button);
    position();
    search.focus({preventScroll:true});
    if(expanded) submenu("reasoning");
  }
  document.addEventListener("click",event=>{
    const button=event.target.closest(".viewer .model-trigger");
    if(!button) return;
    if(active?.button===button) close();
    else open(button);
  });
  function mount() {
    const preview=$(".viewer .model-control .picker");
    if(!preview) return;
    const button=preview.previousElementSibling;
    preview.remove();
    open(button,new URLSearchParams(location.search).has("reasoning"));
  }
  return {trigger,mount,close,lookup};
})();
