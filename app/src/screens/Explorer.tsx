import { useMemo, useState } from 'react'
import type { Backend, WriteOptions } from '../engine/backend.ts'
import { useT } from '../i18n/index.ts'
import { runJob } from '../state/jobs.ts'
import { type OpenArchive, go, load, session, withPassword } from '../state/session.ts'
import { limitsOf, settings, useSettings } from '../state/settings.ts'
import { Icon } from '../ui/Icon.tsx'
import { type Row, date, rowsIn, search, size, weights } from '../ui/format.ts'
import { Button, PageHead, type ScreenProps } from '../ui/parts.tsx'
import { NoArchive, pickAndLoad } from './NoArchive.tsx'
import { Preview } from './Preview.tsx'
import { FORMATS, canEncrypt, formatOf, writeOptions } from './formats.ts'

const PAGE = 300

export function testArchive(backend: Backend, { ref }: OpenArchive): void {
  void withPassword((password) =>
    runJob(
      { key: 'job.test', params: { name: ref.name } },
      (job) => backend.test(job, ref, password, limitsOf(settings.get())),
      ({ files, failures }) => {
        const damaged = failures.length
        const params = { n: damaged || files, total: files + damaged }
        return { text: { key: damaged > 0 ? 'job.damaged' : 'job.tested', params } }
      },
    ),
  )
}

function WeightBar({ archive }: { archive: OpenArchive }) {
  const t = useT()
  const { language } = useSettings()
  const parts = useMemo(() => weights(archive.inspection?.entries ?? []), [archive.inspection])
  if (parts.length === 0) return null
  return (
    <figure className="weight">
      <figcaption>{t('explorer.weight')}</figcaption>
      <div className="weight-bar" aria-hidden="true">
        {parts.map((p, n) => <span key={p.extension} className={`w${n}`} style={{ flexGrow: Math.max(p.share, 0.01) }} />)}
      </div>
      <ul>
        {parts.map((p, n) => (
          <li key={p.extension}><i className={`w${n}`} aria-hidden="true" />{p.extension} <span className="hint">{size(p.bytes, language)}</span></li>
        ))}
      </ul>
    </figure>
  )
}

function ExpertTools({ backend, archive }: { backend: Backend; archive: OpenArchive }) {
  const t = useT()
  const { selection } = session.use()
  const [target, setTarget] = useState('7z')
  const { ref, inspection } = archive
  const current = inspection ? formatOf(inspection.summary.format) : null

  function convert() {
    const name = `${ref.name.replace(/\.(tar\.\w+|\w+)$/i, '')}.${target}`
    void withPassword(async (password) => {
      if (password && !canEncrypt(target) && !window.confirm(t('explorer.convert.clear'))) return
      const write = writeOptions(target, { password: canEncrypt(target) ? password : null })
      await runJob(
        { key: 'job.convert', params: { name: ref.name } },
        (job) => backend.convert(job, ref, name, write, password, limitsOf(settings.get())),
        ({ name: made, bytes, path, skipped: n = 0 }) => ({
          text: { key: n > 0 ? 'job.createdPartial' : 'job.created', params: { name: made, size: size(bytes, settings.get().language), n } }, path,
        }),
      )
    })
  }

  function change(write: WriteOptions, edit: { remove: string[]; add: { id: string; name: string; size: number; directory: boolean }[] }) {
    void withPassword(async (password) => {
      await runJob(
        { key: 'job.edit', params: { name: ref.name } },
        async (job) => {
          await backend.desktop?.edit(job, ref, { ...write, password }, edit, limitsOf(settings.get()))
          return true
        },
        () => ({ text: { key: 'job.done' }, path: ref.path }),
      )
      await load(backend, ref, password)
    })
  }

  function remove() {
    const paths = inspection?.entries.filter((e) => selection.has(e.index)).map((e) => e.path) ?? []
    if (current && window.confirm(t('explorer.edit.confirm', { n: paths.length }))) change(writeOptions(current), { remove: paths, add: [] })
  }

  async function add() {
    const items = await backend.pickFiles()
    if (current && items.length > 0) change(writeOptions(current), { remove: [], add: items })
  }

  return (
    <div className="tools">
      <label className="inline">
        {t('explorer.convert')}
        <select value={target} onChange={(e) => setTarget(e.target.value)}>
          {FORMATS.map((f) => <option key={f}>{f}</option>)}
        </select>
      </label>
      <Button onClick={convert}>{t('explorer.convert.submit')}</Button>
      <Button onClick={() => testArchive(backend, archive)}>{t('action.test')}</Button>
      {backend.desktop && current && (
        <>
          <Button onClick={() => void add()}>{t('explorer.edit.add')}</Button>
          {selection.size > 0 && <Button onClick={remove}>{t('explorer.edit.remove', { n: selection.size })}</Button>}
        </>
      )}
    </div>
  )
}

