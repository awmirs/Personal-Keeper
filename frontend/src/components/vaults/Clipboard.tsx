import { useState } from 'react'
import api, { extractApiError, reorderVault } from '../../lib/api'
import { usePaginatedList, VAULT_PAGE_SIZE } from '../../lib/usePaginatedList'
import type { ClipboardItem } from '../../types'
import { Trash2, Copy, Check, ChevronUp, ChevronDown, X, Loader2 } from 'lucide-react'
import { calculateFractionalPosition } from '../../lib/reorder'
import AutoDirText from '../AutoDirText'
import { useConfirmation } from '../../context/ConfirmationContext'
import { useToast } from '../../context/ToastContext'
import { useViewStore } from '../../stores/viewStore'
import VaultLayout from './VaultLayout'
import ItemHistoryButton from '../history/ItemHistoryButton'

export default function Clipboard() {
  const { confirm } = useConfirmation()
  const { showError } = useToast()
  const {
    items,
    setItems,
    loading,
    error,
    nextCursor,
    loadingMore,
    loadMoreError,
    reload: fetchItems,
    loadMore,
  } = usePaginatedList<ClipboardItem>('/clipboard', VAULT_PAGE_SIZE.clipboard)
  const [search, setSearch] = useState('')
  const [showCreate, setShowCreate] = useState(false)
  const [newContent, setNewContent] = useState('')
  const [creating, setCreating] = useState(false)
  const [copiedId, setCopiedId] = useState<string | null>(null)
  const [editOrder, setEditOrder] = useState(false)
  const view = useViewStore((s) => s.views.clipboard || 'list')
  const [selectedItem, setSelectedItem] = useState<ClipboardItem | null>(null)

  const getPlainTextSnippet = (text: string, maxLen = 150) => {
    if (text.length <= maxLen) return text
    return text.slice(0, maxLen).trimEnd() + '…'
  }

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault()
    if (creating || !newContent.trim()) return
    setCreating(true)
    try {
      await api.post('/clipboard', { content: newContent, persist_to_disk: true })
      setNewContent('')
      setShowCreate(false)
      fetchItems()
    } catch (err) {
      showError('Failed to create: ' + extractApiError(err, 'Unknown error'))
    } finally {
      setCreating(false)
    }
  }

  const moveItem = async (index: number, direction: 'up' | 'down') => {
    const newPos = calculateFractionalPosition(filtered, index, direction)
    if (newPos === null) return

    const targetItem = filtered[index]
    const updatedItems = items.map((it) => (it.id === targetItem.id ? { ...it, position: newPos } : it))
    updatedItems.sort((a, b) => a.position - b.position)
    setItems(updatedItems)

    try {
      await reorderVault('clipboard', [{ id: targetItem.id, position: newPos }])
    } catch (err) {
      fetchItems()
      showError('Failed to reorder: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const handleDelete = async (id: string) => {
    const ok = await confirm('Delete this snippet?')
    if (!ok) return
    try {
      await api.delete(`/clipboard/${id}`)
      fetchItems()
    } catch (err) {
      showError('Failed to delete: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const copyToClipboard = async (text: string, id: string) => {
    try {
      await navigator.clipboard.writeText(text)
      setCopiedId(id)
      setTimeout(() => setCopiedId(null), 2000)
    } catch {
      const textarea = document.createElement('textarea')
      textarea.value = text
      document.body.appendChild(textarea)
      textarea.select()
      document.execCommand('copy')
      document.body.removeChild(textarea)
      setCopiedId(id)
      setTimeout(() => setCopiedId(null), 2000)
    }
  }

  const filtered = items.filter((item) =>
      item.content.toLowerCase().includes(search.toLowerCase())
  )

  const renderItem = (item: ClipboardItem, index: number) => (
      <div
          key={item.id}
          className={`rounded bg-white p-4 shadow dark:bg-gray-800 group relative flex flex-col ${
              view === 'grid' ? 'h-64 overflow-hidden cursor-pointer' : ''
          }`}
          onClick={() => view === 'grid' && setSelectedItem(item)}
      >
        <div className="flex justify-between items-start mb-2">
          {view === 'grid' ? (
              <p className="text-sm text-gray-600 dark:text-gray-300 whitespace-pre-wrap line-clamp-3 flex-1">
                {getPlainTextSnippet(item.content, 150)}
              </p>
          ) : (
              <AutoDirText
                  text={item.content}
                  className="whitespace-pre-wrap font-sans text-gray-700 dark:text-gray-300 flex-1"
                  as="div"
              />
          )}
          <div className="flex gap-2 ml-2">
            {editOrder && (
                <div className="flex flex-col gap-0.5">
                  <button
                      onClick={(e) => { e.stopPropagation(); moveItem(index, 'up') }}
                      disabled={index === 0}
                      className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                      title="Move up"
                  >
                    <ChevronUp size={18} />
                  </button>
                  <button
                      onClick={(e) => { e.stopPropagation(); moveItem(index, 'down') }}
                      disabled={index === filtered.length - 1}
                      className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                      title="Move down"
                  >
                    <ChevronDown size={18} />
                  </button>
                </div>
            )}
            <button
                onClick={(e) => { e.stopPropagation(); copyToClipboard(item.content, item.id) }}
                className="text-gray-400 hover:text-blue-500 transition p-1"
                title="Copy to clipboard"
            >
              {copiedId === item.id ? <Check size={20} className="text-green-500" /> : <Copy size={20} />}
            </button>
            <button
                onClick={(e) => { e.stopPropagation(); handleDelete(item.id) }}
                className="text-gray-400 hover:text-red-500 opacity-0 group-hover:opacity-100 transition-opacity p-1"
                title="Delete"
            >
              <Trash2 size={20} />
            </button>
            <ItemHistoryButton itemType="clipboard" itemId={String(item.id)} onRestored={fetchItems} />
          </div>
        </div>
        <p className="text-xs text-gray-400 mt-1">
          {new Date(item.updated_at * 1000).toLocaleString()}
        </p>
      </div>
  )

  return (
      <VaultLayout
          title="Clipboard"
          vaultKey="clipboard"
          search={search}
          onSearchChange={setSearch}
          editOrder={editOrder}
          onToggleEditOrder={() => setEditOrder(!editOrder)}
          onAdd={() => setShowCreate(!showCreate)}
          addLabel="New Snippet"
          loading={loading}
          error={error}
          items={filtered}
          renderItem={renderItem}
          loadMore={{
              hasMore: nextCursor !== null,
              loading: loadingMore,
              error: loadMoreError,
              onLoadMore: loadMore,
          }}
          createForm={showCreate && (
              <form onSubmit={handleCreate} className="mb-6 rounded bg-white p-4 shadow dark:bg-gray-800">
                <textarea
                    placeholder="Paste your text here..."
                    value={newContent}
                    onChange={(e) => setNewContent(e.target.value)}
                    rows={4}
                    className="mb-3 w-full rounded border p-2 font-mono dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                    required
                />
                <div className="flex gap-2">
                  <button type="submit" disabled={creating} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                    {creating && <Loader2 size={16} className="animate-spin" />}
                    {creating ? 'Saving...' : 'Save'}
                  </button>
                  <button
                      type="button"
                      onClick={() => setShowCreate(false)}
                      disabled={creating}
                      className="rounded bg-gray-300 px-4 py-2 dark:bg-gray-600 dark:text-white disabled:opacity-50"
                  >
                    Cancel
                  </button>
                </div>
              </form>
          )}
          detailModal={selectedItem && (
              <div
                  className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
                  onClick={() => setSelectedItem(null)}
              >
                <div
                    className="bg-white dark:bg-gray-800 rounded-lg shadow-xl w-full max-w-2xl max-h-[85vh] overflow-y-auto"
                    onClick={(e) => e.stopPropagation()}
                >
                  <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
                    <h3 className="text-xl font-bold dark:text-white">Clipboard Snippet</h3>
                    <button
                        onClick={() => setSelectedItem(null)}
                        className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"
                    >
                      <X size={20} />
                    </button>
                  </div>
                  <div className="p-6">
                    <AutoDirText
                        text={selectedItem.content}
                        className="whitespace-pre-wrap font-sans text-gray-700 dark:text-gray-300"
                        as="div"
                    />
                  </div>
                  <div className="border-t border-gray-200 dark:border-gray-700 p-4 text-xs text-gray-400">
                    Last updated: {new Date(selectedItem.updated_at * 1000).toLocaleString()}
                  </div>
                </div>
              </div>
          )}
      />
  )
}
