// Tables wider than the screen scroll horizontally inside their wrapper. Such a scrollable
// region must be reachable with the keyboard (WCAG 2.1.1): it becomes focusable and is
// named only while it actually overflows, so desktop users get no useless tab stop.

const SELECTOR = '.legal-table, .table-wrap, .code-bloc'

function labelFor(region: HTMLElement): string {
  const caption = region.querySelector('caption')?.textContent?.trim()
  if (caption) return caption
  let previous = region.previousElementSibling
  while (previous && !/^H[2-4]$/.test(previous.tagName)) previous = previous.previousElementSibling
  const heading = previous?.textContent?.trim()
  return heading ? `Tableau : ${heading}` : 'Tableau'
}

function update(region: HTMLElement): void {
  const scrollable = region.scrollWidth > region.clientWidth + 1
  const managed = region.dataset.scrollRegion === 'auto'
  if (scrollable && !region.hasAttribute('tabindex')) {
    region.dataset.scrollRegion = 'auto'
    region.tabIndex = 0
    region.setAttribute('role', 'region')
    region.setAttribute('aria-label', labelFor(region))
  } else if (!scrollable && managed) {
    delete region.dataset.scrollRegion
    region.removeAttribute('tabindex')
    region.removeAttribute('role')
    region.removeAttribute('aria-label')
  }
}

export function initScrollableRegions(): void {
  const regions = document.querySelectorAll<HTMLElement>(SELECTOR)
  if (regions.length === 0 || !('ResizeObserver' in window)) return
  const observer = new ResizeObserver((entries) => entries.forEach((entry) => update(entry.target as HTMLElement)))
  regions.forEach((region) => observer.observe(region))
}
