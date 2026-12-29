/**
 * Les trois couches du logo. Elles s'écartent quand on apporte un fichier et se
 * referment quand on le lâche : le geste de la compression.
 */
export function Strata({ open = false, size = 132 }: { open?: boolean; size?: number }) {
  return (
    <svg className={`strata ${open ? 'is-open' : ''}`} width={size} height={size} viewBox="-8 -14 80 92" aria-hidden="true">
      <g className="strata-low">
        <path className="s-deep" d="M6 41l26 14 26-14v7L32 62 6 48z" />
        <path className="s-navy" d="M6 41l26-14 26 14-26 14z" />
      </g>
      <g className="strata-mid">
        <path className="s-terra" d="M6 29l26 14v8L6 37z" />
        <path className="s-cyan" d="M58 29L32 43v8l26-14z" />
        <path className="s-navy" d="M6 29l26-14 26 14-26 14z" />
      </g>
      <g className="strata-top">
        <path className="s-blue" d="M32 3L6 17l26 14c-1-4-5-5-3-8s8-2 7-6-7-3-7-7 4-3 3-7z" />
        <path className="s-ember" d="M32 3l26 14-26 14c-1-4-5-5-3-8s8-2 7-6-7-3-7-7 4-3 3-7z" />
        <path className="s-navy" d="M6 17l26 14v8L6 25z" />
        <path className="s-rust" d="M58 17L32 31v8l26-14z" />
      </g>
    </svg>
  )
}
