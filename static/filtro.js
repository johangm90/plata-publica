const q=document.getElementById('q'),c=document.getElementById('c'),L=[...document.querySelectorAll('[data-q]')];
q.oninput=()=>{const v=q.value.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g,'').trim();let n=0;for(const e of L){const s=e.dataset.q.includes(v);e.hidden=!s;n+=s}c.textContent=n?(v?n+(n==1?' coincide':' coinciden'):''):'Nada coincide con esa búsqueda. Prueba con otra palabra.'};
const h=decodeURIComponent(location.hash);if(h.startsWith('#q=')){q.value=h.slice(3);q.oninput();q.scrollIntoView()}
