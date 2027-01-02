import { useEffect, useState } from 'react'
import type { Backend } from './engine/index.ts'
import { type Key, useT } from './i18n/index.ts'
import { About } from './screens/About.tsx'
import { Automation } from './screens/Automation.tsx'
import { Compress } from './screens/Compress.tsx'
import { Explorer } from './screens/Explorer.tsx'
import { Extract } from './screens/Extract.tsx'
import { History } from './screens/History.tsx'
import { Home } from './screens/Home.tsx'
import { JobProgress, Jobs } from './screens/Jobs.tsx'
import { Security } from './screens/Security.tsx'
import { Settings } from './screens/Settings.tsx'
import { notice, running } from './state/jobs.ts'
import { ROUTES, type Route, answerPassword, go, goBack, receive, refusePassword, session } from './state/session.ts'
import { useSettings } from './state/settings.ts'
import { Icon } from './ui/Icon.tsx'
import { Button, Dialog, PasswordInput, Say } from './ui/parts.tsx'

const NOTICE_MS = 9000
/** Sur téléphone, le reste passe derrière « Plus ». */
const TABS: Route[] = ['home', 'explorer', 'compress', 'security']

function Screen({ backend, route, dragging }: { backend: Backend; route: Route; dragging: boolean }) {
  switch (route) {
    case 'home': return <Home backend={backend} dragging={dragging} />
    case 'explorer': return <Explorer backend={backend} />
    case 'compress': return <Compress backend={backend} />
    case 'extract': return <Extract backend={backend} />
    case 'security': return <Security backend={backend} />
    case 'jobs': return <Jobs backend={backend} />
    case 'history': return <History backend={backend} />
    case 'automation': return <Automation backend={backend} />
    case 'settings': return <Settings backend={backend} />
    case 'about': return <About backend={backend} />
  }
}

function PasswordDialog({ backend }: { backend: Backend }) {
  const t = useT()
  const { asking, archive } = session.use()
  const [password, setPassword] = useState('')
  if (!asking || !archive) return null
  return (
    <Dialog title={t('password.title')} onClose={refusePassword}>
      <form onSubmit={(e) => { e.preventDefault(); setPassword(''); void answerPassword(backend, password) }}>
        <p className="path"><strong>{archive.ref.name}</strong></p>
        <p>{t('password.text')}</p>
        {asking === 'wrong' && <p className="alert" role="alert">{t('password.wrong')}</p>}
        <PasswordInput label={t('password.label')} value={password} onChange={setPassword} autoFocus />
        <div className="dialog-actions">
          <Button onClick={refusePassword}>{t('action.cancel')}</Button>
          <Button type="submit" look="primary" disabled={password === ''}>{t('password.submit')}</Button>
        </div>
      </form>
    </Dialog>
  )
}

function Notice({ backend }: { backend: Backend }) {
  const t = useT()
  const { entry } = notice.use()
  const { jobs } = running.use()
  useEffect(() => {
    if (!entry) return
    const timer = setTimeout(() => notice.set({ entry: null }), NOTICE_MS)
    return () => clearTimeout(timer)
  }, [entry])
  return (
    <div className="dock">
      {jobs.map((j) => <JobProgress key={j.id} job={j} backend={backend} />)}
      <div role="status">
        {entry && (
          <div className={`notice ${/^verdict\.(?!clean)/.test(entry.result?.key ?? '') ? 'warn' : entry.status}`}>
            <div className="grow">
              <strong>{entry.result && <Say text={entry.result} />}</strong>
              {(entry.detail ?? entry.path) && <span className="hint path">{entry.detail ?? entry.path}</span>}
            </div>
            {entry.path && backend.desktop && <Button look="quiet" onClick={() => entry.path && backend.desktop?.reveal(entry.path)}>{t('action.reveal')}</Button>}
            <button type="button" className="icon-button" aria-label={t('action.close')} onClick={() => notice.set({ entry: null })}><Icon name="close" size={16} /></button>
          </div>
        )}
      </div>
    </div>
  )
}

function Navigation({ route }: { route: Route }) {
  const t = useT()
  const { jobs } = running.use()
  const { menu: more } = session.use()
  const extra = !TABS.includes(route)
  return (
    <nav className={`side ${more ? 'is-open' : ''}`} aria-label={t('nav.label')}>
      <button type="button" className="brand" onClick={() => go('home')}>
        <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" width="34" height="34" />
        <span><strong>K. Zip</strong><small>by KAYZEN</small></span>
      </button>
      <ul>
        {ROUTES.map((r) => (
          <li key={r} className={TABS.includes(r) ? 'tab' : 'extra'}>
            <button type="button" aria-current={r === route ? 'page' : undefined} onClick={() => go(r)}>
              <Icon name={r} />
              <span>{t(`nav.${r}` satisfies Key)}</span>
              {r === 'jobs' && jobs.length > 0 && <b className="count">{jobs.length}</b>}
            </button>
          </li>
        ))}
        <li className="more">
          <button type="button" aria-expanded={more} aria-current={extra ? 'page' : undefined} onClick={() => session.set({ menu: !more })}>
            <Icon name="more" /><span>{t('nav.more')}</span>
          </button>
        </li>
      </ul>
    </nav>
  )
}

export function App({ backend }: { backend: Backend }) {
  const t = useT()
  const { language, reduceMotion } = useSettings()
  const { route, error } = session.use()
  const [dragging, setDragging] = useState(false)

  useEffect(() => backend.onBack?.(() => {
    const dialog = document.querySelector('dialog[open]')
    // Même chemin que la touche Échap : la fenêtre se ferme proprement.
    dialog?.dispatchEvent(new Event('cancel', { cancelable: true }))
    return dialog !== null || goBack()
  }), [backend])
  useEffect(() => backend.onLaunch((launch) => receive(backend, launch)), [backend])
  useEffect(
    () => backend.onDrop({
      over: setDragging,
      drop: (items) => receive(backend, { action: session.get().route === 'compress' ? 'compress' : 'open', items }),
    }),
    [backend],
  )
  useEffect(() => {
    document.documentElement.lang = language
    document.documentElement.toggleAttribute('data-calm', reduceMotion)
  }, [language, reduceMotion])
  // Un lecteur d'écran annonce ainsi chaque changement d'écran.
  useEffect(() => document.querySelector<HTMLElement>('main h1')?.focus({ preventScroll: true }), [route])

  return (
    <div className={`shell ${dragging ? 'is-dragging' : ''}`}>
      <a className="skip" href="#contenu">{t('nav.skip')}</a>
      <Navigation route={route} />
      <main id="contenu">
        {error && <p className="alert" role="alert"><Say text={{ key: `error.${error.code}` as Key }} /> {error.message}</p>}
        <Screen backend={backend} route={route} dragging={dragging} />
      </main>
      <Notice backend={backend} />
      <PasswordDialog backend={backend} />
    </div>
  )
}
