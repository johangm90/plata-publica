const q=document.getElementById('q'),c=document.getElementById('c'),L=[...document.querySelectorAll('[data-q]')],N=s=>s.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g,'');let K=null;
// Busca en lo que se ve de cada fila y en su data-q (códigos y claves que no se muestran).
q.oninput=()=>{K=K||L.map(e=>N(e.dataset.q+' '+e.textContent));const v=N(q.value).trim().split(/\s+/).filter(Boolean);let n=0;L.forEach((e,i)=>{const s=v.every(w=>K[i].includes(w));e.hidden=!s;n+=s});c.textContent=n?(v.length?(n==1?'1 coincide':'# coinciden').replace('#',n):''):'Nada coincide con esa búsqueda. Prueba con otra palabra.'};
const h=decodeURIComponent(location.hash);if(h.startsWith('#q=')){q.value=h.slice(3);q.oninput();q.scrollIntoView()}
