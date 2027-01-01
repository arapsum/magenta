const roomTabs = id=>tabs(id,[["room","Shared","folder"],["messages","Messages","chat"],["finding","Review","changes"],["people","People","people"]]);
const sharedExcerpt=()=>stack(strip(fileLabel("src/app.js","src/app.js · Lines 15–20"),meta("f31b20d")),
  codeLines(jsSource.slice(7,13),15,17,17));
const teammates={
  maya:{name:"Maya",role:"Reviewer",presence:"Active now",route:"revoke"},
  ravi:{name:"Ravi",role:"Viewer",presence:"Offline",route:"revoke/ravi"}
};
const members=selected=>listOf(item("",avatar("S"),"Simon","Owner · Hosting",tag("passed","Online","positive")),
  ...Object.values(teammates).map(m=>item(m.route,avatar(m.name[0]),m.name,m.role,meta(m.presence),m===selected?"chosen":"")));
function manageAccess(id) {
  const member=teammates[id];
  const {name,role}=member;
  const confirm=`<button class="btn danger" data-revoke="${id}">Revoke ${name}’s access</button>`;
  return roomView("revoke",members(member),"",{side:dock("Manage access",
    item("",avatar(name[0]),name,role+" · API team")+titleBlock("Revoke "+name+"’s access?",
      name+" will lose access to the room. Earlier comments will still show who wrote them.")+
    notice("lock","Previous copies remain","Revoking access cannot recall material someone already copied.","warn"),
    footer(act("people","Keep access"),confirm),"people")});
}
document.addEventListener("click",e=>{
  const button=e.target.closest(".viewer [data-revoke]");
  if(!button) return;
  const member=teammates[button.dataset.revoke];
  const bottom=button.closest("footer");
  bottom.innerHTML=`<span role="status">Revocation simulated · ${member.name} · ${member.role}</span>`+act("people","People","back");
  $("a",bottom).focus();
});
const threaded=()=>stack(finding(),panel(stack(strip(avatar("S")+"<b>Simon</b>",meta("10:42")),
  "<p>Yes. I’ll track the README example in a separate task.</p>")),field("Reply",""),actions(act("resolved","Resolve","check"),act("messages","Reply","chat")));
function lineDiscussion(requested=false) {
  const context=requested?taskTitle(tag("chat","Open · API team","caution"))+revisionReceipt.card():
    strip(tag("chat","Open · API team","caution"),meta("f31b20d · Line 17"));
  return inspector("finding",context+threaded()+
    item("resolved","clock","Previous revision","8c05bf2 · 1 outdated comment"),
    footer(requested?act("session","View task","back"):meta("1 open finding"),cta("integrate","Owner review","arrow")),true,requested);
}
const roomHome=()=>roomTabs("room")+strip(titleBlock("API team","hono-crud · Hosted on this device"),tag("people","3 people","positive"))+
  stack(sectionTitle("Shared with this room",act("share","Share revision","share")),listOf(
    item("finding","changes","Limit task results","f31b20d · Lines 15–20",tag("chat","1 open finding","accent")),
    item("import","brief","Normalize task titles","Brief 2 · Shared by Simon")))+
  stack(sectionTitle("Activity"),item("guest",avatar("M"),"Maya is reviewing line 17","Sharing this selection",by("accent","Follow")))+
  notice("lock","Hosting requires Magenta to stay open","Closing the host interrupts room access. Members can reconnect when hosting resumes.");
