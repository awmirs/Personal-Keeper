import { useState } from 'react'
import api, { extractApiError, reorderVault } from '../../lib/api'
import { usePaginatedList, VAULT_PAGE_SIZE } from '../../lib/usePaginatedList'
import type { Bookmark } from '../../types'
import { Trash2, ExternalLink, Edit3, ChevronUp, ChevronDown, X, Loader2 } from 'lucide-react'
import { calculateFractionalPosition } from '../../lib/reorder'
import AutoDirText from '../AutoDirText'
import { useConfirmation } from '../../context/ConfirmationContext'
import { useToast } from '../../context/ToastContext'
import { useViewStore } from '../../stores/viewStore'
import VaultLayout from './VaultLayout'
import ItemHistoryButton from '../history/ItemHistoryButton'

export default function Bookmarks() {
  const { confirm } = useConfirmation()
  const { showError } = useToast()
  const {
    items: bookmarks,
    setItems: setBookmarks,
    loading,
    error,
    nextCursor,
    loadingMore,
    loadMoreError,
    reload: fetchBookmarks,
    loadMore,
  } = usePaginatedList<Bookmark>('/bookmarks', VAULT_PAGE_SIZE.bookmarks)
  const [search, setSearch] = useState('')
  const [showCreate, setShowCreate] = useState(false)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [editForm, setEditForm] = useState({ url: '', title: '', description: '' })
  const [newUrl, setNewUrl] = useState('')
  const [newTitle, setNewTitle] = useState('')
  const [newDescription, setNewDescription] = useState('')
  const [creating, setCreating] = useState(false)
  const [savingId, setSavingId] = useState<string | null>(null)
  const [editOrder, setEditOrder] = useState(false)
  const view = useViewStore((s) => s.views.bookmarks || 'list')
  const [selectedBookmark, setSelectedBookmark] = useState<Bookmark | null>(null)
  const [editingInModal, setEditingInModal] = useState(false)

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault()
    if (creating || !newUrl.trim()) return
    setCreating(true)
    try {
      await api.post('/bookmarks', { url: newUrl, title: newTitle, description: newDescription })
      setNewUrl(''); setNewTitle(''); setNewDescription(''); setShowCreate(false)
      fetchBookmarks()
    } catch (err) { showError('Failed to create: ' + extractApiError(err, 'Unknown error')) }
    finally { setCreating(false) }
  }

  const startEdit = (b: Bookmark) => {
    setEditingId(b.id)
    setEditForm({ url: b.url, title: b.title, description: b.description })
  }

  const startEditInModal = (b: Bookmark) => {
    setSelectedBookmark(b)
    setEditForm({ url: b.url, title: b.title, description: b.description })
    setEditingInModal(true)
  }

  const cancelEdit = () => setEditingId(null)

  const handleUpdate = async (id: string): Promise<boolean> => {
    if (savingId === id) return false
    setSavingId(id)
    try {
      await api.put(`/bookmarks/${id}`, editForm)
      setEditingId(null)
      fetchBookmarks()
      return true
    } catch (err) {
      showError('Failed to update: ' + extractApiError(err, 'Unknown error'))
      return false
    } finally {
      setSavingId(null)
    }
  }

  const handleDelete = async (id: string) => {
    const ok = await confirm('Delete this bookmark?')
    if (!ok) return
    try {
      await api.delete(`/bookmarks/${id}`)
      fetchBookmarks()
    } catch (err) { showError('Failed to delete: ' + extractApiError(err, 'Unknown error')) }
  }

  const moveBookmark = async (index: number, direction: 'up' | 'down') => {
    const newPos = calculateFractionalPosition(filtered, index, direction)
    if (newPos === null) return

    const targetItem = filtered[index]
    const updatedBookmarks = bookmarks.map((b) => (b.id === targetItem.id ? { ...b, position: newPos } : b))
    updatedBookmarks.sort((a, b) => a.position - b.position)
    setBookmarks(updatedBookmarks)

    try {
      await reorderVault('bookmarks', [{ id: targetItem.id, position: newPos }])
    } catch (err) {
      fetchBookmarks()
      showError('Failed to reorder: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const filtered = bookmarks.filter(b =>
      b.url.toLowerCase().includes(search.toLowerCase()) ||
      b.title.toLowerCase().includes(search.toLowerCase()) ||
      b.description.toLowerCase().includes(search.toLowerCase())
  )

  const getPlainTextSnippet = (text: string, maxLen = 120) => {
    if (!text) return ''
    if (text.length <= maxLen) return text
    return text.slice(0, maxLen).trimEnd() + '…'
  }

  const renderBookmark = (b: Bookmark, index: number) => (
      <div
          key={b.id}
          className={`rounded bg-white p-4 shadow dark:bg-gray-800 group flex ${
              view === 'grid' ? 'flex-col h-48 overflow-hidden cursor-pointer' : 'items-start gap-3'
          }`}
          onClick={() => view === 'grid' && setSelectedBookmark(b)}
      >
        {editingId === b.id ? (
            <div className="flex-1 space-y-2" onClick={(e) => e.stopPropagation()}>
              <input type="url" value={editForm.url} onChange={e => setEditForm({...editForm, url: e.target.value})} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
              <input type="text" value={editForm.title} onChange={e => setEditForm({...editForm, title: e.target.value})} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
              <textarea value={editForm.description} onChange={e => setEditForm({...editForm, description: e.target.value})} rows={2} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
              <div className="flex gap-2">
                <button onClick={(e) => { e.stopPropagation(); void handleUpdate(b.id) }} disabled={savingId === b.id} className="flex items-center justify-center gap-1.5 rounded bg-green-600 px-3 py-1 text-white hover:bg-green-700 disabled:opacity-50">
                  {savingId === b.id && <Loader2 size={14} className="animate-spin" />}
                  {savingId === b.id ? 'Saving...' : 'Save'}
                </button>
                <button onClick={(e) => { e.stopPropagation(); cancelEdit() }} disabled={savingId === b.id} className="rounded bg-gray-300 px-3 py-1 dark:bg-gray-600 dark:text-white disabled:opacity-50">Cancel</button>
              </div>
            </div>
        ) : (
            <div className="flex-1 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <a href={b.url} target="_blank" rel="noreferrer" className="flex min-w-0 flex-1 items-center gap-1 font-semibold text-blue-600 hover:underline dark:text-blue-400" onClick={(e) => e.stopPropagation()}>
                  <span className="truncate">{b.title || b.url}</span> <ExternalLink size={16} className="shrink-0" />
                </a>
                <div className="flex shrink-0 items-center gap-1">
                  {editOrder && (
                      <div className="flex flex-col gap-0.5">
                        <button
                            onClick={(e) => { e.stopPropagation(); moveBookmark(index, 'up') }}
                            disabled={index === 0}
                            className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                            title="Move up"
                        >
                          <ChevronUp size={18} />
                        </button>
                        <button
                            onClick={(e) => { e.stopPropagation(); moveBookmark(index, 'down') }}
                            disabled={index === filtered.length - 1}
                            className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                            title="Move down"
                        >
                          <ChevronDown size={18} />
                        </button>
                      </div>
                  )}
                  <div className="flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                    <button onClick={(e) => {
                      e.stopPropagation()
                      if (view === 'grid') {
                        startEditInModal(b)
                      } else {
                        startEdit(b)
                      }
                    }} className="text-gray-400 hover:text-blue-500 p-1"><Edit3 size={20} /></button>
                    <button onClick={(e) => { e.stopPropagation(); handleDelete(b.id) }} className="text-gray-400 hover:text-red-500 p-1"><Trash2 size={20} /></button>
                    <ItemHistoryButton itemType="bookmark" itemId={String(b.id)} onRestored={fetchBookmarks} />
                  </div>
                </div>
              </div>
              <hr className="my-2 border-gray-200 dark:border-gray-700" />
              {view === 'grid' ? (
                  <p className="text-sm text-gray-600 dark:text-gray-400 line-clamp-2">
                    {getPlainTextSnippet(b.description, 100)}
                  </p>
              ) : (
                  b.description && <AutoDirText text={b.description} as="p" className="text-gray-600 dark:text-gray-400 text-sm mt-1" />
              )}
              <p className="text-xs text-gray-400 mt-1">{new Date(b.updated_at * 1000).toLocaleString()}</p>
            </div>
        )}
      </div>
  )

  return (
      <VaultLayout
          title="Bookmarks"
          vaultKey="bookmarks"
          search={search}
          onSearchChange={setSearch}
          editOrder={editOrder}
          onToggleEditOrder={() => setEditOrder(!editOrder)}
          onAdd={() => setShowCreate(!showCreate)}
          addLabel="Add Bookmark"
          loading={loading}
          error={error}
          items={filtered}
          renderItem={renderBookmark}
          loadMore={{
              hasMore: nextCursor !== null,
              loading: loadingMore,
              error: loadMoreError,
              onLoadMore: loadMore,
          }}
          createForm={showCreate && (
              <form onSubmit={handleCreate} className="mb-6 rounded bg-white p-4 shadow dark:bg-gray-800">
                <input type="url" placeholder="URL (required)" value={newUrl} onChange={(e) => setNewUrl(e.target.value)} className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" required />
                <input type="text" placeholder="Title" value={newTitle} onChange={(e) => setNewTitle(e.target.value)} className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                <textarea placeholder="Description" value={newDescription} onChange={(e) => setNewDescription(e.target.value)} rows={2} className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                <div className="flex gap-2">
                  <button type="submit" disabled={creating} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                    {creating && <Loader2 size={16} className="animate-spin" />}
                    {creating ? 'Saving...' : 'Save'}
                  </button>
                  <button type="button" onClick={() => setShowCreate(false)} disabled={creating} className="rounded bg-gray-300 px-4 py-2 dark:bg-gray-600 dark:text-white disabled:opacity-50">Cancel</button>
                </div>
              </form>
          )}
          detailModal={selectedBookmark && (
              <div
                  className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
                  onClick={() => { setSelectedBookmark(null); setEditingInModal(false) }}
              >
                <div
                    className="bg-white dark:bg-gray-800 rounded-lg shadow-xl w-full max-w-2xl max-h-[85vh] overflow-y-auto"
                    onClick={(e) => e.stopPropagation()}
                >
                  {editingInModal ? (
                      <>
                        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
                          <h3 className="text-xl font-bold dark:text-white">Edit Bookmark</h3>
                          <button type="button" onClick={() => { setEditingInModal(false); setSelectedBookmark(null) }} className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"><X size={20} /></button>
                        </div>
                        <div className="p-6 space-y-3">
                          <input type="url" value={editForm.url} onChange={e => setEditForm({...editForm, url: e.target.value})} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                          <input type="text" value={editForm.title} onChange={e => setEditForm({...editForm, title: e.target.value})} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                          <textarea value={editForm.description} onChange={e => setEditForm({...editForm, description: e.target.value})} rows={6} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                          <div className="flex gap-2">
                            <button onClick={async () => { if (await handleUpdate(selectedBookmark.id)) { setEditingInModal(false); setSelectedBookmark(null) } }} disabled={savingId === selectedBookmark.id} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                              {savingId === selectedBookmark.id && <Loader2 size={16} className="animate-spin" />}
                              {savingId === selectedBookmark.id ? 'Saving...' : 'Save'}
                            </button>
                            <button onClick={() => { setSelectedBookmark(null); setEditingInModal(false) }} disabled={savingId === selectedBookmark.id} className="rounded bg-gray-300 px-4 py-2 dark:bg-gray-600 dark:text-white disabled:opacity-50">Cancel</button>
                          </div>
                        </div>
                      </>
                  ) : (
                      <>
                        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
                          <h3 className="text-xl font-bold dark:text-white">{selectedBookmark.title || selectedBookmark.url}</h3>
                          <button onClick={() => setSelectedBookmark(null)} className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"><X size={20} /></button>
                        </div>
                        <div className="p-6 space-y-3">
                          <div>
                            <label className="text-xs text-gray-500 uppercase">URL</label>
                            <a href={selectedBookmark.url} target="_blank" rel="noreferrer" className="text-blue-500 hover:underline block">{selectedBookmark.url}</a>
                          </div>
                          {selectedBookmark.description && (
                              <div>
                                <label className="text-xs text-gray-500 uppercase">Description</label>
                                <AutoDirText text={selectedBookmark.description} as="p" className="dark:text-white whitespace-pre-wrap" />
                              </div>
                          )}
                        </div>
                        <div className="border-t border-gray-200 dark:border-gray-700 p-4 text-xs text-gray-400">
                          Last updated: {new Date(selectedBookmark.updated_at * 1000).toLocaleString()}
                        </div>
                      </>
                  )}
                </div>
              </div>
          )}
      />
  )
}
