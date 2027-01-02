import { useT } from '../i18n/index.ts'
import { history } from '../state/jobs.ts'
import { go, receive } from '../state/session.ts'
import { Icon, type IconName } from '../ui/Icon.tsx'
import { Strata } from '../ui/Strata.tsx'
import { Button, type ScreenProps } from '../ui/parts.tsx'
import { HistoryList } from './History.tsx'

export function Home({ backend, dragging }: ScreenProps & { dragging: boolean }) {
  const t = useT()
  const { entries } = history.use()

  async function openFor(action: 'extract' | 'scan' | 'open') {
    const archive = await backend.pickArchive()
    if (archive) receive(backend, { action, items: [{ ...archive, directory: false }] })
  }

  const actions: { name: string; text: string; icon: IconName; run: () => void }[] = [
    { name: t('home.compress'), text: t('home.compress.text'), icon: 'compress', run: () => go('compress') },
    { name: t('home.extract'), text: t('home.extract.text'), icon: 'extract', run: () => void openFor('extract') },
    { name: t('home.scan'), text: t('home.scan.text'), icon: 'security', run: () => void openFor('scan') },
  ]

  return (
    <div className="home">
      <h1 tabIndex={-1}>{t('home.title')}</h1>
      <p className="lead">{t(backend.kind === 'desktop' ? 'home.lead.desktop' : 'home.lead.web')}</p>
      <div className={`drop ${dragging ? 'is-over' : ''}`}>
        <Strata open={dragging} />
        <div>
          <p className="drop-title">{t(dragging ? 'home.drop.over' : backend.kind === 'mobile' ? 'home.pick' : 'home.drop')}</p>
          <p className="hint">{t('home.drop.hint')}</p>
          <Button look="primary" icon="folder" onClick={() => void openFor('open')}>{t('open.archive')}</Button>
        </div>
      </div>
      <div className="three">
        {actions.map((a) => (
          <button key={a.icon} type="button" className="action-card" onClick={a.run}>
            <span className="action-icon"><Icon name={a.icon} size={26} /></span>
            <span className="action-name">{a.name}</span>
            <span className="hint">{a.text}</span>
          </button>
        ))}
      </div>
      {entries.length > 0 && (
        <section>
          <h2>{t('home.recent')}</h2>
          <HistoryList entries={entries.slice(0, 4)} backend={backend} />
        </section>
      )}
    </div>
  )
}
