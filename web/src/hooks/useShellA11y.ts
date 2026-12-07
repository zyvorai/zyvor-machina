// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'

const SCROLLER_SELECTOR = '.overflow-x-auto, .overflow-auto, .overflow-y-auto, .overflow-x-scroll, .overflow-y-scroll, pre'
const FOCUSABLE_SELECTOR = 'a[href], button, input, select, textarea, summary, [tabindex]:not([tabindex="-1"])'

/** Marks the fallback heading so the "is there a real h1?" check never counts it. */
export const ROUTE_HEADING_ATTR = 'data-route-heading'

function debounced(fn: () => void, ms: number): { run: () => void; cancel: () => void } {
  let t: ReturnType<typeof setTimeout> | undefined
  return {
    run: () => {
      if (t) clearTimeout(t)
      t = setTimeout(fn, ms)
    },
    cancel: () => {
      if (t) clearTimeout(t)
    },
  }
}

/**
 * True while no page-provided `<h1>` is in the document. Most pages get theirs from `PageLayout`;
 * pages that build their own header (Hero, dashboards, consoles) may not, and every route needs
 * exactly one level-one heading. The shell then renders a visually hidden one.
 */
export function useMissingH1(pathname: string): boolean {
  const [missing, setMissing] = useState(false)
  useEffect(() => {
    const check = () => setMissing(!document.querySelector(`h1:not([${ROUTE_HEADING_ATTR}])`))
    const d = debounced(check, 150)
    check()
    // Debounce only adding the fallback. Drop it as soon as a real heading appears: a page that
    // keeps updating would otherwise reset the timer for ever and stay with two `<h1>`s.
    const mo = new MutationObserver(() => {
      if (document.querySelector(`h1:not([${ROUTE_HEADING_ATTR}])`)) {
        d.cancel()
        setMissing(false)
      } else d.run()
    })
    mo.observe(document.body, { childList: true, subtree: true })
    return () => {
      mo.disconnect()
      d.cancel()
    }
  }, [pathname])
  return missing
}

function nearestHeadingText(el: Element): string {
  let node: Element | null = el
  while (node && node !== document.body) {
    let prev = node.previousElementSibling
    while (prev) {
      const h = prev.matches('h1,h2,h3,h4') ? prev : prev.querySelector('h1,h2,h3,h4')
      const text = h?.textContent?.trim()
      if (text) return text
      prev = prev.previousElementSibling
    }
    node = node.parentElement
  }
  return ''
}

/**
 * Scrollable regions (wide tables, code blocks) need keyboard access: a region that scrolls and has
 * nothing focusable inside is unreachable without a mouse. Rather than patching each of the ~100
 * `overflow-x-auto` wrappers, give those that really overflow `tabindex=0`, a role and a label.
 * React does not manage these attributes, so re-renders leave them alone.
 */
export function useFocusableScrollRegions(pathname: string): void {
  useEffect(() => {
    const scan = () => {
      document.querySelectorAll<HTMLElement>(SCROLLER_SELECTOR).forEach((el) => {
        if (el.hasAttribute('data-a11y-scroll')) {
          // Overflow can disappear on resize; drop the tab stop again.
          if (el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1) {
            el.removeAttribute('tabindex')
            el.removeAttribute('data-a11y-scroll')
          }
          return
        }
        if (el.hasAttribute('tabindex')) return
        if (el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1) return
        if (el.querySelector(FOCUSABLE_SELECTOR)) return
        el.setAttribute('tabindex', '0')
        el.setAttribute('data-a11y-scroll', '')
        if (!el.hasAttribute('role')) el.setAttribute('role', 'region')
        if (!el.hasAttribute('aria-label') && !el.hasAttribute('aria-labelledby')) {
          el.setAttribute('aria-label', nearestHeadingText(el) || 'Scrollable content')
        }
      })
    }
    const d = debounced(scan, 250)
    d.run()
    const mo = new MutationObserver(d.run)
    mo.observe(document.body, { childList: true, subtree: true })
    window.addEventListener('resize', d.run)
    return () => {
      mo.disconnect()
      window.removeEventListener('resize', d.run)
      d.cancel()
    }
  }, [pathname])
}

/** Human title for the fallback `<h1>` of routes whose page did not render one. */
export function routeHeadingFallback(pathname: string, platformLabel: string): string {
  if (pathname.startsWith('/platform')) return platformLabel
  const seg = pathname.split('/').filter(Boolean)[0]
  if (!seg) return 'Dashboard'
  const words = seg.replace(/[-_]+/g, ' ')
  return words.charAt(0).toUpperCase() + words.slice(1)
}
