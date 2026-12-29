import { useT } from '../i18n/index.ts'
import { type JobEntry, history } from '../state/jobs.ts'
import { useSettings } from '../state/settings.ts'
import { Button, PageHead, Say, type ScreenProps } from '../ui/parts.tsx'

export function HistoryList({ entries, backend }: ScreenProps & { entries: JobEntry[] }) {
  const t = useT()
  const { language } = useSettings()
  return (
    <ul className="rows">
      {entries.map((e) => (
        <li key={e.id}>
          <span className={`state ${e.status}`}>{t(`job.${e.status}`)}</span>
          <div className="grow">
            <strong><Say text={e.title} /></strong>
            <span className="hint">
              {e.result && <Say text={e.result} />} {e.detail}
            </span>
          </div>
          <time className="hint" dateTime={new Date(e.at).toISOString()}>
            {new Date(e.at).toLocaleString(language, { dateStyle: 'short', timeStyle: 'short' })}
          </time>
          {e.path && backend.desktop && (
            <Button look="quiet" onClick={() => e.path && backend.desktop?.reveal(e.path)}>{t('action.reveal')}</Button>
          )}
        </li>
      ))}
    </ul>
  )
}

export function History({ backend }: ScreenProps) {
  const t = useT()
  const { entries } = history.use()
  const { history: kept } = useSettings()
  return (
    <>
      <PageHead title={t('history.title')} lead={t('history.lead')}>
        {entries.length > 0 && <Button onClick={() => history.set({ entries: [] })}>{t('action.clear')}</Button>}
      </PageHead>
      {entries.length > 0
        ? <HistoryList entries={entries} backend={backend} />
        : <p className="empty">{t(kept ? 'history.none' : 'history.off')}</p>}
    </>
  )
}
