// Independent scales prevent a fan setting or a large RoR spike from rescaling temperature.
(() => {
  const colors = ['#ff8652','#7ddbd4','#ffe39c','#a6baff','#ff97d0','#91d58a',
    '#d4a8ff','#ffbebe','#b4e6ff','#edff86','#ffc58c','#f4f1e8'];
  const NS = 'http://www.w3.org/2000/svg';
  function element(parent, name, text = '') {
    const e = document.createElement(name);
    e.textContent = text;
    parent.append(e);
    return e;
  }
  function draw(parent, tag, attrs, text = '') {
    const s = document.createElementNS(NS, tag);
    for (const [k,v] of Object.entries(attrs)) s.setAttribute(k, v);
    s.textContent = text;
    parent.append(s);
    return s;
  }
  function init(panel) {
    if (panel.childElementCount) return;
    const wrapper = panel.closest('.scope');
    const anchor = wrapper.dataset.align;
    const series = Array.from(wrapper.querySelectorAll('template'), (el,i) => {
      const r = JSON.parse(el.content.textContent);
      return {...r, number:el.dataset.number, caption:el.dataset.label, offset:r.events[anchor], color:colors[i]};
    });
    const controls = element(panel,'fieldset');
    for(const r of series){
      const repeated = series.some(other=>other!==r && other.caption===r.caption);
      const id = 'Roast '+r.number;
      r.label = repeated ? r.caption+' · '+id : r.caption;
    }
    element(controls,'legend','Sensor channels');
    const charts = element(panel,'div');
    const labels = {charge:'Start',turn:'Turn',turn_proxy:'Min*',yellow:'Yellow',first:'1C',second:'2C',drop:'Drop'};
    const channels = new Map();
    let left=0,right=1;
    const times = new Set();
    for (const r of series) {
      for(const [name,unit] of Object.entries(r.units)){
        const key = JSON.stringify([name,unit]);
        if(!channels.has(key)) channels.set(key,{name,unit});
      }
      for(const v of [...r.samples.map(p=>p.ms), ...Object.values(r.events)]) {
        if(v===null)continue;
        left=Math.min(left,v-r.offset);
        right=Math.max(right,v-r.offset);
      }
      for(const p of r.samples) if(p.ms!==null) times.add(p.ms-r.offset);
    }
    const timeline = [...times].sort((a,b)=>a-b);
    const priority = ['Bean','RoR','Environment','Inlet','Drum','Target','Heater','Fan','Airflow','Drum speed'];
    const rank = s => priority.includes(s)?priority.indexOf(s):99;
    const ordered = [...channels.values()].sort((a,b)=>rank(a.name)-rank(b.name));
    const extras = document.createElement('details');
    element(extras,'summary','Additional channels');
    for (const c of ordered) {
      const label = element(rank(c.name)<10 ? controls : extras,'label');
      c.box = element(label,'input');
      c.box.type = 'checkbox';
      c.box.checked = c.name==='Bean' || (series.length===1 && c.name==='RoR') || (!ordered.some(x=>x.name==='Bean') && c===ordered[0]);
      c.box.onchange=render;
      label.append(' '+c.name+(c.unit==='source'?'':' · '+c.unit));
    }
    if (extras.childElementCount > 1) controls.append(extras);
    const inspector = element(panel,'div');
    inspector.className='inspector';
    const range = element(element(inspector,'label','Inspect samples'),'input');
    range.type='range'; range.min=0;range.max=timeline.length-1;range.value=0;
    const output=element(inspector,'output');
    let width, span;
    const x=v=>70+(v-left)*span/(right-left);
    const fmt=v=>Number(v.toFixed(3)).toString();
    function inspect(i) {
      range.value=i;
      const t=timeline[i];
      for(const line of charts.querySelectorAll('.cursor')){
        line.setAttribute('x1',x(t));line.setAttribute('x2',x(t));
      }
      output.replaceChildren();
      element(output,'strong',fmt(t/1000)+' s relative to '+(anchor==='first'?'first crack':anchor));
      for(const r of series) {
        let nearest=Infinity;
        const timed=r.samples.filter(p=>p.ms!==null);
        for(const p of timed) nearest=Math.min(nearest,Math.abs(p.ms-r.offset-t));
        if(!timed.length)continue;
        const at=timed.find(p=>Math.abs(p.ms-r.offset-t)===nearest).ms;
        r.samples.forEach((p,n)=>{
          if(p.ms!==at)return;
          const values = ordered.filter(c=>c.box.checked && r.units[c.name]===c.unit)
            .map(c=>c.name+' '+(p.values[c.name]??'—')+' '+c.unit);
          element(output,'div',r.label+' / #'+n+' · '+fmt((p.ms-r.offset)/1000)+' s'+(nearest?' (nearest)':'')+' · '+values.join(' · '));
        });
      }
    }
    range.oninput=()=>inspect(+range.value);
    function render() {
      width=Math.max(360,Math.min(940,Math.round(panel.clientWidth)));
      span=width-100;
      charts.replaceChildren();
      const scales=[];
      const traces=[];
      for(const c of ordered.filter(ch=>ch.box.checked)){
        const scale={min:Infinity,max:-Infinity,name:c.name,unit:c.unit};
        for(const r of series){
          if(r.units[c.name]!==c.unit)continue;
          let found=false;
          for(const p of r.samples){
            const v=p.values[c.name];
            if(!Number.isFinite(v)||p.ms===null)continue;
            found=true;
            scale.min=Math.min(scale.min,v);
            scale.max=Math.max(scale.max,v);
          }
          if(found){
            const n=traces.length;
            const color=colors[n] || 'hsl('+Math.round(n*137.508%360)+',80%,73%)';
            traces.push({r,c,scale,color});
          }
        }
        if(Number.isFinite(scale.min)){
          const pad=(scale.max-scale.min)*.05||1;
          scale.min-=pad;
          scale.max+=pad;
          scales.push(scale);
        }
      }
      if(traces.length){
        const group=series.filter(r=>traces.some(t=>t.r===r));
        span=width-(scales.length>1?140:100);
        const height=255+52*group.length;
        const wrap=element(charts,'div');wrap.className='trace';
        const svg=draw(wrap,'svg',{viewBox:'0 0 '+width+' '+height,role:'img',
          'aria-label':scales.map(s=>s.name).join(', ')+' by elapsed seconds'});
        const end=70+span;
        const tick=v=>Number(v.toPrecision(4)).toString();
        for(let i=0;i<=4;i++){
          const py=214-170*i/4;
          draw(svg,'path',{d:'M70 '+py+'H'+end,stroke:'#4a4942'});
          scales.slice(0,2).forEach((s,j)=>{
            draw(svg,'text',{x:j?end+7:63,y:py+5,'text-anchor':j?'start':'end'},
              tick(s.min+(s.max-s.min)*i/4));
          });
          const t=left+(right-left)*i/4;
          draw(svg,'text',{x:x(t),y:237,'text-anchor':'middle'},tick(t/1000));
        }
        draw(svg,'text',{x:70,y:24},'SECONDS FROM '+(anchor==='first'?'FIRST CRACK':anchor.toUpperCase()));
        for(const {r,c,scale,color} of traces){
          const y=v=>214-(v-scale.min)*170/(scale.max-scale.min);
          let line='',move=true;
          for(const p of r.samples){
            const v=p.values[c.name];
            if(!Number.isFinite(v)||p.ms===null){move=true;continue;}
            const px=x(p.ms-r.offset),py=y(v);
            line+=(move?'M':'L')+px+' '+py;
            if(move)draw(svg,'circle',{cx:px,cy:py,r:2,fill:color});
            move=false;
          }
          draw(svg,'path',{class:'curve',d:line,stroke:color,'stroke-width':2,fill:'none'});
        }
        group.forEach((r,i)=>{
          const base=285+52*i;
          const eventColor=traces.find(t=>t.r===r).color;
          const caption=draw(svg,'text',{x:12,y:base-20,fill:eventColor},r.label);
          if(caption.getComputedTextLength()>width-24){
            let short=r.label;
            while(short.length && caption.getComputedTextLength()>width-24){
              short=short.slice(0,-1);
              caption.textContent=short+'…';
            }
            draw(caption,'title',{},r.label);
          }
          draw(svg,'path',{d:'M70 '+(base-5)+'H'+end,stroke:eventColor,opacity:.45});
          let prev=-80;
          for(const [key,ms] of Object.entries(r.events).sort((a,b)=>a[1]-b[1])){
            if(!labels[key]) continue;
            const px=x(ms-r.offset);
            const marker=draw(svg,'path',{d:'M'+px+' 39V214',stroke:eventColor,'stroke-dasharray':'3 5',opacity:group.length===1?.65:.25});
            draw(marker,'title',{},r.label+' · '+labels[key]+' · '+ms+' ms');
            draw(svg,'rect',{x:px-2,y:base-12,width:4,height:14,fill:eventColor});
            if(px-prev>45){
              draw(svg,'text',{x:px,y:base+10,fill:eventColor,'text-anchor':'middle'},labels[key]);
              prev=px;
            }
          }
        });
        draw(svg,'line',{class:'cursor',y1:35,y2:216,stroke:'white'});
        svg.onpointermove=svg.onclick=e=>{
          const px=(e.clientX-svg.getBoundingClientRect().left)*width/svg.getBoundingClientRect().width;
          const t=left+(px-70)*(right-left)/span;
          let i=0;
          while(i+1<timeline.length && Math.abs(timeline[i+1]-t)<Math.abs(timeline[i]-t))i++;
          inspect(i);
        };
        for(const {r,c,scale,color} of traces) {
          const label=element(charts,'div');
          label.className='inspect-line';
          const swatch=draw(label,'svg',{width:22,height:12,'aria-hidden':'true'});
          draw(swatch,'path',{d:'M0 6H16',stroke:color,'stroke-width':4});
          const axis=['Left','Right'][scales.indexOf(scale)] || (fmt(scale.min)+' to '+fmt(scale.max));
          label.append(c.name+' · '+axis+' · '+c.unit+(series.length>1?' · '+r.label+(r.profile && r.profile!==r.label?' · '+r.profile:''):''));
        }
      }
      if(!charts.childElementCount) element(charts,'p','Select a channel to draw a curve.');
      inspect(+range.value);
    }
    render();
    const resize = new ResizeObserver(() => {
      if (Math.max(360, Math.min(940,Math.round(panel.clientWidth))) !== width) render();
    });
    resize.observe(panel);
  }
  const setup=()=>{
    document.querySelectorAll('.instruments').forEach(init);
    for (const [selector,title] of [['.measurements','Events, coffee & downloads'],['.editor','Notes, tasting & publication']]) {
      const node=document.querySelector(selector);
      if (!node) continue;
      const parent=node.parentElement;
      if (!phone.matches) {
        if (parent.hasAttribute('data-compact')) parent.replaceWith(node);
        continue;
      }
      if (parent.tagName==='DETAILS') continue;
      const details=document.createElement('details');
      details.dataset.compact='';
      details.open=!!document.querySelector('.expand input:checked');
      element(details,'summary',title);
      node.before(details);
      details.append(node);
    }
  };
  const phone=matchMedia('(max-width: 780px)');
  phone.addEventListener('change',setup);
  document.addEventListener('change',e=>{
    if(e.target.matches('.expand input')){
      document.querySelectorAll('details[data-compact]').forEach(d=>d.open=e.target.checked);
    }
  });
  document.addEventListener('htmx:load',setup);
  setup();
})();
