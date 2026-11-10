/* Generated violet fallback roles; synchronized cached schemes apply before paint. */
(function(){
  var defaults={"dark":{"--primary":"#cfbdfe","--on-primary":"#36275d","--primary-container":"#4d3d75","--on-primary-container":"#e9ddff","--surface":"#141218","--on-surface":"#e6e0e9","--on-surface-variant":"#cac4cf","--surface-container-low":"#1d1b20","--secondary-container":"#4a4458","--on-secondary-container":"#e8def8"},"light":{"--primary":"#65558f","--on-primary":"#ffffff","--primary-container":"#e9ddff","--on-primary-container":"#4d3d75","--surface":"#fdf7ff","--on-surface":"#1d1b20","--on-surface-variant":"#49454e","--surface-container-low":"#f8f2fa","--secondary-container":"#e8def8","--on-secondary-container":"#4a4458"}};
  var root=document.documentElement;
  var stored=function(key){try{return localStorage.getItem(key);}catch(_){return null;}};
  var saved=window.__CONVERTINE_APPEARANCE__;
  // Window initialization scripts retain creation-time settings across reloads.
  // A validated cache on reload contains the last successful backend persist.
  var navigation=typeof performance!=='undefined'&&performance.getEntriesByType('navigation')[0];
  if(navigation&&navigation.type==='reload'&&/^(light|dark)$/.test(stored('theme')||'')&&/^#[a-f0-9]{6}$/i.test(stored('accent')||''))saved=null;
  var theme=(saved ? saved.theme : stored('theme'))==='light'?'light':'dark';
  var candidate=saved ? saved.accent : stored('accent');
  var seed=/^#[a-f0-9]{6}$/i.test(candidate||'')?candidate:'#6750A4';
  var cached;
  try{cached=JSON.parse(stored('material-scheme')||'null');}catch(_){}
  var vars=cached&&cached.seed===seed&&cached.theme===theme&&cached.vars&&typeof cached.vars==='object'&&!Array.isArray(cached.vars)?cached.vars:defaults[theme];
  Object.keys(vars).forEach(function(k){if(/^--[a-z-]+$/.test(k)&&/^#[a-f0-9]{6}$/i.test(vars[k]))root.style.setProperty(k,vars[k]);});
  root.dataset.theme=theme;root.style.colorScheme=theme;
  try{localStorage.setItem('theme',theme);localStorage.setItem('accent',seed);}catch(_){}
})();
