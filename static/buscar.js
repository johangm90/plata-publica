// Buscador de la portada: el índice (buscar.txt) se baja recién cuando alguien va a escribir.
const b=document.getElementById('b'),R=document.getElementById('br'),bc=document.getElementById('bc');let I=null,P=null;
const N=s=>s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g,'');
const T={r:'Región',p:'Provincia',m:'Municipalidad',o:'Obra',e:'Empresa'};
function cargar(){return P=P||fetch('buscar.txt').then(r=>{if(!r.ok)throw 0;return r.text()}).then(t=>{I=t.split('\n').filter(Boolean).map(l=>{const a=l.split('|');return{t:a[0],n:a[1],d:a[2],u:a[3],k:N(a[1]),x:N(a[2])}});buscar()}).catch(()=>{P=null;bc.textContent='No se pudo cargar el buscador. Revisa tu conexión y vuelve a intentar.'})}
function buscar(){const v=N(b.value).trim().split(/\s+/).filter(Boolean);R.textContent='';if(!v.length||!I){R.hidden=true;if(I||!v.length)bc.textContent='';else bc.textContent='Cargando…';return}
// Primero lo que empieza con lo escrito, luego lo que lo tiene en el nombre, al final lo que coincide por el lugar.
const s=[[],[],[]];for(const e of I){if(!v.every(w=>e.k.includes(w)||e.x.includes(w)))continue;s[e.k.startsWith(v[0])&&v.every(w=>e.k.includes(w))?0:v.every(w=>e.k.includes(w))?1:2].push(e)}
const o=s[0].concat(s[1],s[2]);for(const e of o.slice(0,8)){const li=document.createElement('li'),a=document.createElement('a'),n=document.createElement('b'),d=document.createElement('span');a.href=e.u;n.textContent=e.n;d.textContent=T[e.t]+(e.d?' · '+e.d:'');a.append(n,d);li.append(a);R.append(li)}
R.hidden=!o.length;bc.textContent=o.length?(o.length>8?'Se muestran 8 de #. Escribe más para afinar.'.replace('#',o.length):''):'Nada coincide. Prueba con el nombre del distrito, de la obra o de la empresa.'}
b.addEventListener('focus',cargar);b.addEventListener('input',()=>{cargar();buscar()});
b.addEventListener('keydown',e=>{if(e.key=='Enter'){const a=R.querySelector('a');if(a)location.href=a.href}});
if(location.hash=='#b')b.focus();
