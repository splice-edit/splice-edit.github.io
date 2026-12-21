// Original layered landscape. One SVG definition is reused for all timeline frames.
function landscape() {
  let seed = 43;
  const random = () => ((seed = (seed*16807)%2147483647)/2147483647);
  const range = (n, fn) => Array.from({length:n}, (_,i)=>fn(i)).join('');
  const pine = (x,y,h) => {
    let d = 'M0 -100';
    for (let i=0;i<11;i++) {
      const w=2+i*1.42, top=-99+i*7.7;
      d+=' L'+w+' '+(top+12)+' l-'+(w*.7)+' -2';
    }
    return '<g transform="translate('+x+' '+y+') scale('+(h/100)+')"><path d="'+d+' L0 -11Z"/><path d="'+d+' L0 -11Z" transform="scale(-1 1)"/><path d="M-1 0V-88L2 0Z"/></g>';
  };
  const woods = (base, depth, hue, n, high) => {
    const level=x=>Math.round(base-depth*Math.pow(Math.abs(x-550)/550,1.7)+7*Math.sin(x/55)+4*Math.sin(x/20));
    return '<g fill="'+hue+'"><path d="M0 414'+range(101,i=>' L'+(i*10)+' '+level(i*10))+' L1000 414Z"/>'+
      range(n,i=>{const x=Math.round(1000*i/n);return pine(x,level(x)+8,Math.floor(9+random()*high*(.24+Math.abs(x-550)/590)))})+'</g>';
  };
  const sparkle=range(98,i=>{
    const y=Math.round(410+random()*180),x=Math.round(565+(random()-.5)*(y-320));
    return '<rect x="'+x+'" y="'+y+'" width="'+Math.floor(3+random()*38)+'" height="2" opacity="'+random().toFixed(2)+'"/>';
  });
  const near = [ [10,481,312],[52,488,188],[87,490,237],[125,500,154],[168,523,183],[192,502,111],[218,510,78],[990,486,252],[952,489,144],[934,490,204],[888,505,125],[863,497,83] ];
  return `<svg class="art" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 562" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs>
      <linearGradient id="sky" x2="0" y2="1"><stop stop-color="#ac6d84"/><stop offset=".38" stop-color="#fa8d68"/><stop offset=".8" stop-color="#ffd280"/><stop offset="1" stop-color="#ffe79b"/></linearGradient>
      <linearGradient id="lake" x2="0" y2="1"><stop stop-color="#ffe3a3"/><stop offset=".55" stop-color="#ff9c67"/><stop offset="1" stop-color="#c66a70"/></linearGradient>
      <radialGradient id="glow"><stop stop-color="#fff5a5"/><stop offset="1" stop-color="#ffb635" stop-opacity="0"/></radialGradient>
      <g id="ridge">
        <path fill="#da7362" d="M0 205L184 158 302 243 368 207 436 255 472 234 513 260 608 201 629 213 675 170 726 211 880 150 1000 190V415H0Z"/>
        <path fill="#af5260" d="M0 119L88 144 146 90 175 121 193 112 266 198 305 179 373 248 421 268 475 318 592 298 701 234 784 117 801 139 813 136 848 178 945 103 1000 123V414H0Z"/>
        <path fill="#f7895e" d="M146 90l29 31 18-9 73 86-69-49 13 22-42-37 11 24zM305 179l68 69 48 20 54 50-100-47-38-36 5 18zM784 117l-83 117-109 64 60-41 48-35 17-34 9 4z"/>
        <path fill="#843e56" d="M0 184L82 157 121 193 153 186 250 261 291 249 388 310 527 353 690 292 752 253 793 238 878 162 900 177 1000 112V415H0Z"/>
        ${woods(370,152,'#583350',245,29)}
        ${woods(395,116,'#342a44',212,58)}
        ${woods(415,80,'#1b2136',176,65)}
      </g>
      <clipPath id="water"><path d="M0 410H1000V562H0Z"/></clipPath>
    </defs>
    <rect width="1000" height="415" fill="url(#sky)"/>
    <circle cx="568" cy="208" r="260" fill="url(#glow)"/>
    <circle cx="568" cy="208" r="76" fill="#fff4bd"/>
    <g fill="#ffc388" opacity=".66">
      <path d="M0 61L96 62 134 73 228 75 273 84 355 86 382 92 0 86ZM1000 35L923 43 890 54 831 55 802 64 666 76 1000 62ZM740 132L670 136 646 143 600 146 803 145Z"/>
      <path d="M234 142L317 139 344 145 397 145 438 155 483 157 401 161Z"/>
    </g>
    <use href="#ridge"/>
    <g clip-path="url(#water)">
      <rect y="410" width="1000" height="160" fill="url(#lake)"/>
      <use href="#ridge" transform="translate(0 721) scale(1 -.75)" opacity=".83"/>
      <path d="M0 412H1000" stroke="#ffe39a" stroke-width="3"/>
      <g fill="#fff2a1">${sparkle}</g>
      <g fill="#ffd498" opacity=".52">${range(78,()=>'<rect x="'+Math.round(random()*1000)+'" y="'+Math.round(411+random()*154)+'" width="'+Math.round(9+random()*68)+'" height="1.6"/>')}</g>
    </g>
    <g fill="#13182a">
      <path d="M0 423L137 466 219 489 313 505 426 562H0ZM1000 429L922 458 868 478 759 501 724 523 600 562H1000Z"/>
      ${near.map(v=>pine(...v)).join('')}
      <g class="canoe"><path d="M420 461Q470 469 520 461L509 472H433Z"/><circle cx="472" cy="441" r="5"/><path d="M462 465L467 447Q473 442 478 449L482 465ZM478 452L503 474 499 475 475 452Z"/></g>
    </g>
    <g class="birds" stroke="#602f45" fill="none" stroke-width="3" stroke-linecap="round"><path d="M360 106q10 0 14 6 3-7 13-10M405 91q6 0 10 5 3-6 9-7M426 121q8 0 11 5 3-7 13-8"/></g>
  </svg>`;
}
