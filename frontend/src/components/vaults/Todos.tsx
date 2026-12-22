import { useState } from 'react'
import api, { extractApiError, reorderVault } from '../../lib/api'
import { usePaginatedList, VAULT_PAGE_SIZE } from '../../lib/usePaginatedList'
import type { Todo } from '../../types'
import { Trash2, CheckCircle, Circle, ChevronUp, ChevronDown, X, Loader2 } from 'lucide-react'
import { calculateFractionalPosition } from '../../lib/reorder'
import AutoDirText from '../AutoDirText'
import { useConfirmation } from '../../context/ConfirmationContext'
import { useToast } from '../../context/ToastContext'
import { useViewStore } from '../../stores/viewStore'
import VaultLayout from './VaultLayout'
import ItemHistoryButton from '../history/ItemHistoryButton'

export default function Todos() {
  const { confirm } = useConfirmation()
  const { showError } = useToast()
  const {
    items: todos,
    setItems: setTodos,
    loading,
    error,
    nextCursor,
    loadingMore,
    loadMoreError,
    reload: fetchTodos,
    loadMore,
  } = usePaginatedList<Todo>('/todos', VAULT_PAGE_SIZE.todos)
  const [search, setSearch] = useState('')
  const [showCreate, setShowCreate] = useState(false)
  const [newTitle, setNewTitle] = useState('')
  const [newDescription, setNewDescription] = useState('')
  const [creating, setCreating] = useState(false)
  const [editOrder, setEditOrder] = useState(false)
  const view = useViewStore((s) => s.views.todos || 'list')
  const [selectedTodo, setSelectedTodo] = useState<Todo | null>(null)

  const getPlainTextSnippet = (text: string, maxLen = 100) => {
    if (text.length <= maxLen) return text
    return text.slice(0, maxLen).trimEnd() + '…'
  }

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault()
    if (creating || !newTitle.trim()) return
    setCreating(true)
    try {
      await api.post('/todos', {
        title: newTitle,
        description: newDescription,
      })
      setNewTitle('')
      setNewDescription('')
      setShowCreate(false)
      fetchTodos()
    } catch (err) {
      showError('Failed to create: ' + extractApiError(err, 'Unknown error'))
    } finally {
      setCreating(false)
    }
  }

  const toggleCompleted = async (todo: Todo) => {
    const previousTodos = todos
    const updatedTodos = todos.map(t =>
        t.id === todo.id ? { ...t, completed: !t.completed, updated_at: Math.floor(Date.now() / 1000) } : t
    )
    setTodos(updatedTodos)

    try {
      await api.put(`/todos/${todo.id}`, { completed: !todo.completed })
    } catch (err) {
      setTodos(previousTodos)
      showError('Failed to update: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const handleDelete = async (id: string) => {
    const ok = await confirm('Delete this todo?')
    if (!ok) return
    try {
      await api.delete(`/todos/${id}`)
      fetchTodos()
    } catch (err) {
      showError('Failed to delete: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const moveTodo = async (index: number, direction: 'up' | 'down') => {
    const newPos = calculateFractionalPosition(filtered, index, direction)
    if (newPos === null) return

    const targetItem = filtered[index]
    const updatedTodos = todos.map((t) => (t.id === targetItem.id ? { ...t, position: newPos } : t))
    updatedTodos.sort((a, b) => a.position - b.position)
    setTodos(updatedTodos)

    try {
      await reorderVault('todos', [{ id: targetItem.id, position: newPos }])
    } catch (err) {
      fetchTodos()
      showError('Failed to reorder: ' + extractApiError(err, 'Unknown error'))
    }
  }

  const filtered = todos.filter((todo) =>
      todo.title.toLowerCase().includes(search.toLowerCase()) ||
      todo.description.toLowerCase().includes(search.toLowerCase())
  )

  const renderTodo = (todo: Todo, index: number) => (
      <div
          key={todo.id}
          className={`rounded bg-white p-4 shadow dark:bg-gray-800 group flex items-start gap-3 ${
              todo.completed ? 'opacity-60' : ''
          } ${view === 'grid' ? 'h-48 overflow-hidden cursor-pointer' : ''}`}
          onClick={() => view === 'grid' && setSelectedTodo(todo)}
      >
        <button
            onClick={(e) => { e.stopPropagation(); toggleCompleted(todo) }}
            className="mt-0.5 text-gray-400 hover:text-green-500 flex-shrink-0 p-1"
            title={todo.completed ? 'Mark incomplete' : 'Mark complete'}
        >
          {todo.completed ? (
              <CheckCircle size={22} className="text-green-500" />
          ) : (
              <Circle size={22} />
          )}
        </button>
        <div className="flex-1 min-w-0">
          <div className="flex justify-between items-start">
            <h3
                className={`font-semibold dark:text-white ${
                    todo.completed ? 'line-through text-gray-400 dark:text-gray-500' : ''
                }`}
            >
              {todo.title}
            </h3>
            <div className="flex items-start gap-1">
              {editOrder && (
                  <div className="flex flex-col gap-0.5">
                    <button
                        onClick={(e) => { e.stopPropagation(); moveTodo(index, 'up') }}
                        disabled={index === 0}
                        className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                        title="Move up"
                    >
                      <ChevronUp size={18} />
                    </button>
                    <button
                        onClick={(e) => { e.stopPropagation(); moveTodo(index, 'down') }}
                        disabled={index === filtered.length - 1}
                        className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                        title="Move down"
                    >
                      <ChevronDown size={18} />
                    </button>
                  </div>
              )}
              <button
                  onClick={(e) => { e.stopPropagation(); handleDelete(todo.id) }}
                  className="text-gray-400 hover:text-red-500 opacity-0 group-hover:opacity-100 transition-opacity flex-shrink-0 p-1"
                  title="Delete"
              >
                <Trash2 size={20} />
              </button>
              <ItemHistoryButton itemType="todo" itemId={String(todo.id)} onRestored={fetchTodos} />
            </div>
          </div>
          <hr className="my-2 border-gray-200 dark:border-gray-700" />
          {view === 'grid' ? (
              <p className="text-sm text-gray-600 dark:text-gray-400 line-clamp-2">
                {getPlainTextSnippet(todo.description || 'No description', 80)}
              </p>
          ) : (
              todo.description && (
                  <AutoDirText
                      text={todo.description}
                      as="p"
                      className="text-gray-600 dark:text-gray-400 text-sm mt-1"
                  />
              )
          )}
          <div className="text-xs text-gray-400 mt-1 space-y-0.5">
            <p>Created: {new Date(todo.created_at * 1000).toLocaleString()}</p>
            <p>Updated: {new Date(todo.updated_at * 1000).toLocaleString()}</p>
          </div>
        </div>
      </div>
  )

  return (
      <VaultLayout
          title="Todos"
          vaultKey="todos"
          search={search}
          onSearchChange={setSearch}
          editOrder={editOrder}
          onToggleEditOrder={() => setEditOrder(!editOrder)}
          onAdd={() => setShowCreate(!showCreate)}
          addLabel="New Todo"
          loading={loading}
          error={error}
          items={filtered}
          renderItem={renderTodo}
          loadMore={{
              hasMore: nextCursor !== null,
              loading: loadingMore,
              error: loadMoreError,
              onLoadMore: loadMore,
          }}
          createForm={showCreate && (
              <form onSubmit={handleCreate} className="mb-6 rounded bg-white p-4 shadow dark:bg-gray-800">
                <input
                    type="text"
                    placeholder="Todo title"
                    value={newTitle}
                    onChange={(e) => setNewTitle(e.target.value)}
                    className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                    required
                />
                <textarea
                    placeholder="Description (optional)"
                    value={newDescription}
                    onChange={(e) => setNewDescription(e.target.value)}
                    rows={2}
                    className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                />
                <div className="flex gap-2">
                  <button type="submit" disabled={creating} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                    {creating && <Loader2 size={16} className="animate-spin" />}
                    {creating ? 'Adding...' : 'Add'}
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
          detailModal={selectedTodo && (
              <div
                  className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
                  onClick={() => setSelectedTodo(null)}
              >
                <div
                    className="bg-white dark:bg-gray-800 rounded-lg shadow-xl w-full max-w-2xl max-h-[85vh] overflow-y-auto"
                    onClick={(e) => e.stopPropagation()}
                >
                  <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
                    <h3 className="text-xl font-bold dark:text-white">{selectedTodo.title}</h3>
                    <button
                        onClick={() => setSelectedTodo(null)}
                        className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"
                    >
                      <X size={20} />
                    </button>
                  </div>
                  <div className="p-6 space-y-3">
                    <div>
                      <label className="text-xs text-gray-500 uppercase">Status</label>
                      <p className="dark:text-white">{selectedTodo.completed ? 'Completed' : 'Pending'}</p>
                    </div>
                    {selectedTodo.description && (
                        <div>
                          <label className="text-xs text-gray-500 uppercase">Description</label>
                          <AutoDirText text={selectedTodo.description} as="p" className="dark:text-white whitespace-pre-wrap" />
                        </div>
                    )}
                    <div>
                      <label className="text-xs text-gray-500 uppercase">Due Date</label>
                      <p className="dark:text-white">
                        {selectedTodo.due_date
                            ? new Date(selectedTodo.due_date * 1000).toLocaleString()
                            : 'No due date'}
                      </p>
                    </div>
                  </div>
                  <div className="border-t border-gray-200 dark:border-gray-700 p-4 text-xs text-gray-400">
                    Last updated: {new Date(selectedTodo.updated_at * 1000).toLocaleString()}
                  </div>
                </div>
              </div>
          )}
      />
  )
}
