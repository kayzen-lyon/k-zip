import { type ButtonHTMLAttributes, type ReactNode, useEffect, useRef, useState } from 'react'
import type { Backend, Finding, Verdict } from '../engine/backend.ts'
import { type Key, isKey, useT } from '../i18n/index.ts'
import type { Text } from '../state/jobs.ts'
import { Icon, type IconName } from './Icon.tsx'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { icon?: IconName; look?: 'primary' | 'plain' | 'quiet' }

export function Button({ icon, look = 'plain', children, ...rest }: ButtonProps) {
  return (
    <button type="button" className={`button ${look}`} {...rest}>
      {icon && <Icon name={icon} size={18} />}
      {children}
    </button>
  )
}

export function PageHead({ title, lead, children }: { title: string; lead?: string; children?: ReactNode }) {
  return (
    <header className="page-head">
      <div>
        <h1 tabIndex={-1}>{title}</h1>
        {lead && <p className="lead">{lead}</p>}
      </div>
      {children && <div className="page-actions">{children}</div>}
    </header>
  )
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string | false }) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && <span className="hint">{hint}</span>}
    </label>
  )
}

export function Check({ checked, onChange, children, disabled }: {
  checked: boolean
  onChange: (value: boolean) => void
  children: ReactNode
  disabled?: boolean
}) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>{children}</span>
    </label>
  )
}

export function Choice<T extends string>({ name, legend, value, options, onChange }: {
  name: string
  legend: string
  value: T
  options: { value: T; label: string; text?: string }[]
  onChange: (value: T) => void
}) {
  return (
    <fieldset className="choice">
      <legend>{legend}</legend>
      <div className="choice-list">
        {options.map((o) => (
          <label key={o.value} className={value === o.value ? 'is-on' : ''}>
            <input type="radio" name={name} checked={value === o.value} onChange={() => onChange(o.value)} />
            <span className="choice-label">{o.label}</span>
            {o.text && <span className="hint">{o.text}</span>}
          </label>
        ))}
      </div>
    </fieldset>
  )
}

export function PasswordInput({ label, value, onChange, hint, autoFocus }: {
  label: string
  value: string
  onChange: (value: string) => void
  hint?: string | false
  autoFocus?: boolean
}) {
  const t = useT()
  const [shown, setShown] = useState(false)
  return (
    <div className="password">
      <Field label={label} hint={hint}>
        <input
          type={shown ? 'text' : 'password'}
          value={value}
          autoComplete="off"
          spellCheck={false}
          autoFocus={autoFocus}
          onChange={(e) => onChange(e.target.value)}
        />
      </Field>
      <Button look="quiet" aria-pressed={shown} onClick={() => setShown(!shown)}>
        {t(shown ? 'password.hide' : 'password.show')}
      </Button>
    </div>
  )
}

export function Dialog({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialog = ref.current
    if (dialog && !dialog.open) dialog.showModal()
  }, [])
  return (
    <dialog ref={ref} aria-label={title} onCancel={(e) => { e.preventDefault(); onClose() }}>
      <h2>{title}</h2>
      {children}
    </dialog>
  )
}

const TONE: Record<Verdict, 'good' | 'warn' | 'bad' | 'calm'> = {
  clean: 'good', suspicious: 'warn', malicious: 'bad', encrypted: 'calm', unavailable: 'calm', error: 'warn',
}
const VERDICT_ICON: Record<Verdict, IconName> = {
  clean: 'check', suspicious: 'alert', malicious: 'close', encrypted: 'lock', unavailable: 'about', error: 'alert',
}

export function VerdictCard({ verdict, children }: { verdict: Verdict; children?: ReactNode }) {
  const t = useT()
  return (
    <div className={`verdict ${TONE[verdict]}`} role="status">
      <span className="verdict-mark"><Icon name={VERDICT_ICON[verdict]} size={28} /></span>
      <div>
        <p className="verdict-label">{t(`verdict.${verdict}`)}</p>
        <p>{t(`verdict.${verdict}.text`)}</p>
        {children}
      </div>
    </div>
  )
}

const ORDER = { danger: 0, warning: 1, info: 2 }
const FINDINGS_SHOWN = 100

export function Findings({ findings }: { findings: Finding[] }) {
  const t = useT()
  const sorted = [...findings].sort((a, b) => ORDER[a.severity] - ORDER[b.severity]).slice(0, FINDINGS_SHOWN)
  return (
    <ul className="findings">
      {sorted.map((f, n) => {
        const key = `finding.${f.code}`
        return (
          <li key={n} className={f.severity}>
            <span className="tag">{t(`severity.${f.severity}`)}</span>
            <strong>{isKey(key) ? t(key) : f.code}</strong>
            {f.path && <bdi className="path">{f.path}</bdi>}
            {f.detail && <span className="hint">{f.detail}</span>}
          </li>
        )
      })}
    </ul>
  )
}

export function Say({ text }: { text: Text }) {
  const t = useT()
  return <>{t(isKey(text.key) ? text.key : ('error.internal' satisfies Key), text.params)}</>
}

export function CopyBox({ label, text }: { label: string; text: string }) {
  const t = useT()
  const [copied, setCopied] = useState(false)
  const copy = () => void navigator.clipboard.writeText(text).then(() => setCopied(true))
  return (
    <div className="copy">
      <code aria-label={label}>{text}</code>
      <Button look="quiet" onClick={copy}>{t(copied ? 'action.copied' : 'action.copy')}</Button>
    </div>
  )
}

export interface ScreenProps {
  backend: Backend
}
