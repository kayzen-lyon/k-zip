import { useState } from 'react'
import type { InputRef } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import { runJob } from '../state/jobs.ts'
import { session } from '../state/session.ts'
import { useSettings } from '../state/settings.ts'
import { Icon } from '../ui/Icon.tsx'
import { size } from '../ui/format.ts'
import { Button, Check, Choice, Field, PageHead, PasswordInput, type ScreenProps } from '../ui/parts.tsx'
import { FORMATS, type FormatName, canEncrypt, writeOptions } from './formats.ts'

const MB = 1024 * 1024
const VOLUMES = [0, 10, 25, 100, 700, 4000]
const LEVELS = { fast: 1, normal: 6, max: 9 }
type Level = keyof typeof LEVELS

const baseName = (inputs: InputRef[]) => {
  const [first] = inputs
  if (!first) return 'archive'
  return inputs.length > 1 || first.directory ? first.name.replace(/\.\w+$/, '') : first.name.replace(/\.[^.]+$/, '') || first.name
}
/** Retire ce qu'aucun système n'accepte dans un nom de fichier. */
const cleanName = (name: string) => name.replace(/[\\/:*?"<>|]/g, '_').trim()

export function Compress({ backend }: ScreenProps) {
  const t = useT()
  const { expert, language } = useSettings()
  const { inputs } = session.use()
  const [typed, setTyped] = useState<string | null>(null)
  const [format, setFormat] = useState<FormatName>('zip')
  const [level, setLevel] = useState<Level>('normal')
  const [protect, setProtect] = useState(false)
  const [password, setPassword] = useState('')
  const [again, setAgain] = useState('')
  const [hideNames, setHideNames] = useState(true)
  const [volume, setVolume] = useState(0)
  const [exclude, setExclude] = useState('')
  const [verify, setVerify] = useState(true)

  const name = cleanName(typed ?? baseName(inputs))
  const locked = protect && canEncrypt(format)
  const mismatch = again !== '' && password !== again
  const ready = inputs.length > 0 && name !== '' && (!locked || (password !== '' && password === again))
  const add = (items: InputRef[]) => session.set((s) => ({ inputs: [...s.inputs, ...items.filter((i) => !s.inputs.some((o) => o.id === i.id))] }))

  function submit() {
    const file = `${name}.${format}`
    void runJob(
      { key: 'job.create', params: { name: file } },
      (job) => backend.create(job, inputs, {
        name: file,
        write: writeOptions(format, { level: LEVELS[level], password: locked ? password : null, encryptNames: locked && format === '7z' && hideNames }),
        exclude: exclude.split(',').map((e) => e.trim()).filter(Boolean),
        volumeBytes: volume > 0 ? volume * MB : null,
        verify,
      }),
      (made) => ({ text: { key: 'job.created', params: { name: made.name, size: size(made.bytes, language) } }, path: made.path }),
    ).then(
      (made) => {
        if (!made) return
        setPassword('')
        setAgain('')
        session.set({ inputs: [] })
      },
      () => undefined, // Déjà annoncé ; les choix restent en place pour réessayer.
    )
  }

  return (
    <>
      <PageHead title={t('compress.title')} lead={t('compress.lead')}>
        <Button icon="file" onClick={() => void backend.pickFiles().then(add)}>{t('open.files')}</Button>
        {backend.pickFolder && <Button icon="folder" onClick={() => void backend.pickFolder?.().then(add)}>{t('open.folder')}</Button>}
      </PageHead>
      <div className="split">
        <section aria-label={t('open.files')}>
          {inputs.length === 0
            ? <p className="empty">{t('compress.empty')}</p>
            : (
              <ul className="rows">
                {inputs.map((i) => (
                  <li key={i.id}>
                    <Icon name={i.directory ? 'folder' : 'file'} />
                    <bdi className="grow path">{i.name}</bdi>
                    <span className="hint">{i.directory && i.size === 0 ? '' : size(i.size, language)}</span>
                    <button type="button" className="icon-button" aria-label={t('compress.remove', { name: i.name })}
                      onClick={() => session.set((s) => ({ inputs: s.inputs.filter((o) => o.id !== i.id) }))}>
                      <Icon name="close" size={16} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
        </section>
        <form className="panel" onSubmit={(e) => { e.preventDefault(); if (ready) submit() }}>
          <Field label={t('compress.name')}>
            <span className="with-suffix">
              <input value={typed ?? baseName(inputs)} onChange={(e) => setTyped(e.target.value)} />
              <span>.{format}</span>
            </span>
          </Field>
          <Choice
            name="format" legend={t('compress.format')} value={format} onChange={setFormat}
            options={FORMATS.slice(0, expert ? undefined : 3).map((f) => ({ value: f, label: `.${f}`, text: t(`compress.format.${f}`) }))}
          />
          {format !== 'tar' && (
            <Choice
              name="level" legend={t('compress.level')} value={level} onChange={setLevel}
              options={(Object.keys(LEVELS) as Level[]).map((l) => ({ value: l, label: t(`compress.level.${l}`) }))}
            />
          )}
          <Check checked={locked} disabled={!canEncrypt(format)} onChange={setProtect}>
            {t(canEncrypt(format) ? 'compress.protect' : 'compress.protect.no')}
          </Check>
          {locked && (
            <div className="nested">
              <PasswordInput label={t('password.label')} value={password} onChange={setPassword} hint={password !== '' && password.length < 12 && t('password.weak')} />
              <PasswordInput label={t('password.again')} value={again} onChange={setAgain} hint={mismatch && t('password.mismatch')} />
              {format === '7z' && <Check checked={hideNames} onChange={setHideNames}>{t('compress.names')}</Check>}
              <p className="hint">{t('password.warning')}</p>
            </div>
          )}
          {expert && backend.kind === 'desktop' && (
            <>
              <Field label={t('compress.volumes')}>
                <select value={volume} onChange={(e) => setVolume(Number(e.target.value))}>
                  {VOLUMES.map((v) => <option key={v} value={v}>{v === 0 ? t('compress.volumes.none') : size(v * MB, language)}</option>)}
                </select>
              </Field>
              <Field label={t('compress.exclude')}>
                <input value={exclude} placeholder="*.tmp, node_modules" onChange={(e) => setExclude(e.target.value)} />
              </Field>
              <Check checked={verify} onChange={setVerify}>{t('compress.verify')}</Check>
            </>
          )}
          <Button type="submit" look="primary" icon="compress" disabled={!ready}>{t('compress.go')}</Button>
        </form>
      </div>
    </>
  )
}
