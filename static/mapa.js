const $=i=>document.getElementById(i),Q=document.querySelectorAll('.mapa'),M=$('pe'),A=M?[...M.querySelectorAll('a')]:[],O=$('mo');
// Cada mapa guarda su encuadre completo (B) y el actual (V): [x, y, ancho, alto].
function pon(m,v){const B=m.B;v[2]=Math.min(B[2],Math.max(B[2]/10,v[2]));v[3]=v[2]*B[3]/B[2];v[0]=Math.min(B[0]+B[2]-v[2],Math.max(B[0],v[0]));v[1]=Math.min(B[1]+B[3]-v[3],Math.max(B[1],v[1]));
m.V=v;m.setAttribute('viewBox',v.join(' '));m.style.setProperty('--k',v[2]/B[2]);const z=v[2]<B[2]*.99;m.classList.toggle('zoom',z);if(m.R)m.R.hidden=!z}
// Punto del dibujo que está bajo una posición de la pantalla.
function pt(m,x,y,v){const r=m.getBoundingClientRect();return[v[0]+(x-r.left)/r.width*v[2],v[1]+(y-r.top)/r.height*v[3]]}
// Acerca o aleja dejando quieto el punto (x, y) de la pantalla; sin punto, el centro.
function zoom(m,f,x,y){const r=m.getBoundingClientRect(),v=m.V;if(x==null){x=r.left+r.width/2;y=r.top+r.height/2}const p=pt(m,x,y,v),w=Math.min(m.B[2],Math.max(m.B[2]/10,v[2]*f)),h=w*m.B[3]/m.B[2];pon(m,[p[0]-(x-r.left)/r.width*w,p[1]-(y-r.top)/r.height*h,w,h])}
function suave(m,f){const a=m.V.slice(),t=m.V.slice();const w=Math.min(m.B[2],Math.max(m.B[2]/10,a[2]*f)),h=w*m.B[3]/m.B[2];t[0]=a[0]+(a[2]-w)/2;t[1]=a[1]+(a[3]-h)/2;t[2]=w;t[3]=h;if(f==0){t.splice(0,4,...m.B)}let t0;requestAnimationFrame(function g(n){t0=t0||n;let k=Math.min(1,(n-t0)/220);k=1-Math.pow(1-k,3);pon(m,a.map((x,i)=>x+(t[i]-x)*k));if(k<1)requestAnimationFrame(g)})}
// Tocar una zona: el mapa se acerca a ella y recién entonces abre su página.
function ir(m,a){const v=m.V.slice(),b=a.getBBox(),r=m.B[2]/m.B[3];let w=Math.max(b.width*1.6,m.B[2]/10),h=b.height*1.6;if(w/h>r)h=w/r;else w=h*r;if(w>v[2]){w=v[2];h=v[3]}
const t=[b.x+b.width/2-w/2,b.y+b.height/2-h/2,w,h],u=a.getAttribute('href');let t0;a.parentNode.appendChild(a);a.classList.add('sel');m.classList.add('con');
requestAnimationFrame(function f(n){t0=t0||n;let k=Math.min(1,(n-t0)/420);k=1-Math.pow(1-k,3);m.setAttribute('viewBox',v.map((x,i)=>x+(t[i]-x)*k).join(' '));if(k<1)requestAnimationFrame(f);else location.href=u})}
const dd=t=>Math.hypot(t[0].clientX-t[1].clientX,t[0].clientY-t[1].clientY),mm=t=>[(t[0].clientX+t[1].clientX)/2,(t[0].clientY+t[1].clientY)/2];
for(const m of Q){m.B=m.getAttribute('viewBox').split(' ').map(Number);m.V=m.B.slice();
// Botones para acercar y alejar, y uno para volver a ver todo.
const c=document.createElement('div'),e=document.createElement('div');e.className='mz';m.before(e);e.append(m,c);c.className='mc';const I=d=>'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+d+'"/></svg>';
// Íconos de Lucide: plus, minus y maximize (encajar el mapa completo).
c.innerHTML='<button aria-label="Acercar el mapa">'+I('M5 12h14M12 5v14')+'</button><button aria-label="Alejar el mapa">'+I('M5 12h14')+'</button><button aria-label="Ver el mapa completo" title="Ver el mapa completo" hidden>'+I('M8 3H5a2 2 0 0 0-2 2v3M21 8V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3M16 21h3a2 2 0 0 0 2-2v-3')+'</button>';
const[b1,b2,b3]=c.children;m.R=b3;b1.onclick=()=>suave(m,.5);b2.onclick=()=>suave(m,2);b3.onclick=()=>suave(m,0);
let T=null,mv=0;
// Dos dedos acercan; con el mapa acercado, un dedo lo mueve. Sin acercar, un dedo sigue bajando la página.
m.addEventListener('touchstart',e=>{const t=e.touches;mv=0;if(t.length==2){e.preventDefault();const c=mm(t);T={d:dd(t),v:m.V.slice(),p:pt(m,c[0],c[1],m.V)}}else if(m.classList.contains('zoom'))T={x:t[0].clientX,y:t[0].clientY,v:m.V.slice()};else T=null},{passive:false});
m.addEventListener('touchmove',e=>{const t=e.touches,r=m.getBoundingClientRect();if(!T)return;if(t.length==2&&T.d){e.preventDefault();mv=1;const c=mm(t),w=Math.min(m.B[2],Math.max(m.B[2]/10,T.v[2]*T.d/dd(t))),h=w*m.B[3]/m.B[2];pon(m,[T.p[0]-(c[0]-r.left)/r.width*w,T.p[1]-(c[1]-r.top)/r.height*h,w,h])}
else if(t.length==1&&T.v&&!T.d){e.preventDefault();const dx=t[0].clientX-T.x,dy=t[0].clientY-T.y;if(Math.hypot(dx,dy)>6)mv=1;pon(m,[T.v[0]-dx/r.width*T.v[2],T.v[1]-dy/r.height*T.v[3],T.v[2],T.v[3]])}},{passive:false});
m.addEventListener('touchend',e=>{const t=e.touches;T=t.length==1&&m.classList.contains('zoom')?{x:t[0].clientX,y:t[0].clientY,v:m.V.slice()}:null});
// Con ratón: arrastrar cuando está acercado; la rueda acerca (con Ctrl o el gesto del panel táctil si no lo está).
m.addEventListener('mousedown',e=>{mv=0;if(!m.classList.contains('zoom'))return;const s={x:e.clientX,y:e.clientY,v:m.V.slice()},r=m.getBoundingClientRect(),f=e=>{const dx=e.clientX-s.x,dy=e.clientY-s.y;if(Math.hypot(dx,dy)>4)mv=1;pon(m,[s.v[0]-dx/r.width*s.v[2],s.v[1]-dy/r.height*s.v[3],s.v[2],s.v[3]])},g=()=>{removeEventListener('mousemove',f);removeEventListener('mouseup',g)};addEventListener('mousemove',f);addEventListener('mouseup',g);e.preventDefault()});
m.addEventListener('wheel',e=>{if(!e.ctrlKey&&!m.classList.contains('zoom'))return;e.preventDefault();zoom(m,Math.exp(e.deltaY*(e.ctrlKey?.01:.002)),e.clientX,e.clientY)},{passive:false});
m.addEventListener('click',e=>{const a=e.target.closest('a');if(!a)return;if(mv){mv=0;e.preventDefault();return}if(e.metaKey||e.ctrlKey||e.shiftKey||m.classList.contains('con')||matchMedia('(prefers-reduced-motion:reduce)').matches)return;e.preventDefault();ir(m,a)})}
// Al volver atrás el mapa tiene que estar entero otra vez.
addEventListener('pageshow',()=>{for(const m of Q){pon(m,m.B.slice());m.classList.remove('con','llega');const s=m.querySelector('.sel');if(s)s.classList.remove('sel')}});
function ver(k){const d=D[k],g=k=='gasto',x=A.map(a=>d.v[a.dataset.c]),lo=Math.min(...x),hi=Math.max(...x),p=Math.max((hi-lo)/5,g?1:.1),f=v=>g?v+'%':v.toFixed(1)+'%';
for(const a of A){const c=a.dataset.c,v=d.v[c],e=M.querySelector('text[data-c="'+c+'"]');let t=Math.min(4,Math.floor((v-lo)/p));if(!d.m)t=4-t;
a.firstChild.setAttribute('fill','var(--m'+(t+1)+')');a.setAttribute('href',a.getAttribute('href').split('#')[0]+(g?'':'#resultados'));a.setAttribute('aria-label',a.dataset.n+': '+f(v));
if(e){e.textContent=v<100?Math.min(99,Math.round(v)):100;e.setAttribute('class',t>2?'osc':'')}}
$('mt').textContent=d.h;$('ms').textContent=d.s;$('e0').textContent=(g?'Gastó menos':'Peor')+' ('+f(d.m?lo:hi)+')';$('e1').textContent=(g?'Gastó más':'Mejor')+' ('+f(d.m?hi:lo)+')';
const n=$('mn');n.hidden=g;if(!g){const N={'15':'Lima Metropolitana','15R':'Lima Provincias'};for(const a of A)N[a.dataset.c]=N[a.dataset.c]||a.dataset.n;
$('ml').innerHTML=Object.entries(d.v).sort((a,b)=>d.m?b[1]-a[1]:a[1]-b[1]).map(([c,v],i)=>'<li class="t"><span><span class="puesto">'+(i+1)+'</span>'+N[c]+'</span><span class="n">'+f(v)+'</span></li>').join('');$('mu').href=d.u}
for(const b of O.children)b.setAttribute('aria-pressed',b.dataset.k==k)}
if(O){O.hidden=false;O.onclick=e=>{const k=e.target.dataset.k;if(k)ver(k)}}