const roomView=(id,content,tools="",opts={})=>pageView(id,"Project room",content,{tools,rail:"room",...opts});
group("Team review","people",[
  ["room","Project room","Distinguish explicitly shared revisions from private project work.",()=>roomView("room",roomHome(),actions(act("join","Join"),act("invite","Invite","plus")))],
  ["join","Host or join a room","See who must keep Magenta open and where the connection goes.",()=>roomView("join",
    titleBlock("Connect a project room","Local project · hono-crud")+
    stack(sectionTitle("Host on this device"),field("Room name","API team","Members connect while this app is running."),actions(cta("room","Start hosting","people")))+
    stack(sectionTitle("Join an existing room"),field("Forwarded local port","49154","Use the private connection arranged with the room owner."),
      actions(act("guest","Join from clipboard","arrow"))),"",{cls:"reading"})],
  ["people","Room members","Review membership, role and session-only presence sharing.",()=>roomView("people",roomTabs("people")+
    stack(sectionTitle("People",act("invite","Invite","plus")),members())+
    stack(sectionTitle("My activity"),tick("Share my current review selection for this session",false),meta("Private chats, other files and drafts stay on this device."))+
    actions(act("reconnect","Stop hosting","stop")))],
  ["invite","Invite a teammate","Grant a specific room role without granting local authority.",()=>roomView("invite",members(),"",{side:dock("Invite to API team",
    choice("Role",["Viewer","Reviewer","Contributor"],1)+stack(sectionTitle("Reviewer access"),
    listOf(item("","check","Read shared revisions"),item("","check","Post and resolve findings"),item("","lock","Cannot launch local agents or integrate")))+
    notice("lock","Share the invitation privately","Anyone with the invitation can use it to join with this role."),
    footer(act("people","Cancel"),cta("people","Copy invitation","copy")),"people")})],
  ["revoke","Revoke access","Explain the boundary between future access and existing copies.",
    ()=>manageAccess("maya"),{ravi:()=>manageAccess("ravi")}],
  ["share","Preview publication","Confirm the exact lines, revision and audience before sharing.",()=>chatPage("share",readyReply(),{side:dock("Share revision",
    taskTitle(tag("lock","Private preview","muted"))+stack(sectionTitle("Audience"),listOf(item("people","people","API team","Simon, Maya and Ravi")))+
    sharedExcerpt()+notice("eye","Only this excerpt and task reference","Private messages, other files and local approvals stay on this device."),
    footer(act("private","Cancel"),cta("room","Share with room","share")),"private")})],
  ["guest","Teammate’s view","See only the published material and reviewer actions available to Maya.",()=>`<div class="guest">${pane(
    bar(actions(mark(),"<b>API team</b>"),actions(avatar("M"),meta("Maya · Reviewer"))),
    paper(strip(titleBlock("Limit task results","hono-crud · #12 · Shared by Simon"),tag("eye","Reviewer","accent"))+
      sharedExcerpt()+stack(sectionTitle("New finding",meta("Line 17")),field("Comment","Can we document the 400 response in the README?","Visible in API team.",true),
      actions(act("guest","Save draft","edit"),cta("guest-posted","Post finding","chat"))),"reading"))}</div>`],
  ["guest-posted","Submitted finding","Keep room feedback separate from local integration decisions.",()=>`<div class="guest">${pane(
    bar(actions(mark(),"<b>API team</b>"),actions(avatar("M"),meta("Maya · Reviewer"))),
    paper(titleBlock("Limit task results","hono-crud · #12 · Shared by Simon")+sharedExcerpt()+
      stack(sectionTitle("Open finding",meta("Line 17")),panel("<p>Can we document the 400 response in the README?</p>"),
      notice("passed","Finding posted","Simon can now review this comment. No project files changed.","good")),"reading"))}</div>`],
  ["finding","Line discussion","Keep the current finding beside the reviewed line and owner decision.",lineDiscussion,
    {requested:()=>lineDiscussion(true)}],
  ["resolved","Resolved and outdated feedback","Keep older comments attached to the revision they refer to.",()=>roomView("resolved",roomTabs("finding")+
    stack(sectionTitle("Current revision",tag("passed","Resolved","positive")),sharedExcerpt(),panel(stack(strip(avatar("M")+"<b>Maya</b>",meta("Resolved by Simon")),
      "<p>Can we document the 400 response in the README?</p>",actions(act("finding","Reopen finding","retry")))))+
    stack(sectionTitle("Earlier revision",meta("8c05bf2")),notice("clock","Outdated · src/app.js:15","“The guard accepts zero.” The line changed in the latest revision.")))],
  ["messages","Room messages","Review an agent-assisted draft before posting it to another participant.",()=>roomView("messages",roomTabs("messages")+
    stack(sectionTitle("Maya · Limit task results",tag("people","2 participants")),meta("The room host can read this exchange."),
    item("",avatar("M"),"Maya","Can you summarize the fix and its tests?"),panel(stack(speakerLine("Claude","Reviewer draft","Sonnet · High · No tools"),
    "<p>Zero now returns 400. We also checked the original order and the first two results.</p>",meta("Only you can see this draft until you post it."))))+
    field("Message to Maya","I’ll add the README example separately.")+actions(act("messages","Post as agent","agent"),cta("room","Send my reply","up")))],
  ["reconnect","Room offline","Offer explicit reconnection after the owner closes Magenta.",()=>roomView("reconnect",titleBlock("API team","hono-crud · Last connected 14 minutes ago")+
    notice("pause","Hosting stopped","Members can’t reach the room. Resume hosting to let them reconnect.","warn")+
    listOf(item("","clock","Last shared revision","Limit task results · f31b20d"))+actions(cta("room","Resume hosting","play"),act("join","Join another room")))],
  ["import","Portable task handoff","Preview the brief and history without inheriting authority or claims.",()=>roomView("import",
    titleBlock("Import task",fileLabel("limit-tasks.json","limit-tasks.json · Destination hono-crud"))+scopeSummary()+
    listOf(item("saved","brief","Brief 2","Three checks"),item("plan","list","Revision history","Two plans · One critique"))+
    notice("lock","Review the sender and contents","This creates a local brief. Approvals, build claims and execution permissions stay with the source."),
    "",{bottom:footer(act("board","Cancel"),cta("saved","Import as brief","plus")),cls:"reading"})]
]);
