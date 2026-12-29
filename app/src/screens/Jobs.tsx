import { useT } from '../i18n/index.ts'
import { type RunningJob, running } from '../state/jobs.ts'
import { useSettings } from '../state/settings.ts'
import { size } from '../ui/format.ts'
import { Button, PageHead, Say, type ScreenProps } from '../ui/parts.tsx'

export function JobProgress({ job, backend }: ScreenProps & { job: RunningJob }) {
  const t = useT()
  const { language } = useSettings()
  const p = job.progress
  const known = p !== null && p.totalBytes > 0
  return (
    <div className="progress">
      <div className="grow">
        <strong><Say text={job.title} /></strong>
        <progress aria-label={t('job.running')} {...(known ? { value: Math.min(p.doneBytes, p.totalBytes), max: p.totalBytes } : {})} />
        <span className="hint path">
          {known && backend.kind === 'desktop' && `${size(p.doneBytes, language)} / ${size(p.totalBytes, language)} · `}
          {p?.current ?? t('job.running')}
        </span>
      </div>
      <Button look="quiet" icon="close" onClick={() => backend.cancel(job.id)}>{t('action.cancel')}</Button>
    </div>
  )
}

export function Jobs({ backend }: ScreenProps) {
  const t = useT()
  const { jobs } = running.use()
  return (
    <>
      <PageHead title={t('jobs.title')} lead={t('jobs.lead')} />
      {jobs.length === 0
        ? <p className="empty">{t('jobs.none')}</p>
        : jobs.map((j) => <JobProgress key={j.id} job={j} backend={backend} />)}
    </>
  )
}
