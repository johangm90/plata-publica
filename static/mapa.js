const $=i=>document.getElementById(i),Q=document.querySelectorAll('.mapa'),M=$('pe'),A=M?[...M.querySelectorAll('a')]:[],O=$('mo');
// Tocar una zona: el mapa se acerca a ella y recién entonces abre su página.
function ir(m,a){const v=m.dataset.v.split(' ').map(Number),b=a.getBBox(),r=v[2]/v[3];let w=Math.max(b.width*1.6,v[2]/4),h=b.height*1.6;if(w/h>r)h=w/r;else w=h*r;
const t=[b.x+b.width/2-w/2,b.y+b.height/2-h/2,w,h],u=a.getAttribute('href');let t0;a.parentNode.appendChild(a);a.classList.add('sel');m.classList.add('con');
requestAnimationFrame(function f(n){t0=t0||n;let k=Math.min(1,(n-t0)/420);k=1-Math.pow(1-k,3);m.setAttribute('viewBox',v.map((x,i)=>x+(t[i]-x)*k).join(' '));if(k<1)requestAnimationFrame(f);else location.href=u})}
for(const m of Q){m.dataset.v=m.getAttribute('viewBox');m.onclick=e=>{const a=e.target.closest('a');if(!a||e.metaKey||e.ctrlKey||e.shiftKey||m.classList.contains('con')||matchMedia('(prefers-reduced-motion:reduce)').matches)return;e.preventDefault();ir(m,a)}}
// Al volver atrás el mapa tiene que estar entero otra vez.
addEventListener('pageshow',()=>{for(const m of Q){m.setAttribute('viewBox',m.dataset.v);m.classList.remove('con','llega');const s=m.querySelector('.sel');if(s)s.classList.remove('sel')}});
function ver(k){const d=D[k],g=k=='gasto',x=A.map(a=>d.v[a.dataset.c]),lo=Math.min(...x),hi=Math.max(...x),p=Math.max((hi-lo)/5,g?1:.1),f=v=>g?v+'%':v.toFixed(1)+'%';
for(const a of A){const c=a.dataset.c,v=d.v[c],e=M.querySelector('text[data-c="'+c+'"]');let t=Math.min(4,Math.floor((v-lo)/p));if(!d.m)t=4-t;
a.firstChild.setAttribute('fill','var(--m'+(t+1)+')');a.setAttribute('href',a.getAttribute('href').split('#')[0]+(g?'':'#resultados'));a.setAttribute('aria-label',a.dataset.n+': '+f(v));
if(e){e.textContent=v<100?Math.min(99,Math.round(v)):100;e.setAttribute('class',t>2?'osc':'')}}
$('mt').textContent=d.h;$('ms').textContent=d.s;$('e0').textContent=(g?'Gastó menos':'Peor')+' ('+f(d.m?lo:hi)+')';$('e1').textContent=(g?'Gastó más':'Mejor')+' ('+f(d.m?hi:lo)+')';
const n=$('mn');n.hidden=g;if(!g){const N={'15':'Lima Metropolitana','15R':'Lima Provincias'};for(const a of A)N[a.dataset.c]=N[a.dataset.c]||a.dataset.n;
$('ml').innerHTML=Object.entries(d.v).sort((a,b)=>d.m?b[1]-a[1]:a[1]-b[1]).map(([c,v],i)=>'<li class="t"><span><span class="puesto">'+(i+1)+'</span>'+N[c]+'</span><span class="n">'+f(v)+'</span></li>').join('');$('mu').href=d.u}
for(const b of O.children)b.setAttribute('aria-pressed',b.dataset.k==k)}
if(O){O.hidden=false;O.onclick=e=>{const k=e.target.dataset.k;if(k)ver(k)}}
