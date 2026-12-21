const icon = name => `<ui-icon name="${name}"></ui-icon>`;
customElements.define('ui-icon', class extends HTMLElement {
  static get observedAttributes(){return ['name']}
  attributeChangedCallback(_,old,name) {
    this.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`;
  }
});
customElements.define('theme-switch', class extends HTMLElement {
  connectedCallback(){
    const modes = {auto:'monitor', light:'sun', dark:'moon'};
    this.innerHTML = `<button class="toggle" aria-expanded="false" aria-controls="themes">
      <ui-icon></ui-icon><span></span>${icon('chevron-down')}</button>
      <div id="themes" role="group" aria-label="Website theme" hidden>
        ${Object.entries(modes).map(([mode,symbol]) =>
          `<button data-mode="${mode}">${icon(symbol)}${mode}${icon('check')}</button>`).join('')}
      </div>`;
    const toggle = this.firstElementChild, options = this.lastElementChild;
    const render = () => {
      toggle.firstElementChild.setAttribute('name', modes[themeMode]);
      toggle.querySelector('span').textContent = themeMode;
      toggle.setAttribute('aria-label', 'Website theme: ' + themeMode);
      for(const button of options.children)
        button.setAttribute('aria-pressed', button.dataset.mode === themeMode);
    };
    const close = () => {
      options.hidden = true;
      toggle.setAttribute('aria-expanded', false);
    };
    toggle.onclick = () => {
      options.hidden = !options.hidden;
      toggle.setAttribute('aria-expanded', !options.hidden);
    };
    options.onclick = e => {
      const choice = e.target.closest('button');
      if (!choice) return;
      themeMode = choice.dataset.mode;
      try { localStorage.setItem('splice.theme', themeMode); } catch {}
      applyTheme();
      render();
      close();
      toggle.focus({preventScroll:true});
    };
    this.onkeydown = e => {
      if(e.key === 'Escape'){close();toggle.focus()}
      if(e.key === 'ArrowDown' || e.key === 'ArrowUp'){
        e.preventDefault();
        if(options.hidden) toggle.click();
        const buttons = [...options.children];
        const i = buttons.indexOf(document.activeElement);
        buttons[i < 0 ? Object.keys(modes).indexOf(themeMode) :
          (i + (e.key === 'ArrowDown' ? 1 : 2)) % buttons.length].focus();
      }
    };
    document.addEventListener('click', e => {if(!e.composedPath().includes(this))close()});
    this.onfocusout = e => {if(e.relatedTarget && !this.contains(e.relatedTarget))close()};
    render();
  }
});
customElements.define('splice-logo', class extends HTMLElement {
  connectedCallback(){
    this.innerHTML='<svg viewBox="0 0 29 30" fill="currentColor" aria-hidden="true"><path d="M0 11 7 1H29L22 11H12L8 15H0ZM29 15H21L17 19H7L0 29H22L29 19Z"/></svg>';
  }
});
customElements.define('download-link', class extends HTMLElement {
  connectedCallback(){
    this.innerHTML=`<a class="btn yellow" href="https://github.com/splice-edit/splice-edit.github.io/releases/latest/download/Splice.exe"><svg viewBox="0 0 22 22" fill="currentColor" aria-hidden="true"><path d="M1 1h9v9H1zm11 0h9v9h-9zM1 12h9v9H1zm11 0h9v9h-9z"/></svg>Download for Windows</a>`;
  }
});
customElements.define('feature-tile', class extends HTMLElement {
  connectedCallback(){
    const description=this.textContent;
    this.innerHTML=icon(this.getAttribute('icon'))+'<h3></h3><p></p>';
    this.querySelector('h3').textContent=this.getAttribute('heading');
    this.querySelector('p').textContent=description;
  }
});
customElements.define('faq-item',class extends HTMLElement {
  connectedCallback(){
    const answer=[...this.childNodes];
    this.innerHTML=`<h3><button aria-expanded="false"><span></span>${icon('plus')}</button></h3><div inert><div><p></p></div></div>`;
    this.querySelector('span').textContent=this.getAttribute('question');
    this.querySelector('p').append(...answer);
    const btn=this.querySelector('button');
    btn.onclick=()=>{
      const open=btn.getAttribute('aria-expanded')==='false';
      btn.setAttribute('aria-expanded',open);
      this.lastElementChild.toggleAttribute('inert',!open);
      this.toggleAttribute('open',open);
    };
  }
});
// Match the stable release used by both download buttons. Keep generic
// labels when GitHub is unavailable instead of advertising an older build.
async function updateReleaseDetails(){
  try {
    const response=await fetch('https://api.github.com/repos/splice-edit/splice-edit.github.io/releases/latest',{
      cache:'no-cache', signal:AbortSignal.timeout(8000)
    });
    if(!response.ok) return;
    const release=await response.json();
    const asset=release.assets?.find(a=>a.name==='Splice.exe' && a.state==='uploaded');
    if(!asset || !Number.isSafeInteger(asset.size) || asset.size<=0 || !release.tag_name) return;
    const version=release.tag_name.replace(/^v(?=\d)/i,'');
    const size=asset.size>=1048576
      ? (asset.size/1048576).toFixed(1)+' MiB'
      : (asset.size/1024).toFixed(1)+' KiB';
    document.querySelectorAll('[data-version]').forEach(el=>el.textContent='Version '+version);
    document.querySelectorAll('[data-size]').forEach(el=>el.textContent=size);
    document.querySelector('[data-size-note]').textContent='Splice.exe is '+size+'. ';
  } catch {
    // The download links work independently of this request.
  }
}
updateReleaseDetails();

const menu=document.querySelector('#menu');
const menuState=open=>{
  menu.setAttribute('aria-expanded',open);
  menu.firstElementChild.setAttribute('name',open?'x':'menu');
  document.querySelector('nav').classList.toggle('open',open);
};
menu.onclick=()=>menuState(menu.getAttribute('aria-expanded')==='false');
document.addEventListener('click',e=>{if(menu.getAttribute("aria-expanded")==="true" && !e.composedPath().includes(menu))menuState(false)});
document.addEventListener('keydown',e=>{if(e.key==='Escape')menuState(false)});

customElements.define('splice-demo', class extends HTMLElement {
  connectedCallback(){
    const control=(name,label)=>`<button class="${name}" aria-label="${label}" title="${label}">${icon(name)}</button>`;
    const range=(name,label,value)=>`<input type="range" class="${name}" aria-label="${label}" min="0" max="600" value="${value}">`;
    this.innerHTML=`
      <div class="screen">
        ${landscape()}
        <span class="live">${icon('film')} Alpine glow.mp4</span>
        <button class="bigplay" aria-label="Play preview">${icon('play')}</button>
      </div>
      <div class="controls">
        <div class="readout"><output></output><span>00:20.00</span></div>
        <div class="buttons">${control('step-back','Previous frame')}${control('play','Play preview')}${control('step-forward','Next frame')}</div>
        <div class="tools">${control('refresh-cw','Reset trim')}${control('maximize','Expand preview')}</div>
      </div>
      <div class="timeline">
        <div class="ticks"></div>
        <div class="frames"></div><div class="selection"></div><div class="needle"></div>
        ${range('scrub','Preview position',226)}${range('start','Trim start',61)}${range('end','Trim end',520)}
      </div>`;
    const get=q=>this.querySelector(q);
    const start=get('.start'),end=get('.end'),scrub=get('.scrub'),view=get('.art');
    // Rasterize the artwork once for the thumbnail strip.
    const thumbs=get('.frames');
    const img=new Image();
    img.onload=()=>{
      const canvas=document.createElement('canvas');
      canvas.width=150;canvas.height=100;
      canvas.getContext('2d').drawImage(img,0,0,150,100);
      const src=canvas.toDataURL();
      for(let i=0;i<10;i++){
        const slide=new Image();
        slide.alt='';slide.src=src;
        slide.style.objectPosition=(10*i)+'%';
        slide.style.filter='hue-rotate('+(i-5)*5+'deg) brightness('+(1-Math.abs(i-4)*.065)+')';
        thumbs.append(slide);
      }
    };
    img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(view.outerHTML.replace('viewBox=', 'width="1000" height="562" viewBox='));
    const stamp=f=>'00:'+String(Math.floor(f/30)).padStart(2,'0')+'.'+String(Math.floor(f%30*100/30)).padStart(2,'0');
    const set=(el,n)=>{el.value=n;el.setAttribute('aria-valuetext',stamp(+el.value))};
    const seek=frame=>{
      const f=Math.max(+start.value,Math.min(+end.value,Math.round(frame)));
      set(scrub,f);
      get('output').textContent=stamp(f);
      this.style.setProperty('--at',f/6+'%');
      view.style.transform='scale('+(1.02+f/4800)+') translateX('+(f/300)+'%)';
      get('.birds').setAttribute('transform','translate('+f*.35+' '+(-f*.1)+')');
      get('.canoe').setAttribute('transform','translate('+f*.32+' '+Math.sin(f/13)*2+')');
    };
    let raf=0;
    const pause=()=>{
      cancelAnimationFrame(raf);raf=0;
      this.classList.remove('playing');
      get('.play').setAttribute('aria-label',get('.play').title='Play preview');
      get('.play ui-icon').setAttribute('name','play');
      get('.bigplay').setAttribute('aria-label','Play preview');
    };
    const trim=which=>{
      pause();
      if(which===start)set(start,Math.min(+start.value,+end.value-55));
      if(which===end)set(end,Math.max(+end.value,+start.value+55));
      set(start,start.value);set(end,end.value);
      this.style.setProperty('--in',start.value/6+'%');
      this.style.setProperty('--out',end.value/6+'%');
      seek(which?+which.value:226);
    };
    start.oninput=()=>trim(start);end.oninput=()=>trim(end);
    scrub.oninput=()=>{pause();seek(+scrub.value)};
    get('.refresh-cw').onclick=()=>{start.value=61;end.value=520;trim()};
    get('.step-back').onclick=()=>{pause();seek(+scrub.value-1)};
    get('.step-forward').onclick=()=>{pause();seek(+scrub.value+1)};
    get('.bigplay').onclick=get('.play').onclick=()=>{
      if(raf){pause();return}
      const begin=performance.now(),first=+scrub.value>=+end.value?+start.value:+scrub.value;
      this.classList.add('playing');
      get('.play ui-icon').setAttribute('name','pause');
      get('.play').setAttribute('aria-label',get('.play').title='Pause preview');
      get('.bigplay').setAttribute('aria-label','Pause preview');
      const tick=now=>{
        const f=first+Math.floor((now-begin)*.03);
        if(f!==+scrub.value)seek(f);
        if(f>=+end.value)pause();else raf=requestAnimationFrame(tick);
      };
      raf=requestAnimationFrame(tick);
    };
    const expand=()=>{
      const expanded=this.classList.toggle('expanded');
      document.body.classList.toggle('viewing',expanded);
      get('.maximize ui-icon').setAttribute('name',expanded?'minimize':'maximize');
      get('.maximize').setAttribute('aria-label',get('.maximize').title=expanded?'Close preview':'Expand preview');
      document.querySelectorAll('header,.intro,main>section:not(.hero),footer,.skip').forEach(el=>el.toggleAttribute('inert',expanded));
      get('.maximize').focus({preventScroll:true});
    };
    get('.maximize').onclick=expand;
    this.onkeydown=e=>{if(e.key==='Escape'&&this.classList.contains('expanded'))expand()};
    document.addEventListener('visibilitychange',()=>{if(document.hidden)pause()});
    trim();
  }
});
if('IntersectionObserver' in window && !matchMedia('(prefers-reduced-motion: reduce)').matches){
  const observer=new IntersectionObserver(entries=>entries.forEach(item=>{
    if(item.isIntersecting){item.target.classList.add('arrive');observer.unobserve(item.target)}
  }));
  document.querySelectorAll('feature-tile,.converter,.banner').forEach(el=>observer.observe(el));
}
