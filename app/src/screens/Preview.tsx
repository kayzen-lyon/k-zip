import { useEffect, useState } from 'react'
import { type Backend, EngineError, type Entry } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import type { OpenArchive } from '../state/session.ts'
import { Button, Dialog } from '../ui/parts.tsx'

const MAX = 32 * 1024 * 1024
const TEXT_SHOWN = 200_000
const IMAGES: Record<string, string> = {
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',
  avif: 'image/avif', bmp: 'image/bmp', svg: 'image/svg+xml',
}

type Content = { kind: 'image'; url: string } | { kind: 'text'; text: string } | { kind: 'none'; message: string }

const extensionOf = (path: string) => path.split('.').pop()?.toLowerCase() ?? ''

/** Du texte si les premiers octets n'ont pas de caractère nul. Rien n'est jamais exécuté. */
function toText(data: Uint8Array): string | null {
  const head = data.subarray(0, TEXT_SHOWN)
  if (head.subarray(0, 4096).includes(0)) return null
  return new TextDecoder().decode(head) + (data.length > TEXT_SHOWN ? '\n…' : '')
}

export function Preview({ backend, archive, entry, onClose }: {
  backend: Backend
  archive: OpenArchive
  entry: Entry
  onClose: () => void
}) {
  const t = useT()
  const [content, setContent] = useState<Content | null>(null)

  useEffect(() => {
    let url: string | null = null
    let gone = false
    const show = (next: Content) => !gone && setContent(next)
    async function read() {
      if ((entry.size ?? 0) > MAX) return show({ kind: 'none', message: t('explorer.preview.large') })
      try {
        const data = await backend.preview(archive.ref, entry.index, archive.password)
        const type = IMAGES[extensionOf(entry.path)]
        const text = type ? null : toText(data)
        if (type) {
          url = URL.createObjectURL(new Blob([data], { type }))
          show({ kind: 'image', url })
        } else show(text === null ? { kind: 'none', message: t('explorer.preview.none') } : { kind: 'text', text })
      } catch (cause) {
        show({ kind: 'none', message: EngineError.from(cause).message })
      }
    }
    void read()
    return () => {
      gone = true
      if (url) URL.revokeObjectURL(url)
    }
    // Un aperçu correspond à une entrée et une seule.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [entry.index, archive.ref.id])

  return (
    <Dialog title={entry.path} onClose={onClose}>
      <div className="preview">
        {content === null && <p role="status">{t('open.loading')}</p>}
        {content?.kind === 'image' && <img src={content.url} alt="" />}
        {content?.kind === 'text' && <pre tabIndex={0}>{content.text}</pre>}
        {content?.kind === 'none' && <p>{content.message}</p>}
      </div>
      <div className="dialog-actions"><Button onClick={onClose}>{t('action.close')}</Button></div>
    </Dialog>
  )
}
