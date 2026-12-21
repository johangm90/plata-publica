// Buscador de la página de obras de una región: busca entre todas sus obras. La lista
// completa (todas.txt) se baja recién cuando alguien escribe. Los textos vienen en TX.
const q=document.getElementById('q'),c=document.getElementById('c'),R=document.getElementById('res'),A=document.getElementById('top');let I=null,P=null;
const N=s=>s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g,'');
function cargar(){return P=P||fetch('todas.txt').then(r=>{if(!r.ok)throw 0;return r.text()}).then(t=>{I=t.split('\n').filter(Boolean).map(l=>{const a=l.split('|');return{a,k:N(a[0]+' '+a[1]+' '+a[2]+' '+a[4])}});buscar()}).catch(()=>{P=null;c.textContent=TX.error})}
function el(t,k,x){const e=document.createElement(t);if(k)e.className=k;if(x!=null)e.textContent=x;return e}
function fila(a){const li=el('li'),b=el('b'),n=el('a',null,a[1]);n.href=/^https?:/.test(a[3])?a[3]:a[3]+'#q='+a[0];b.append(n);li.append(b,el('p','sub',a[2]),el('p','sub',TX.cuesta+' '+a[5]+'. '+TX.pagado+': '+a[6]+'%.'+(a[7]?' '+TX.avance+': '+a[7]+'%.':'')));
if(a[8]){const f=el('div','fila-chip');f.style.marginTop='.4rem';for(const s of a[8].split(','))f.append(el('span','chip '+(s[0]=='!'?'lento':'reg'),s.replace(/^!/,'')));li.append(f)}
const p=el('p','sub'),m=el('a',null,TX.ficha+' '+a[0]);m.href='https://ofi5.mef.gob.pe/ssi/Ssi/Index?codigo='+encodeURIComponent(a[0])+'&tipo=2';p.append(m);li.append(p);return li}
function buscar(){const v=N(q.value).trim().split(/\s+/).filter(Boolean);R.textContent='';const caja=R.parentNode;
if(!v.length){caja.hidden=true;if(A)A.hidden=false;c.textContent='';return}if(A)A.hidden=true;if(!I){caja.hidden=true;c.textContent=TX.cargando;cargar();return}
const o=I.filter(e=>v.every(w=>e.k.includes(w)));for(const e of o.slice(0,100))R.append(fila(e.a));caja.hidden=!o.length;
c.textContent=o.length?(o.length==1?TX.una:TX.varias.replace('#',o.length.toLocaleString(TX.numeros)))+(o.length>100?' '+TX.muestra:''):TX.nada}
q.addEventListener('input',buscar);
for(const b of document.querySelectorAll('.fil'))b.onclick=()=>{q.value=b.dataset.f;buscar();q.scrollIntoView()};
const h=decodeURIComponent(location.hash);if(h.startsWith('#q=')){q.value=h.slice(3);buscar();q.scrollIntoView()}
