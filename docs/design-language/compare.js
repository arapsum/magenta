// One in-memory study. Changing the layout never replays a task event.
(() => {
  const frame = $("#frame");
  const desk = $("#desktop");
  const moments = $$("[data-case]").map(b=>b.dataset.case);
  const layouts = $$(".guide nav a").map(a=>a.hash.slice(1));
  const query = new URLSearchParams(location.search);
  const s = {layout:"", folded:new Set(), chat:0, ticket:12, list:false, file:0,
    closed:new Set(), viewed:new Set(), trace:false, brief:false, log:false};
  const drafts = new Map();
  const offsets = new Map();
  const say = text => $("#news").textContent = text;
  let previous, linkedSession;
  function read() {
    for (const box of $$("[data-scroll]")) offsets.set(box.dataset.scroll,box.scrollTop);
    const area = $("#draft");
    if (area) drafts.set(area.dataset.session, {
      text:area.value, start:area.selectionStart, end:area.selectionEnd, top:area.scrollTop
    });
    s.trace = $(".activity")?.open ?? s.trace;
    s.brief = $(".permission")?.open ?? s.brief;
    for (const i of files.keys()) {
      const item = $("#file-"+i);
      if (item) item.open ? s.closed.delete(i) : s.closed.add(i);
    }
  }
  function size() {
    const units = frame.clientWidth*16/parseFloat(getComputedStyle(root).fontSize);
    return [units>=1068,units>=844,units<560];
  }
  function focus(target) {
    const node = $(target) || $(".inspect [aria-selected=true], .inspect [data-do=close]") ||
      $("#draft") || $(".bar button") || $(".scroll");
    if (!node) return;
    node.focus({preventScroll:true});
    const region = node.closest(".finding") || node;
    region.scrollIntoView({block:node.id==="marked"?"center":"nearest",inline:"nearest"});
  }
  function render(target) {
    const [wide,pair,phone] = size();
    Object.assign(s,{wide,pair,phone});
    s.inspecting = !s.chat && (s.full || (pair ? s.show : s.single));
    const side = !s.full && (s.side ?? (wide && s.layout!=="board"));
    s.sidebarOnly = side && (!wide && (s.inspecting || !pair));
    for (const link of $$(".guide nav a")) {
      if (link.hash === "#"+s.layout) link.setAttribute("aria-current","page");
      else link.removeAttribute("aria-current");
    }
    for (const b of $$("[data-case]")) b.setAttribute("aria-pressed",b.dataset.case===s.moment);
    $("[data-case=result]").textContent = s.moment==="result" && s.task.shared ? "Shared" : "Private";
    desk.dataset.layout = s.layout;
    const main = {session:conversation,review,board}[s.layout];
    desk.innerHTML = (phone?"":rail(s,side)) +
      (side ? (s.layout==="review"?reviewNav(s):navigation(s)) : "") +
      (s.sidebarOnly || s.full || !pair && s.inspecting ? "" : main(s)) +
      (s.inspecting && !s.sidebarOnly ? inspector(s) : "");
    if ($("#search")) {
      $("#search").value = s.query;
      filterSessions(s.query);
    }
    const area = $("#draft");
    if (area) {
      area.dataset.session = s.chat;
      const draft = drafts.get(String(s.chat));
      if (draft) {
        area.value = draft.text;
        area.setSelectionRange(draft.start,draft.end);
        area.scrollTop = draft.top;
      }
    }
    for (const box of $$("[data-scroll]")) box.scrollTop = offsets.get(box.dataset.scroll) ?? 0;
    if (s.layout==="board" && s.inspecting && target) {
      $(action("ticket-"+s.ticket))?.scrollIntoView({block:"nearest"});
    }
    if (target) focus(target);
  }
  const action = name=>`[data-do="${name}"]`;
  function paneDefaults() {
    s.query = null;
    s.tool = "Task";
    s.chat = 0;
    s.ticket = 12;
    s.side = null;
    s.show = true;
    s.full = s.preview = s.confirm = s.single = false;
    previous = null;
  }
  function layout() {
    const name = location.hash.slice(1);
    s.layout = layouts.includes(name) ? name : layouts[0];
    paneDefaults();
    document.title = "Magenta · " + s.layout[0].toUpperCase() + s.layout.slice(1) + " study";
    if (linkedSession!==undefined && s.layout==="session") {
      s.chat = linkedSession;
      s.log = false;
      render("#draft");
    } else render();
    linkedSession = undefined;
    say("Layout changed to "+s.layout+". "+labels[s.task.stage]);
  }
  function moment(id, reset=false) {
    if (reset) {
      drafts.clear();
      s.folded.clear();
      s.list = false;
    }
    s.moment = id;
    s.task = exampleTask(id);
    s.viewed.clear();
    s.closed.clear();
    s.file = 0;
    s.log = s.trace = s.brief = false;
    offsets.clear();
    layout();
    say((reset?"Reset. ":"")+labels[s.task.stage]);
  }
  function panel(name) {
    s.ticket = 12;
    s.chat = 0;
    s.show = s.single = true;
    s.tool = name;
    if (!s.wide) s.side = false;
    return "#tool-"+name;
  }
  function back() {
    if (s.preview) {
      s.preview = false;
      return action("preview");
    }
    if (s.confirm) {
      s.confirm = false;
      return action("confirm");
    }
    if (s.sidebarOnly) {
      s.side = false;
      return action("side");
    }
    if (s.full && !previous?.full) {
      s.full = false;
      return action("expand");
    }
    if (previous) {
      const {tool,trigger,single,show,full} = previous;
      previous = null;
      Object.assign(s,{tool,single,show,full});
      return trigger;
    }
    if (s.log && $("#draft")) {
      s.log = false;
      return "#draft";
    }
    if (!s.inspecting) return "";
    return closePanel();
  }
  function closePanel() {
    s.single = s.show = s.full = s.confirm = false;
    previous = null;
    if (s.layout==="board") return action("ticket-"+s.ticket);
    return s.layout==="session" ? "#draft" : action("inbox")+".show-inspector";
  }
  function visit(name, node) {
    const [command,id] = name.split("-");
    const index = Number(id);
    let target = action(name);
    if (command==="jump" || command==="file" && node.closest(".file-links")) {
      previous = {tool:s.tool,single:s.single,show:s.show,full:s.full,
        trigger:command==="file" ? ".file-links "+target : ".finding "+target};
    } else if (!["viewed","file","confirm","cancel","back","expand"].includes(command)) {
      previous = null;
    }
    if (!["apply","back","expand"].includes(command)) s.confirm = false;
    if (!["share","back","expand"].includes(command)) s.preview = false;
    switch (command) {
      case "search":
        s.query = s.query===null ? "" : null;
        offsets.delete("search");
        if (s.query!==null) target = "#search";
        break;
      case "side":
        s.query = null;
        if (s.full) s.full = false;
        s.side = !$(".projects");
        target = s.side ? ".projects .bar button:last-child" : action("side");
        break;
      case "group":
        s.folded.has(index) ? s.folded.delete(index) : s.folded.add(index);
        break;
      case "groups":
        s.folded = s.folded.size===projectKeys.length ? new Set() : new Set(projectKeys.map((_,i)=>i));
        break;
      case "session":
        s.folded.delete(projectKeys.indexOf(sessions[index].project));
        if (s.layout!=="session") {
          linkedSession = index;
          location.hash = "session";
          return;
        }
        paneDefaults();
        s.chat = index;
        s.log = false;
        target = "#draft";
        break;
      case "log":
      case "chat":
      case "inspect":
        s.log = command!=="chat";
        if (s.layout==="session") {
          s.chat = 0;
          s.full = s.single = false;
          if (!s.wide) s.side = false;
        } else panel("Session");
        target = s.log ? ".thread .scroll" : "#draft";
        break;
      case "transcript": s.log = !s.log; break;
      case "ticket":
        panel("Task");
        s.ticket = index;
        target = index===12?"#tool-Task":action("close");
        break;
      case "list":
      case "lanes": s.list = command==="list"; break;
      case "tab": target = panel(id); break;
      case "summary":
        panel("Task");
        target = s.task.finding ? ".finding button" : ".feedback";
        break;
      case "preview":
        s.preview = true;
        target = action("dismiss");
        break;
      case "dismiss": target = action("preview"); break;
      case "share":
        if (!s.preview || !advance(s.task,"share")) return;
        s.preview = false;
        target = ".feedback";
        say("Simulated share. Maya can see the selected lines, file path and revision.");
        break;
      case "checks":
        if (s.layout==="review" && !successful(s.task)) {
          s.full = s.single = false;
          target = ".editor .scroll";
        } else target = panel("Checks");
        break;
      case "jump":
      case "file":
        s.file = command==="jump" ? 0 : index;
        s.closed.delete(s.file);
        if (s.layout==="review") {
          s.full = s.single = false;
          if (!s.wide) s.side = false;
        } else panel("Changes");
        target = command==="jump" ? "#marked" : "#source-"+s.file;
        break;
      case "viewed":
        s.viewed.has(s.file)?s.viewed.delete(s.file):s.viewed.add(s.file);
        say(s.viewed.size+" of 2 files viewed");
        break;
      case "inbox":
        s.query = null;
        panel("Task");
        target = s.task.stage==="passed" ? action("confirm") : ".result";
        break;
      case "close": target = closePanel(); break;
      case "expand": s.full = !s.full; break;
      case "back": target = back(); break;
      case "confirm":
        s.confirm = true;
        target = action("cancel");
        break;
      case "cancel": target = action("confirm"); break;
      case "apply":
        if (!s.confirm || !advance(s.task,"apply")) return;
        s.confirm = false;
        say("Sample applied locally. Waiting for a commit. " +
          (s.task.finding?"Maya’s finding remains open.":s.task.shared?"No open findings.":"Review stays private."));
        target = ".result";
        break;
    }
    if (target) render(target);
  }
  function refresh() {
    const next = size();
    if (next.every((flag,i)=>flag===[s.wide,s.pair,s.phone][i])) return;
    const el = document.activeElement;
    read();
    if (el.closest(".inspect") || s.confirm) s.single = true;
    if (el.closest(".thread") && s.layout==="session") s.single = false;
    if (!next[1] && s.full) {
      s.full = false;
      s.single = true;
    }
    if (next[0]!==s.wide) s.side = null;
    render(!desk.contains(el) ? "" : el.id ? "#"+el.id : action(el.dataset.do));
  }
  desk.addEventListener("input",e=>{
    if (e.target.id!=="search") return;
    s.query = e.target.value;
    filterSessions(s.query);
  });
  desk.addEventListener("click",e=>{
    const control = e.target.closest("[data-do]");
    if (!control) return;
    read();
    visit(control.dataset.do,control);
  });
  document.addEventListener("keydown",e=>{
    if (e.ctrlKey || e.altKey || e.metaKey || e.isComposing || e.defaultPrevented) return;
    let name;
    const selected = e.target.closest('[role="tab"]');
    if (e.key==="F8") name = "inbox";
    if (e.key==="Escape" && (desk.contains(e.target) || document.activeElement===document.body)) {
      name = $("#search") && e.target.closest(".projects") ? "search" : "back";
    }
    if (selected) {
      const group = $$('[role="tab"]',selected.parentNode);
      const n = group.length, i = group.indexOf(selected);
      const index = {ArrowRight:(i+1)%n,ArrowLeft:(i+n-1)%n,Home:0,End:n-1}[e.key];
      if (index!==undefined) name = group[index].dataset.do;
    }
    if (!name) return;
    e.preventDefault();
    read();
    visit(name,e.target);
  });
  window.addEventListener("hashchange",()=>{
    read();
    layout();
  });
  for (const b of $$("[data-case]")) b.onclick = ()=>{
    if (b.dataset.case===s.moment) return;
    read();
    moment(b.dataset.case);
  };
  $("#compact").onclick = e=>{
    e.currentTarget.setAttribute("aria-pressed",frame.classList.toggle("compact"));
    refresh();
  };
  $("#reset").onclick = ()=>moment("feedback",true);
  moment(moments.includes(query.get("case"))?query.get("case"):"feedback");
  new ResizeObserver(refresh).observe(frame);
})();
