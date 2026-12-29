import { useState } from 'react'
import { EngineError, type DuplicateGroup } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import { type Text, errorText, runJob } from '../state/jobs.ts'
import { useSettings } from '../state/settings.ts'
import { size } from '../ui/format.ts'
import { Button, CopyBox, PageHead, Say, type ScreenProps } from '../ui/parts.tsx'

const COMMANDS = [
  'kzip create photos.zip Photos/',
  'kzip extract recu.7z -o Dossier/',
  'kzip scan recu.zip --json',
  'kzip convert ancien.rar nouveau.7z',
]

function Service({ backend }: ScreenProps) {
  const t = useT()
  const [service, setService] = useState<{ url: string; token: string } | null>(null)
  const [error, setError] = useState<{ text: Text; detail: string } | null>(null)
  const tools = backend.desktop
  if (!tools) return <p className="hint">{t('auto.desktop')}</p>

  const start = () =>
    tools.startService().then(
      (s) => { setService(s); setError(null) },
      (cause) => { const e = EngineError.from(cause); setError({ text: errorText(e), detail: e.message }) },
    )
  return service ? (
    <>
      <p>{t('auto.service.on', { url: service.url })}</p>
      <p className="field-label">{t('auto.service.token')}</p>
      <CopyBox label={t('auto.service.token')} text={service.token} />
      <Button onClick={() => void tools.stopService().then(() => setService(null))}>{t('auto.service.stop')}</Button>
    </>
  ) : (
    <>
      <Button onClick={() => void start()}>{t('auto.service.start')}</Button>
      {error && <p role="alert"><Say text={error.text} /> {error.detail}</p>}
    </>
  )
}

export function Automation({ backend }: ScreenProps) {
  const t = useT()
  const { language } = useSettings()
  const [digest, setDigest] = useState<string | null>(null)
  const [groups, setGroups] = useState<DuplicateGroup[] | null>(null)
  const quiet = () => undefined // L'échec est déjà annoncé par le suivi du travail.

  async function hash() {
    const [file] = await backend.pickFiles()
    if (!file) return
    const value = await runJob({ key: 'job.digest', params: { name: file.name } }, (job) => backend.digest(job, file), () => ({ text: { key: 'job.done' } }))
    setDigest(value)
  }

  async function repair() {
    const archive = await backend.pickArchive()
    if (!archive || !backend.desktop) return
    const { repair: run } = backend.desktop
    await runJob(
      { key: 'job.repair', params: { name: archive.name } },
      (job) => run(job, archive),
      (r) => ({ text: { key: 'auto.repaired', params: { ok: r.recovered.length, lost: r.lost.length } }, path: r.path }),
    )
  }

  async function findDuplicates() {
    const folders = (await backend.pickFolder?.()) ?? []
    if (folders.length === 0 || !backend.desktop) return
    const { duplicates } = backend.desktop
    const wasted = (found: DuplicateGroup[]) => found.reduce((n, g) => n + g.size * (g.files.length - 1), 0)
    const found = await runJob(
      { key: 'job.duplicates' },
      (job) => duplicates(job, folders),
      (all) => ({ text: { key: 'auto.duplicates.found', params: { n: all.length, size: size(wasted(all), language) } } }),
    )
    setGroups(found)
  }

  return (
    <>
      <PageHead title={t('auto.title')} lead={t('auto.lead')} />
      <div className="cards">
        <section className="panel">
          <h2>{t('auto.digest')}</h2>
          <p className="hint">{t('auto.digest.text')}</p>
          <Button onClick={() => void hash().catch(quiet)}>{t('auto.digest.go')}</Button>
          {digest && <CopyBox label="SHA-256" text={digest} />}
        </section>
        <section className="panel">
          <h2>{t('auto.repair')}</h2>
          <p className="hint">{t('auto.repair.text')}</p>
          {backend.desktop ? <Button onClick={() => void repair().catch(quiet)}>{t('auto.repair.go')}</Button> : <p className="hint">{t('auto.desktop')}</p>}
        </section>
        <section className="panel">
          <h2>{t('auto.duplicates')}</h2>
          <p className="hint">{t('auto.duplicates.text')}</p>
          {backend.desktop ? <Button onClick={() => void findDuplicates().catch(quiet)}>{t('auto.duplicates.go')}</Button> : <p className="hint">{t('auto.desktop')}</p>}
          {groups?.slice(0, 50).map((g) => (
            <details key={g.files[0]} className="report">
              <summary>{g.files.length} × {size(g.size, language)}</summary>
              <ul>{g.files.map((f) => <li key={f}><bdi className="path">{f}</bdi></li>)}</ul>
            </details>
          ))}
        </section>
        <section className="panel">
          <h2>{t('auto.service')}</h2>
          <p className="hint">{t('auto.service.text')}</p>
          <Service backend={backend} />
        </section>
      </div>
      <section>
        <h2>{t('auto.cli')}</h2>
        <p className="hint">{t('auto.cli.text')}</p>
        {COMMANDS.map((c) => <CopyBox key={c} label={t('auto.cli')} text={c} />)}
      </section>
    </>
  )
}
