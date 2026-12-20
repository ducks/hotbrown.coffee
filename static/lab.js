function inspect(event) {
  const point = event.target.closest('.plot circle');
  if (point) point.closest('.plot').nextElementSibling.textContent = point.textContent;
}
document.addEventListener('focusin', inspect);
document.addEventListener('pointerover', inspect);
document.addEventListener('click', inspect);

// Keep the plain text log as the sole submitted record.
function setupLog() {
  const trace = document.querySelector('textarea[name=trace]');
  if (!trace || document.querySelector('#reading')) return;
  const panel = document.createElement('fieldset');
  panel.id = 'reading';
  panel.className = 'wide';
  panel.innerHTML = `<legend>Append a reading</legend>
    <label>Elapsed (s)<input type="number" min="0" inputmode="numeric"></label>
    <label>Measured °C<input type="number" step="any" inputmode="decimal"></label>
    <label>Power / fan<input type="text"></label>
    <button type="button">Add row</button><output role="status"></output>`;
  trace.parentElement.before(panel);
  const [time, temp, change] = panel.querySelectorAll('input');
  const message = panel.querySelector('output');
  const append = () => {
    if (!time.value || !time.checkValidity() || (!temp.value && !change.value.trim())) {
      message.textContent = 'Enter elapsed seconds and a temperature or change.';
      return false;
    }
    const row = [time.value, temp.value, change.value.trim()].join(',');
    trace.value = [trace.value.trim(), row].filter(Boolean).join('\n');
    message.textContent = 'Added ' + time.value + ' s';
    time.value = temp.value = change.value = '';
    time.focus();
    return true;
  };
  panel.querySelector('button').onclick = append;
  panel.onkeydown = event => {
    if (event.key === 'Enter') { event.preventDefault(); append(); }
  };
  trace.form.addEventListener('submit', event => {
    if ((time.value || temp.value || change.value) && !append()) event.preventDefault();
  });
}
setupLog();
document.addEventListener('htmx:load', setupLog);

