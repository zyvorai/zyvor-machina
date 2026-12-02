// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

(function () {
  try {
    var key = 'machina-theme'
    var mig = 'machina-theme-migrated-apple-light-v1'
    var t = localStorage.getItem(key)
    if (!localStorage.getItem(mig)) {
      localStorage.setItem(mig, '1')
      if (!t || t === 'dark') {
        t = 'light'
        localStorage.setItem(key, t)
      }
    }
    if (!t) t = 'light'
    var root = document.documentElement
    root.classList.add('machina-clean')
    if (t === 'light') {
      root.classList.add('apple-light', 'light-theme')
      root.dataset.theme = 'tahoe-light'
      root.setAttribute('data-ui-shell', 'tahoe-light')
      root.style.colorScheme = 'light'
      root.style.backgroundColor = '#f5f5f7'
    } else {
      // Dark. The removed steel / aurora / rack themes load as dark too.
      root.dataset.theme = 'tahoe'
      root.setAttribute('data-ui-shell', 'default')
      root.classList.add('liquid-glass-app')
      root.style.colorScheme = 'dark'
    }
  } catch (e) {
    var r = document.documentElement
    r.classList.add('machina-clean', 'apple-light', 'light-theme')
    r.dataset.theme = 'tahoe-light'
    r.setAttribute('data-ui-shell', 'tahoe-light')
    r.style.colorScheme = 'light'
    r.style.backgroundColor = '#f5f5f7'
  }
})()