function Listing({ rows, onOpen, onPreview }: { rows: Row[]; onOpen: (name: string) => void; onPreview: (row: Row) => void }) {
  const t = useT()
  const { language } = useSettings()
  const { selection } = session.use()
  const [shown, setShown] = useState(PAGE)
  const all = rows.flatMap((r) => r.indices)
  const every = (indices: number[]) => indices.length > 0 && indices.every((i) => selection.has(i))

  function toggle(indices: number[]) {
    const next = new Set(selection)
    const off = every(indices)
    indices.forEach((i) => (off ? next.delete(i) : next.add(i)))
    session.set({ selection: next })
  }

  if (rows.length === 0) return <p className="empty">{t('explorer.empty')}</p>
  return (
    <>
      <table className="listing">
        <thead>
          <tr>
            <th className="pick"><input type="checkbox" aria-label={t('explorer.selectAll')} checked={every(all)} onChange={() => toggle(all)} /></th>
            <th>{t('explorer.name')}</th>
            <th className="num">{t('explorer.size')}</th>
            <th className="num wide">{t('explorer.packed')}</th>
            <th className="wide">{t('explorer.modified')}</th>
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, shown).map((r) => (
            <tr key={r.key} className={every(r.indices) ? 'is-on' : ''}>
              <td className="pick"><input type="checkbox" aria-label={t('explorer.select', { name: r.name })} checked={every(r.indices)} onChange={() => toggle(r.indices)} /></td>
              <td>
                <button type="button" className="entry" onClick={() => (r.entry ? onPreview(r) : onOpen(r.name))}>
                  <Icon name={r.entry ? 'file' : 'folder'} size={18} />
                  <bdi>{r.name}</bdi>
                  {r.entry?.encrypted && <span className="lock"><Icon name="lock" size={14} /><span className="sr">{t('explorer.encrypted')}</span></span>}
                </button>
              </td>
              <td className="num">{size(r.size, language)}</td>
              <td className="num wide">{size(r.packed, language)}</td>
              <td className="wide">{date(r.entry?.modified ?? null, language)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {rows.length > shown && <Button onClick={() => setShown(shown + PAGE)}>{t('action.more', { n: rows.length - shown })}</Button>}
    </>
  )
}

export function Explorer({ backend }: ScreenProps) {
  const t = useT()
  const { language, expert } = useSettings()
  const { archive, selection } = session.use()
  const [folder, setFolder] = useState('')
  const [text, setText] = useState('')
  const [preview, setPreview] = useState<Row | null>(null)
  const entries = archive?.inspection?.entries
  const rows = useMemo(() => (entries ? (text ? search(entries, text) : rowsIn(entries, folder)) : []), [entries, folder, text])

  if (!archive?.inspection) {
    return (
      <>
        <PageHead title={t('nav.explorer')} />
        <NoArchive backend={backend} />
      </>
    )
  }
  const { summary } = archive.inspection
  const crumbs = folder ? folder.split('/') : []
  return (
    <>
      <PageHead
        title={archive.ref.name}
        lead={`${summary.label} · ${t('explorer.summary', { files: summary.files, size: size(summary.declaredBytes, language) })}`}
      >
        <Button onClick={() => void pickAndLoad(backend)}>{t('open.other')}</Button>
        <Button icon="security" onClick={() => go('security')}>{t('action.scan')}</Button>
        <Button look="primary" icon="extract" onClick={() => go('extract')}>
          {selection.size > 0 ? t('action.extractSome', { n: selection.size }) : t('action.extractAll')}
        </Button>
      </PageHead>
      <WeightBar archive={archive} />
      {expert && <ExpertTools backend={backend} archive={archive} />}
      <div className="bar">
        <nav className="crumbs" aria-label={t('explorer.root')}>
          <button type="button" onClick={() => setFolder('')}>{t('explorer.root')}</button>
          {crumbs.map((c, n) => (
            <span key={n}>
              <Icon name="chevron" size={14} />
              <button type="button" onClick={() => setFolder(crumbs.slice(0, n + 1).join('/'))}><bdi>{c}</bdi></button>
            </span>
          ))}
        </nav>
        <label className="search">
          <Icon name="search" size={18} />
          <input type="search" placeholder={t('explorer.search')} aria-label={t('explorer.search')} value={text} onChange={(e) => setText(e.target.value)} />
        </label>
      </div>
      <Listing
        key={`${archive.ref.id}|${folder}|${text}`}
        rows={rows}
        onOpen={(name) => setFolder(folder ? `${folder}/${name}` : name)}
        onPreview={setPreview}
      />
      {preview?.entry && <Preview backend={backend} archive={archive} entry={preview.entry} onClose={() => setPreview(null)} />}
    </>
  )
}
