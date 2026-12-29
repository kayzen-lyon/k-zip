import { useT } from '../i18n/index.ts'
import { load, session } from '../state/session.ts'
import { Strata } from '../ui/Strata.tsx'
import { Button, type ScreenProps } from '../ui/parts.tsx'

export async function pickAndLoad(backend: ScreenProps['backend']): Promise<void> {
  const archive = await backend.pickArchive()
  if (archive) await load(backend, archive)
}

/** Écran d'attente commun à ceux qui travaillent sur une archive ouverte. */
export function NoArchive({ backend }: ScreenProps) {
  const t = useT()
  const { loading, archive } = session.use()
  if (loading) return <p className="empty" role="status">{t('open.loading')}</p>
  if (archive) return null
  return (
    <div className="blank">
      <Strata size={104} />
      <h2>{t('open.none')}</h2>
      <p className="hint">{t('open.none.text')}</p>
      <Button look="primary" icon="folder" onClick={() => void pickAndLoad(backend)}>{t('open.archive')}</Button>
    </div>
  )
}
