const $=i=>document.getElementById(i),M=document.querySelector('.mapa[data-ir]'),A=M?[...M.querySelectorAll('a')]:[],O=$('mo');let K='gasto';
// Selección: la región tocada sube al frente, las demás se atenúan y el panel cuenta su dato.
function sel(m,a,h){const g=a.parentNode,p=$(m.dataset.p);for(const x of g.children)x.classList.remove('sel');a.classList.add('sel');g.appendChild(a);m.classList.add('con');p.innerHTML=h;p.classList.remove('in');void p.offsetWidth;p.classList.add('in')}
function nac(a){const d=D[K],g=K=='gasto',c=a.dataset.c,v=d.v[c],x=A.map(b=>d.v[b.dataset.c]),n=x.filter(y=>d.m?y>v:y<v).length+1,t=g?'Gastó <b>S/ '+v+' de cada S/ 100</b> de su presupuesto.':O.querySelector('[aria-pressed=true]').textContent+': <b>'+v.toFixed(1)+'%</b>.';
return '<b class="pn">'+a.dataset.n+'</b><p>'+t+' Puesto '+n+' de '+x.length+(g?' en gasto.':', del mejor al peor.')+'</p><a class="boton" href="'+a.getAttribute('href')+'">Ver '+a.dataset.n+'</a>'}
for(const m of document.querySelectorAll('.mapa'))m.onclick=e=>{const a=e.target.closest('a');if(!a)return;if(m.dataset.ir!=null&&a.classList.contains('sel'))return;e.preventDefault();sel(m,a,m.dataset.ir!=null?nac(a):$('pv-'+a.dataset.c).innerHTML)};
function ver(k){K=k;const d=D[k],g=k=='gasto',x=A.map(a=>d.v[a.dataset.c]),lo=Math.min(...x),hi=Math.max(...x),p=Math.max((hi-lo)/5,g?1:.1),f=v=>g?v+'%':v.toFixed(1)+'%';
for(const a of A){const c=a.dataset.c,v=d.v[c],e=M.querySelector('text[data-c="'+c+'"]');let t=Math.min(4,Math.floor((v-lo)/p));if(!d.m)t=4-t;
a.firstChild.setAttribute('fill','var(--m'+(t+1)+')');a.setAttribute('href',a.getAttribute('href').split('#')[0]+(g?'':'#resultados'));a.setAttribute('aria-label',a.dataset.n+': '+f(v));
if(e){e.textContent=v<100?Math.min(99,Math.round(v)):100;e.setAttribute('class',t>2?'osc':'')}}
$('mt').textContent=d.h;$('ms').textContent=d.s;$('e0').textContent=(g?'Gastó menos':'Peor')+' ('+f(d.m?lo:hi)+')';$('e1').textContent=(g?'Gastó más':'Mejor')+' ('+f(d.m?hi:lo)+')';
const s=M.querySelector('a.sel');if(s)sel(M,s,nac(s));
const n=$('mn');n.hidden=g;if(!g){const N={'15':'Lima Metropolitana','15R':'Lima Provincias'};for(const a of A)N[a.dataset.c]=N[a.dataset.c]||a.dataset.n;
$('ml').innerHTML=Object.entries(d.v).sort((a,b)=>d.m?b[1]-a[1]:a[1]-b[1]).map(([c,v],i)=>'<li class="t"><span><span class="puesto">'+(i+1)+'</span>'+N[c]+'</span><span class="n">'+f(v)+'</span></li>').join('');$('mu').href=d.u}
for(const b of O.children)b.setAttribute('aria-pressed',b.dataset.k==k)}
if(O){O.hidden=false;O.onclick=e=>{const k=e.target.dataset.k;if(k)ver(k)}}
