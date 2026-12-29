// Une seule famille de tracés, 24 × 24, lisible en une couleur.
const PATHS = {
  home: 'M4 11l8-7 8 7v9h-5v-6H9v6H4z',
  explorer: 'M3 6h7l2 2h9v11H3zM3 11h18',
  compress: 'M12 3v6m0 0l-3-3m3 3l3-3M12 21v-6m0 0l-3 3m3-3l3 3M4 12h16',
  extract: 'M4 13v7h16v-7M12 15V4m0 0L8 8m4-4l4 4',
  security: 'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4',
  jobs: 'M4 6h10M4 12h16M4 18h7M18 4v4M15 16v4',
  history: 'M4 5v5h5M4.6 10A8 8 0 1112 20a8 8 0 01-7-4M12 8v4l3 2',
  automation: 'M4 5h16v14H4zM8 10l3 2.5L8 15M13 15h4',
  settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4',
  about: 'M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v5M12 8v.01',
  more: 'M5 12h.01M12 12h.01M19 12h.01',
  file: 'M6 3h8l4 4v14H6zM14 3v4h4',
  folder: 'M3 6h7l2 2h9v11H3z',
  lock: 'M6 11h12v9H6zM8 11V8a4 4 0 018 0v3',
  close: 'M6 6l12 12M18 6L6 18',
  search: 'M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l4 4',
  check: 'M5 12l5 5 9-10',
  alert: 'M12 4l9 16H3zM12 10v4M12 17v.01',
  chevron: 'M9 6l6 6-6 6',
} as const

export type IconName = keyof typeof PATHS

export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return (
    <svg className="icon" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  )
}