function setupJournal() {
  const tools=document.querySelector('.journal-tools[hidden]');
  if (!tools) return;
  tools.hidden=false;
  const list=document.querySelector('.batch-list');
  const collection=document.getElementById('archive-filter');
  const intro=document.getElementById('historical');
  const filter=tools.querySelector('input'), sort=tools.querySelector('select');
  const buttons=tools.querySelectorAll('button');
  const empty=list.nextElementSibling;
  const wrapper=document.createElement('div');
  wrapper.className='scroll';
  wrapper.hidden=true;
  list.after(wrapper);
  const table=document.createElement('table');
  wrapper.append(table);
  const head=table.createTHead().insertRow();
  const bulk=document.querySelector('.journal .bulk');
  for(const title of [bulk?'Select':'Plot','Record no.','Record / date','Profile or equipment','Total / stop','First crack','Dev. ratio','Green','Roasted','Loss','Access']){
    const th=document.createElement('th');
    th.textContent=title;
    head.append(th);
  }
  const body=table.createTBody();
  const items=Array.from(list.children,(card,index)=>{
    const row=body.insertRow();
    const slot=row.insertCell();
    row.insertCell().textContent=card.querySelector('.roast-number span').textContent;
    const record=row.insertCell();
    const link=document.createElement('a');
    link.href=card.querySelector('a').href;
    link.textContent=card.querySelector('h2').textContent;
    record.append(link,document.createElement('br'),card.querySelector('.record-date').cloneNode(true));
    const status=card.querySelector('.archive-status');
    if(status)record.append(status.cloneNode(true));
    const profile=card.querySelector('strong').textContent;
    row.insertCell().textContent=profile;
    for(const value of card.querySelectorAll('dd,a small')) row.insertCell().textContent=value.textContent;
    return {card,row,slot,profile,index,collection:status?'historical':'current',label:card.querySelector('label'),box:card.querySelector('input'),text:card.innerText.toLowerCase()};
  });
  buttons.forEach((button,i)=>button.onclick=()=>{
    buttons.forEach(b=>b.setAttribute('aria-pressed',String(b===button)));
    list.hidden=!!i;
    wrapper.hidden=!i;
    for(const item of items) if(item.box) (i?item.slot:item.label).prepend(item.box);
  });
  sort.onchange=()=>{
    items.sort((a,b)=>sort.selectedIndex===2?a.profile.localeCompare(b.profile):
      sort.selectedIndex===1?b.index-a.index:a.index-b.index);
    for(const item of items){list.append(item.card);body.append(item.row);}
  };
  const form=list.closest('form');
  const compare=form.querySelector(':scope > .actions button');
  function refresh(){
    const visible=items.filter(i=>!i.card.hidden);
    const selected=visible.filter(i=>i.box?.checked);
    if(compare)compare.textContent='Compare selected'+(selected.length?' ('+selected.length+')':'');
    if(!bulk)return;
    const all=bulk.querySelector('[data-all]');
    all.disabled=!visible.length;
    all.checked=visible.length>0 && visible.length===selected.length;
    all.indeterminate=selected.length>0 && !all.checked;
    bulk.querySelector('output').textContent=selected.length+' selected';
    for(const button of bulk.querySelectorAll('button')){
      button.disabled=!selected.some(i=>needsChange(i,button.dataset.access));
    }
  }
  function needsChange(item,access){
    return (item.card.querySelector('a small').textContent==='Published')!==(access==='public');
  }
  filter.oninput=()=>{
    const term=filter.value.trim().toLowerCase();
    const source=collection?.value || 'all';
    if(intro)intro.hidden=source!=='historical';
    for(const item of items){
      item.card.hidden=item.row.hidden=!item.text.includes(term) || (source!=='all' && source!==item.collection);
      if(item.card.hidden && item.box)item.box.checked=false;
    }
    empty.hidden=items.some(item=>!item.card.hidden);
    refresh();
  };
  if(collection){
    collection.parentElement.hidden=false;
    const applyHash=()=>{
      collection.value=['#historical','#current'].includes(location.hash)?location.hash.slice(1):'all';
      filter.oninput();
    };
    collection.onchange=()=>{
      history.replaceState(null,'',location.pathname+location.search+(collection.value==='all'?'':'#'+collection.value));
      filter.oninput();
    };
    window.addEventListener('hashchange',applyHash);
    applyHash();
  }
  if(bulk){
    bulk.hidden=false;
    const dialog=form.querySelector('dialog');
    const confirm=dialog.querySelector('[name=confirm]');
    dialog.querySelector('[data-cancel]').onclick=()=>dialog.close();
    bulk.querySelector('[data-all]').onchange=e=>{
      for(const item of items)item.box.checked=!item.card.hidden && e.target.checked;
    };
    for(const button of bulk.querySelectorAll('[data-access]')){
      button.onclick=()=>{
        const access=button.dataset.access;
        const affected=items.filter(i=>i.box.checked && needsChange(i,access));
        if(!affected.length)return;
        const count=affected.length;
        dialog.querySelector('h2').textContent='Make '+count+' roast'+(count===1?'':'s')+' '+access+'?';
        dialog.querySelector('p').textContent=access==='public'
          ? 'Visitors can see coffee names, suppliers, origin details, weights and roast curves, and download measurements. Private notes and purchase prices stay hidden. Existing publications stay unchanged.'
          : 'These reports and downloads will leave the live site. Rebuild any static copies separately.';
        dialog.querySelector('ul').replaceChildren(...affected.map(i=>{
          const li=document.createElement('li');
          li.textContent=i.card.querySelector('h2').textContent+' · '+i.card.querySelector('small').textContent;
          return li;
        }));
        confirm.value=access;
        confirm.textContent=button.textContent;
        dialog.showModal();
      };
    }
    form.addEventListener('submit',e=>{
      if(e.submitter!==confirm)return;
      for(const item of items)if(!needsChange(item,confirm.value))item.box.disabled=true;
    });
  }
  form.onchange=refresh;
  refresh();
}
setupJournal();
document.addEventListener('htmx:load',setupJournal);

// Recheck session visibility after back/forward cache restoration.
window.addEventListener('pageshow',e=>{if(e.persisted)location.reload();});
