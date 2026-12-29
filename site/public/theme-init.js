// Applique le thème enregistré et les réglages d'accessibilité avant le premier affichage (aucun flash).
// Thème clair par défaut ; jamais de thème « système ».
(function () {
  var r = document.documentElement
  try {
    var t = localStorage.getItem('kzip-theme')
    r.dataset.theme = t === 'dark' ? 'dark' : 'light'
  } catch {
    r.dataset.theme = 'light'
  }
  try {
    var a = JSON.parse(localStorage.getItem('kzip-a11y') || 'null')
    if (a) {
      if (a.size) r.style.fontSize = a.size > 0 ? (a.size === 1 ? '112.5%' : '125%') : '90%'
      ;['high-contrast', 'links-underlined', 'no-motion'].forEach(function (k) {
        if (a[k]) r.classList.add(k)
      })
    }
  } catch { /* ignoré */ }
})()
