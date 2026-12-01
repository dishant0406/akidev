// Writes preview/gallery.html: every icon in its parts, with a Play button that runs its move once and a slider to scrub it.
// It uses the same maths as the apps. Run: node preview/gallery.mjs, then open preview/gallery.html.
import fs from "node:fs";
const { tint, width, icons: parts } = JSON.parse(fs.readFileSync("data/icons.json", "utf8"));
const names = Object.keys(parts).sort();
// One part as its own 24 x 24 picture, drawn the way the apps draw it.
const draw = (p, asTint) => {
  const style = asTint ? `fill="currentColor" fill-opacity="${tint}"` : p.k === "fill" ? `fill="currentColor" fill-rule="evenodd"` : p.k === "dot" ? `fill="currentColor"` : p.k === "solid" ? `fill="currentColor" stroke="currentColor"` : `fill="none" stroke="currentColor"`;
  return `<svg class="layer" viewBox="0 0 24 24" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"><path d="${p.d}" ${style}/></svg>`;
};
const layers = (name) =>
  parts[name]
    .flatMap((p, i) => [...(p.tint ? [`<div class="part" data-i="${i}" data-tint="1">${draw(p, true)}</div>`] : []), `<div class="part" data-i="${i}">${draw(p, false)}</div>`])
    .sort((a, b) => (b.includes('data-tint="1"') ? 1 : 0) - (a.includes('data-tint="1"') ? 1 : 0))
    .join("");
const tile = (n) => `<div class="tile" data-name="${n}"><div class="icon">${layers(n)}</div><b>${n}</b><button>Play</button></div>`;
fs.writeFileSync("preview/gallery.html", `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width"><title>Icon moves</title><style>
:root{--bg:#fff;--card:#F4F4F5;--text:#111;--muted:#6E6E73;--y:#FFD21F}
body{margin:0;padding:24px;background:var(--bg);color:var(--text);font:600 14px ui-rounded,"SF Pro Rounded",Nunito,system-ui}
h1{font-size:22px;margin:0 0 16px}.bar{display:flex;gap:12px;align-items:center;margin-bottom:20px;flex-wrap:wrap}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(120px,1fr));gap:12px}
.tile{background:var(--card);border-radius:22px;padding:14px;display:grid;justify-items:center;gap:4px}
.icon{position:relative;width:64px;height:64px;color:var(--text)}.part{position:absolute;inset:0}.layer{width:64px;height:64px;display:block}
button{margin-top:6px;border:0;border-radius:999px;padding:8px 18px;background:var(--y);color:#141414;font:inherit;cursor:pointer}
</style><h1>Icon moves</h1><div class="bar"><button class="all">Play all</button><label>Scrub <input type="range" min="0" max="1" step="0.01" value="0" class="scrub"></label><small>Each plays once, never loops.</small></div>
<div class="grid">${names.filter((n) => !n.endsWith("-solid")).concat(names.filter((n) => n.endsWith("-solid"))).map(tile).join("")}</div>
<script>
const parts=${JSON.stringify(parts)};
const shape={bump:p=>Math.sin(Math.PI*p),wave:p=>Math.sin(2*Math.PI*p)*(1-p),turn:p=>p*p*(3-2*p)};
const unit=64/24;
function set(tile,p){
  const list=parts[tile.dataset.name];
  tile.querySelectorAll(".part").forEach(el=>{
    const m=list[+el.dataset.i],local=Math.min(1,Math.max(0,(p-m.delay)/m.span)),w=shape[m.shape](local);
    el.style.transformOrigin=m.pivot[0]*unit+"px "+m.pivot[1]*unit+"px";
    el.style.transform=p===0?"":\`translate(\${m.x*unit*w}px,\${m.y*unit*w}px) rotate(\${m.rotate*w}deg) scale(\${1+m.sx*w+(m.bs||0)*Math.sin(Math.PI*local)},\${1+m.sy*w+(m.bs||0)*Math.sin(Math.PI*local)})\`;
  });
}
window.setProgress=p=>document.querySelectorAll(".tile").forEach(t=>set(t,p));
function play(tile){const t0=performance.now();(function f(now){const p=Math.min(1,(now-t0)/700);set(tile,p);if(p<1)requestAnimationFrame(f);else set(tile,0)})(t0)}
document.querySelectorAll(".tile button").forEach(b=>b.onclick=()=>play(b.parentElement));
document.querySelector(".all").onclick=()=>document.querySelectorAll(".tile").forEach(play);
document.querySelector(".scrub").oninput=e=>setProgress(+e.target.value);
</script>`);
