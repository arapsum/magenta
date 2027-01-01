// Use a filename for identity. Review status and actions have separate glyphs.
const fileIcons = (() => {
  const art={
    js:"javascript",mjs:"javascript",cjs:"javascript",
    ts:"typescript",mts:"typescript",cts:"typescript",jsx:"react",tsx:"react",
    py:"python",pyi:"python",rs:"rust",sh:"bash",bash:"bash",zsh:"bash",
    c:"c",h:"c",cpp:"cpp",cc:"cpp",cxx:"cpp",hpp:"cpp",cs:"csharp",kt:"kotlin",kts:"kotlin",java:"java",zig:"zig"
  };
  const symbol={
    md:"markdown",markdown:"markdown",mdx:"markdown",txt:"text",
    csv:"table",tsv:"table",json:"json",jsonc:"json",json5:"json",
    svg:"vector",png:"image",jpg:"image",jpeg:"image",webp:"image",gif:"image",
    toml:"config",ini:"config",cfg:"config",yaml:"config",yml:"config",lock:"config"
  };
  const strokes={
    markdown:"M1.5 5h21v14h-21zM5 15V9l3 3.5L11 9v6m6-6v6m-2.5-2.5L17 15l2.5-2.5",
    table:"M3 4h18v16H3zM3 9h18M3 14.5h18M9 9v11m6-11v11",
    json:"M9 3Q6 3 6 6v3q0 3-3 3 3 0 3 3v3q0 3 3 3M15 3q3 0 3 3v3q0 3 3 3-3 0-3 3v3q0 3-3 3",
    vector:"M12 3 4 15l4 5h8l4-5zM12 3v8m2 2a2 2 0 1 1-4 0 2 2 0 1 1 4 0ZM8 20v2m8-2v2",
    image:paths.image,config:paths.gear,text:paths.brief,
    file:"M5 2h9l5 5v15H5zM14 2v6h5"
  };
  function type(path) {
    const name=path.split(/[\\/]/).pop().toLowerCase();
    if(name==="package.json" || name==="package-lock.json") return "nodejs";
    if(/^\.env($|\.)/.test(name) || [".gitignore",".editorconfig"].includes(name)) return "config";
    if([".bashrc",".zshrc",".profile"].includes(name)) return "bash";
    if(!name.includes(".")) return "file";
    const ext=name.split(".").pop();
    if(Object.hasOwn(art,ext)) return art[ext];
    return Object.hasOwn(symbol,ext)?symbol[ext]:"file";
  }
  function icon(path) {
    const kind=type(path);
    const shape=strokes[kind]
      ? `<svg viewBox="0 0 24 24"><path d="${strokes[kind]}"/></svg>`
      : `<img src="../../crates/desktop/assets/icons/language-${kind}.svg" alt="" draggable="false">`;
    return `<span class="file-icon" data-type="${kind}" aria-hidden="true">${shape}</span>`;
  }
  return {type,icon};
})();
const fileLabel=(path,label=path)=>by("file-label",fileIcons.icon(path)+label);
const fileTabs=(active,entries)=>tabs(active,entries.map(([route,path])=>[route,fileLabel(path)]));
