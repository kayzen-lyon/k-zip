import { useEffect, useState } from 'react'
import type { Capability } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import { Button, PageHead, type ScreenProps } from '../ui/parts.tsx'

const SITE = 'https://zip.kayzen-lyon.com/'
const SOURCE = 'https://github.com/kayzen-lyon/k-zip'

export function About({ backend }: ScreenProps) {
  const t = useT()
  const [formats, setFormats] = useState<Capability[]>([])
  useEffect(() => {
    void backend.formats().then(setFormats, () => undefined)
  }, [backend])
  const mark = (yes: boolean) => (yes ? t('yes') : t('no'))
  return (
    <>
      <PageHead title={t('about.title')} lead={t('about.text')}>
        <Button onClick={() => backend.openUrl(SITE)}>{t('about.site')}</Button>
        <Button onClick={() => backend.openUrl(SOURCE)}>{t('about.source')}</Button>
        <Button onClick={() => backend.openUrl(`${SOURCE}/blob/main/THIRD_PARTY_NOTICES.md`)}>{t('about.licenses')}</Button>
      </PageHead>
      <p>{t('about.version', { v: __APP_VERSION__ })}</p>
      <p className="note">{t('about.network')}</p>
      <h2>{t('about.formats')}</h2>
      <table className="listing">
        <thead>
          <tr><th>{t('compress.format')}</th><th>{t('about.formats.read')}</th><th>{t('about.formats.create')}</th><th>{t('about.formats.encrypt')}</th></tr>
        </thead>
        <tbody>
          {formats.map((f) => (
            <tr key={f.id}><td>{f.label}</td><td>{mark(f.read)}</td><td>{mark(f.create)}</td><td>{mark(f.encrypt)}</td></tr>
          ))}
        </tbody>
      </table>
      <p className="hint">{t('about.rar')}</p>
    </>
  )
}
