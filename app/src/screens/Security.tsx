import { useEffect, useState } from 'react'
import { useT } from '../i18n/index.ts'
import { runJob } from '../state/jobs.ts'
import { session } from '../state/session.ts'
import { limitsOf, settings } from '../state/settings.ts'
import { Button, Findings, PageHead, type ScreenProps, VerdictCard } from '../ui/parts.tsx'
import { NoArchive, pickAndLoad } from './NoArchive.tsx'

export function Security({ backend }: ScreenProps) {
  const t = useT()
  const { archive, asking } = session.use()
  const [scanners, setScanners] = useState<string[] | null>(null)
  const report = archive?.report
  const ready = archive?.inspection != null

  useEffect(() => {
    void backend.scanners().then(setScanners, () => setScanners([]))
  }, [backend])

  function scan() {
    if (!archive) return
    const { ref, password } = archive
    void runJob(
      { key: 'job.scan', params: { name: ref.name } },
      (job) => backend.scan(job, ref, password, limitsOf(settings.get())),
      (r) => ({ text: { key: `verdict.${r.verdict}` } }),
    ).then(
      (found) => session.set((s) => (s.archive?.ref.id === ref.id ? { archive: { ...s.archive, report: found } } : {})),
      () => undefined,
    )
  }

  const names = scanners?.join(', ')
  return (
    <>
      <PageHead title={t('security.title')} lead={t('security.lead')}>
        {ready && <Button onClick={() => void pickAndLoad(backend)}>{t('open.other')}</Button>}
      </PageHead>
      {scanners && (
        <p className="note">
          {names ? t('security.scanners', { names }) : t(backend.kind === 'desktop' ? 'security.scanners.none' : 'security.scanners.web')}
        </p>
      )}
      {!ready && !asking && <NoArchive backend={backend} />}
      {ready && (
        <div className="bar">
          <strong className="path grow">{archive.ref.name}</strong>
          <Button look="primary" icon="security" onClick={scan}>{t('security.go')}</Button>
        </div>
      )}
      {report && (
        <>
          <VerdictCard verdict={report.verdict}>
            <p className="hint">{t('security.counts', { scanned: report.scanned, notScanned: report.notScanned })}</p>
            {report.error && <p className="hint">{report.error}</p>}
          </VerdictCard>
          <h2>{t('security.findings')}</h2>
          {report.findings.length > 0 ? <Findings findings={report.findings} /> : <p>{t('security.nothing')}</p>}
          <p className="note">{t('security.limit')}</p>
        </>
      )}
    </>
  )
}
