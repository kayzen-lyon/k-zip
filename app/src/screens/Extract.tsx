import { useState } from 'react'
import type { ExtractOptions, ExtractResult } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import { runJob } from '../state/jobs.ts'
import { session, withPassword } from '../state/session.ts'
import { limitsOf, settings, useSettings } from '../state/settings.ts'
import { size } from '../ui/format.ts'
import { Button, Check, Choice, Field, PageHead, type ScreenProps, VerdictCard } from '../ui/parts.tsx'
import { NoArchive, pickAndLoad } from './NoArchive.tsx'

const DETAILS_SHOWN = 50

function Result({ result }: { result: ExtractResult }) {
  const t = useT()
  const groups = [
    { title: t('extract.skipped', { n: result.skipped.length }), lines: result.skipped.map((s) => [s.path, s.detail ?? ''] as const) },
    { title: t('extract.renamed', { n: result.renamed.length }), lines: result.renamed.map((r) => [r.from, r.to] as const) },
    { title: t('extract.failures', { n: result.failures.length }), lines: result.failures.map((f) => [f.path, f.message] as const) },
  ].filter((g) => g.lines.length > 0)
  return (
    <>
      {result.notScanned > 0 && <p className="alert">{t('extract.notScanned', { n: result.notScanned })}</p>}
      {groups.map((g) => (
        <details key={g.title} className="report" open>
          <summary>{g.title}</summary>
          <ul>
            {g.lines.slice(0, DETAILS_SHOWN).map(([path, detail], n) => (
              <li key={n}><bdi className="path">{path}</bdi> <span className="hint">{detail}</span></li>
            ))}
          </ul>
        </details>
      ))}
    </>
  )
}

export function Extract({ backend }: ScreenProps) {
  const t = useT()
  const { expert } = useSettings()
  const { archive, selection } = session.use()
  const [destination, setDestination] = useState<string | null>(null)
  const [overwrite, setOverwrite] = useState<ExtractOptions['overwrite']>('rename')
  const [layout, setLayout] = useState<ExtractOptions['layout']>('smart')
  const [keepLinks, setKeepLinks] = useState(false)
  const [scan, setScan] = useState(true)
  const [result, setResult] = useState<{ id: string; value: ExtractResult } | null>(null)
  const head = <PageHead title={t('extract.title')} lead={t('extract.lead')} />

  if (!archive?.inspection) return <>{head}<NoArchive backend={backend} /></>
  const { ref, report } = archive

  function submit() {
    void withPassword(async (password) => {
      const value = await runJob(
        { key: 'job.extract', params: { name: ref.name } },
        (job) => backend.extract(job, ref, {
          password, destination, overwrite, layout, keepLinks, scan,
          selection: selection.size > 0 ? [...selection] : null,
          limits: limitsOf(settings.get()),
        }),
        (r) => ({ text: { key: 'extract.done', params: { files: r.files, size: size(r.bytes, settings.get().language) } }, path: r.destination }),
      )
      if (value) setResult({ id: ref.id, value })
    })
  }

  return (
    <>
      <PageHead title={t('extract.title')} lead={t('extract.lead')}>
        <Button onClick={() => void pickAndLoad(backend)}>{t('open.other')}</Button>
      </PageHead>
      {report && report.verdict !== 'clean' && <VerdictCard verdict={report.verdict} />}
      <form className="panel narrow" onSubmit={(e) => { e.preventDefault(); submit() }}>
        <p><strong className="path">{ref.name}</strong></p>
        {backend.desktop ? (
          <div className="field">
            <span className="field-label">{t('extract.where')}</span>
            <span className="with-button">
              <bdi className="path">{destination ?? t('extract.same')}</bdi>
              <Button icon="folder" onClick={() => void backend.desktop?.pickDestination().then((d) => d && setDestination(d))}>{t('extract.choose')}</Button>
            </span>
          </div>
        ) : (
          <p className="hint">
            {t(backend.delivery === 'folder' ? 'extract.where.web' : backend.delivery === 'documents' ? 'extract.where.mobile' : 'extract.where.download')}
          </p>
        )}
        {backend.desktop && (
          <>
            <Choice
              name="exists" legend={t('extract.exists')} value={overwrite} onChange={setOverwrite}
              options={(['rename', 'skip', 'replace'] as const).map((o) => ({ value: o, label: t(`extract.exists.${o}`) }))}
            />
            {expert && (
              <>
                <Field label={t('extract.layout')}>
                  <select value={layout} onChange={(e) => setLayout(e.target.value as ExtractOptions['layout'])}>
                    {(['smart', 'subfolder', 'flat'] as const).map((l) => <option key={l} value={l}>{t(`extract.layout.${l}`)}</option>)}
                  </select>
                </Field>
                <Check checked={keepLinks} onChange={setKeepLinks}>{t('extract.links')}</Check>
              </>
            )}
            <Check checked={scan} onChange={setScan}>{t('extract.scan')}</Check>
          </>
        )}
        <Button type="submit" look="primary" icon="extract">
          {selection.size > 0 ? t('action.extractSome', { n: selection.size }) : t('extract.go')}
        </Button>
      </form>
      {result?.id === ref.id && <Result result={result.value} />}
    </>
  )
}
