(() => {
  const panel = document.querySelector('#analytics-choice');
  const settings = document.querySelector('#privacy');
  if (location.hostname !== 'splice-edit.github.io') return;
  const id = 'G-F88HRJ640M';
  const key = 'splice.analytics';
  let active = false;
  let loaded = false;
  function gtag(){ window.dataLayer.push(arguments); }

  function setAnalytics(allow) {
    active = allow;
    window['ga-disable-' + id] = !allow;
    if (!allow) {
      if (loaded) {
        for (const name of ['_ga', '_ga_' + id.slice(2)]) {
          document.cookie = name + '=; Max-Age=0; Path=/; Secure';
        }
      }
      return;
    }
    if (loaded) return;
    loaded = true;
    window.dataLayer = window.dataLayer || [];
    gtag('js', new Date());
    gtag('config', id, {
      cookie_domain: 'none',
      allow_google_signals: false,
      allow_ad_personalization_signals: false
    });
    const script = document.createElement('script');
    script.async = true;
    script.src = 'https://www.googletagmanager.com/gtag/js?id=' + id;
    document.head.append(script);
  }

  let choice;
  try { choice = localStorage.getItem(key); } catch {}
  settings.hidden = false;
  settings.onclick = () => {
    panel.hidden = false;
    panel.querySelector('button').focus();
  };
  panel.hidden = choice === 'yes' || choice === 'no';
  setAnalytics(choice === 'yes');
  panel.querySelectorAll('button').forEach(button => {
    button.onclick = () => {
      try { localStorage.setItem(key, button.value); } catch {}
      setAnalytics(button.value === 'yes');
      panel.hidden = true;
    };
  });
  window.addEventListener('storage', event => {
    if (event.key === key || event.key === null) setAnalytics(event.newValue === 'yes');
  });
  document.addEventListener('click', event => {
    const link = event.target.closest('download-link a');
    if (!active || !link) return;
    gtag('event', 'download_click', {
      file_name: link.pathname.split('/').pop(),
      link_url: link.href,
      button_location: link.closest('#download') ? 'banner' : 'hero',
      release_version: document.querySelector('[data-version]').textContent.replace(/^Version /, '')
    });
  }, true);
})();
