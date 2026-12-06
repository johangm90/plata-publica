const $=i=>document.getElementById(i),A=[...document.querySelectorAll('.mapa a')],O=$('mo');
function ver(k){const d=D[k],g=k=='gasto',x=A.map(a=>d.v[a.dataset.c]),lo=Math.min(...x),hi=Math.max(...x),p=Math.max((hi-lo)/5,g?1:.1),f=v=>g?v+'%':v.toFixed(1)+'%';
for(const a of A){const c=a.dataset.c,v=d.v[c],e=document.querySelector('.mapa text[data-c="'+c+'"]');let t=Math.min(4,Math.floor((v-lo)/p));if(!d.m)t=4-t;
a.firstChild.setAttribute('fill','var(--m'+(t+1)+')');a.setAttribute('href',a.getAttribute('href').split('#')[0]+(g?'':'#resultados'));a.setAttribute('aria-label',a.dataset.n+': '+f(v));
if(e){e.textContent=v<100?Math.min(99,Math.round(v)):100;e.setAttribute('class',t>2?'osc':'')}}
$('mt').textContent=d.h;$('ms').textContent=d.s;$('e0').textContent=(g?'Gastó menos':'Peor')+' ('+f(d.m?lo:hi)+')';$('e1').textContent=(g?'Gastó más':'Mejor')+' ('+f(d.m?hi:lo)+')';
const n=$('mn');n.hidden=g;if(!g){const N={'15':'Lima Metropolitana','15R':'Lima Provincias'};for(const a of A)N[a.dataset.c]=N[a.dataset.c]||a.dataset.n;
$('ml').innerHTML=Object.entries(d.v).sort((a,b)=>d.m?b[1]-a[1]:a[1]-b[1]).map(([c,v],i)=>'<li class="t"><span><span class="puesto">'+(i+1)+'</span>'+N[c]+'</span><span class="n">'+f(v)+'</span></li>').join('');$('mu').href=d.u}
for(const b of O.children)b.setAttribute('aria-pressed',b.dataset.k==k)}
O.hidden=false;O.onclick=e=>{const k=e.target.dataset.k;if(k)ver(k)};
