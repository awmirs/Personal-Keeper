// frontend/src/components/timeline/SavedMessages.tsx
// Telegram-style "Saved Messages": every vault item (note, todo, clipboard
// snippet, bookmark, contact, credential) rendered as a chat message,
// ordered by creation time, with day separators, an in-page search sidebar,
// an edit dialog and a composer for capturing new items.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { ArrowDown, Bookmark, Loader2, Plus, Search } from 'lucide-react'
import {
    KIND_LABELS,
    buildComposerPayload,
    groupByDay,
    itemMatchesQuery,
} from '../../lib/timeline'
import type { TimelineItem, VaultKind } from '../../lib/timeline'
import { useToast } from '../../context/ToastContext'
import ConfirmationDialog from '../ConfirmationDialog'
import ChatBubble from './ChatBubble'
import EditItemModal from './EditItemModal'
import TimelineComposer from './TimelineComposer'
import TimelineSearchSidebar from './TimelineSearchSidebar'
import { useTimelineData } from './useTimelineData'

export default function SavedMessages() {
    const { showToast, showError } = useToast()
    const { items, loading, error, loadAll, toggleTodo, updateItem, createItem, removeItem } = useTimelineData()

    const [searchOpen, setSearchOpen] = useState(false)
    const [query, setQuery] = useState('')
    const [kindFilter, setKindFilter] = useState<VaultKind | 'all'>('all')
    const [activeKey, setActiveKey] = useState<string | null>(null)
    const [flashKey, setFlashKey] = useState<string | null>(null)

    // Dialog state
    const [editing, setEditing] = useState<TimelineItem | null>(null)
    const [creating, setCreating] = useState<VaultKind | null>(null)
    const [saving, setSaving] = useState(false)
    const [modalError, setModalError] = useState<string | null>(null)
    const [confirmDelete, setConfirmDelete] = useState<TimelineItem | null>(null)
    const [showJump, setShowJump] = useState(false)

    const scrollRef = useRef<HTMLDivElement>(null)
    const bottomRef = useRef<HTMLDivElement>(null)
    const itemRefs = useRef<Map<string, HTMLDivElement>>(new Map())
    const flashTimer = useRef<number | null>(null)
    const didInitialScroll = useRef(false)

    useEffect(() => {
        if (!loading && !didInitialScroll.current) {
            didInitialScroll.current = true
            bottomRef.current?.scrollIntoView({ block: 'end' })
        }
    }, [loading])

    useEffect(() => {
        const refs = itemRefs.current
        return () => {
            refs.clear()
            if (flashTimer.current) window.clearTimeout(flashTimer.current)
        }
    }, [])

    /* ----------------------------- search ---------------------------- */

    const normalizedQuery = query.trim().toLowerCase()

    const matches = useMemo(
        () => (normalizedQuery ? items.filter((it) => itemMatchesQuery(it, normalizedQuery)) : []),
        [items, normalizedQuery]
    )

    const searchResults = useMemo(
        () => (kindFilter === 'all' ? matches : matches.filter((it) => it.kind === kindFilter)),
        [matches, kindFilter]
    )

    const activeIndex = useMemo(
        () => searchResults.findIndex((r) => r.key === activeKey),
        [searchResults, activeKey]
    )

    const flash = useCallback((key: string) => {
        setFlashKey(key)
        if (flashTimer.current) window.clearTimeout(flashTimer.current)
        flashTimer.current = window.setTimeout(() => setFlashKey(null), 2500)
    }, [])

    const navigateToItem = useCallback(
        (target: TimelineItem) => {
            setActiveKey(target.key)
            flash(target.key)
            itemRefs.current.get(target.key)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
        },
        [flash]
    )

    const stepResult = useCallback(
        (delta: number) => {
            if (searchResults.length === 0) return
            const base = activeIndex === -1 ? (delta > 0 ? -1 : 0) : activeIndex
            const next = (base + delta + searchResults.length) % searchResults.length
            navigateToItem(searchResults[next])
        },
        [activeIndex, searchResults, navigateToItem]
    )

    /* --------------------------- mutations --------------------------- */

    const scrollToBottomSoon = useCallback(() => {
        window.setTimeout(() => bottomRef.current?.scrollIntoView({ behavior: 'smooth' }), 200)
    }, [])

    const saveEdit = useCallback(
        async (payload: Record<string, unknown>) => {
            if (!editing) return
            setSaving(true)
            setModalError(null)
            const res = await updateItem(editing, payload)
            if (res.ok) {
                setEditing(null)
            } else {
                setModalError(res.error)
            }
            setSaving(false)
        },
        [editing, updateItem]
    )

    const saveCreate = useCallback(
        async (payload: Record<string, unknown>) => {
            if (!creating) return
            setSaving(true)
            setModalError(null)
            const res = await createItem(creating, payload)
            if (res.ok) {
                setCreating(null)
                scrollToBottomSoon()
            } else {
                setModalError(res.error)
            }
            setSaving(false)
        },
        [createItem, creating, scrollToBottomSoon]
    )

    const confirmRemove = useCallback(async () => {
        if (!confirmDelete) return
        const target = confirmDelete
        setConfirmDelete(null)
        await removeItem(target)
    }, [confirmDelete, removeItem])

    const handleComposerSend = useCallback(
        async (kind: VaultKind, text: string): Promise<boolean> => {
            const res = await createItem(kind, buildComposerPayload(kind, text), 'Failed to save the message')
            if (res.ok) {
                scrollToBottomSoon()
                showToast(`Saved to your ${KIND_LABELS[kind]} vault`, 'success')
                return true
            }
            showError(res.error)
            return false
        },
        [createItem, scrollToBottomSoon, showError, showToast]
    )

    /* --------------------------- keyboard ---------------------------- */

    useEffect(() => {
        const handler = (e: KeyboardEvent) => {
            if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault()
                setSearchOpen((open) => !open)
                return
            }
            if (e.key === 'Escape' && searchOpen && !editing && !creating && !confirmDelete) {
                setSearchOpen(false)
            }
        }
        window.addEventListener('keydown', handler)
        return () => window.removeEventListener('keydown', handler)
    }, [searchOpen, editing, creating, confirmDelete])

    /* ----------------------------- render ---------------------------- */

    const groups = useMemo(() => groupByDay(items), [items])
    const showSpinner = loading && items.length === 0

    const handleScroll = () => {
        const el = scrollRef.current
        if (!el) return
        setShowJump(el.scrollHeight - el.scrollTop - el.clientHeight > 320)
    }

    return (
        <div className="flex h-full min-h-[70vh] flex-col overflow-hidden bg-gray-50 dark:bg-gray-900">
            {/* Chat header */}
            <header className="z-10 flex items-center gap-3 border-b border-gray-200 bg-white px-4 py-2.5 dark:border-gray-700 dark:bg-gray-800">
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-sky-400 to-blue-600 text-white shadow">
                    <Bookmark size={20} />
                </div>
                <div className="min-w-0 flex-1">
                    <h1 className="truncate text-base font-semibold dark:text-white">Saved Messages</h1>
                    <p className="truncate text-xs text-gray-500 dark:text-gray-400">
                        {showSpinner ? 'Loading…' : `${items.length} saved item${items.length === 1 ? '' : 's'}`}
                    </p>
                </div>
                <button
                    onClick={() => { setModalError(null); setCreating('note') }}
                    title="Create a new item"
                    className="rounded-lg p-2 text-gray-500 hover:bg-gray-100 hover:text-gray-700 dark:text-gray-400 dark:hover:bg-gray-700 dark:hover:text-gray-200"
                >
                    <Plus size={19} />
                </button>
                <button
                    onClick={() => setSearchOpen((open) => !open)}
                    title="Search (Ctrl+K)"
                    className={`rounded-lg p-2 hover:bg-gray-100 dark:hover:bg-gray-700 ${
                        searchOpen
                            ? 'bg-gray-100 text-gray-700 dark:bg-gray-700 dark:text-gray-200'
                            : 'text-gray-500 dark:text-gray-400'
                    }`}
                >
                    <Search size={19} />
                </button>
            </header>

            {/* Messages + search sidebar */}
            <div className="relative flex min-h-0 flex-1">
                <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
                    <div ref={scrollRef} onScroll={handleScroll} className="min-h-0 flex-1 overflow-y-auto overscroll-contain py-3">
                        <p className="mx-auto my-4 max-w-md rounded-2xl bg-black/5 px-4 py-2 text-center text-xs text-gray-500 dark:bg-white/5 dark:text-gray-400">
                            Everything you save in your vaults shows up here as a chat history — newest at the bottom.
                        </p>

                        {showSpinner && (
                            <div className="flex justify-center py-10">
                                <Loader2 size={28} className="animate-spin text-blue-500 dark:text-blue-400" />
                            </div>
                        )}

                        {error && (
                            <div className="mx-auto my-3 max-w-md rounded-lg bg-red-50 px-4 py-3 text-center text-sm text-red-600 dark:bg-red-900/30 dark:text-red-400">
                                {error}
                                <button onClick={() => void loadAll()} className="ml-2 underline underline-offset-2">
                                    Retry
                                </button>
                            </div>
                        )}

                        {!loading && !error && items.length === 0 && (
                            <div className="flex flex-col items-center justify-center py-16 text-center">
                                <div className="mb-3 flex h-14 w-14 items-center justify-center rounded-full bg-black/5 text-gray-400 dark:bg-white/10">
                                    <Bookmark size={26} />
                                </div>
                                <p className="text-sm font-semibold dark:text-white">No saved messages yet</p>
                                <p className="mt-1 max-w-xs text-xs text-gray-500 dark:text-gray-400">
                                    Write a message below — it will be stored in the matching vault and appear here instantly.
                                </p>
                            </div>
                        )}

                        {groups.map((group) => (
                            <div key={group.key}>
                                <DaySeparator label={group.label} />
                                {group.items.map((item) => (
                                    <div
                                        key={item.key}
                                        ref={(el) => {
                                            if (el) {
                                                itemRefs.current.set(item.key, el)
                                            } else {
                                                itemRefs.current.delete(item.key)
                                            }
                                        }}
                                    >
                                        <ChatBubble
                                            item={item}
                                            highlighted={flashKey === item.key}
                                            onEdit={() => { setModalError(null); setEditing(item) }}
                                            onDelete={() => setConfirmDelete(item)}
                                            onToggleTodo={() => void toggleTodo(item)}
                                        />
                                    </div>
                                ))}
                            </div>
                        ))}

                        <div ref={bottomRef} className="h-1" />
                    </div>

                    {showJump && !loading && (
                        <button
                            onClick={() => bottomRef.current?.scrollIntoView({ behavior: 'smooth' })}
                            title="Jump to the latest messages"
                            className="absolute bottom-4 left-1/2 z-10 -translate-x-1/2 rounded-full border border-gray-200 bg-white p-2 text-gray-600 shadow-lg hover:bg-gray-100 dark:border-gray-600 dark:bg-gray-700 dark:text-gray-300 dark:hover:bg-gray-600"
                        >
                            <ArrowDown size={18} />
                        </button>
                    )}
                </div>

                {searchOpen && (
                    <TimelineSearchSidebar
                        query={query}
                        onQueryChange={setQuery}
                        kindFilter={kindFilter}
                        onKindFilterChange={setKindFilter}
                        matches={matches}
                        results={searchResults}
                        activeIndex={activeIndex}
                        onNavigate={navigateToItem}
                        onPrev={() => stepResult(-1)}
                        onNext={() => stepResult(1)}
                        onClose={() => {
                            setSearchOpen(false)
                            setQuery('')
                            setKindFilter('all')
                            setActiveKey(null)
                        }}
                    />
                )}
            </div>

            <TimelineComposer
                onSend={handleComposerSend}
                onOpenCreate={(kind) => { setModalError(null); setCreating(kind) }}
            />

            {/* Dialogs */}
            {editing && (
                <EditItemModal
                    key={editing.key}
                    mode="edit"
                    kind={editing.kind}
                    item={editing}
                    saving={saving}
                    error={modalError}
                    onSave={(payload) => void saveEdit(payload)}
                    onClose={() => { setEditing(null); setModalError(null) }}
                />
            )}

            {creating && (
                <EditItemModal
                    key={`create:${creating}`}
                    mode="create"
                    kind={creating}
                    item={null}
                    saving={saving}
                    error={modalError}
                    onSave={(payload) => void saveCreate(payload)}
                    onClose={() => { setCreating(null); setModalError(null) }}
                />
            )}

            <ConfirmationDialog
                isOpen={confirmDelete !== null}
                title="Delete message?"
                message={
                    confirmDelete
                        ? `“${confirmDelete.title}” will be deleted from your ${KIND_LABELS[confirmDelete.kind]} vault.`
                        : ''
                }
                onConfirm={() => void confirmRemove()}
                onCancel={() => setConfirmDelete(null)}
            />
        </div>
    )
}

function DaySeparator({ label }: { label: string }) {
    return (
        <div className="pointer-events-none sticky top-0 z-[1] flex justify-center py-2">
            <span className="rounded-full bg-gray-500/15 px-3 py-1 text-xs font-medium text-gray-600 backdrop-blur-sm dark:bg-gray-400/20 dark:text-gray-300">
                {label}
            </span>
        </div>
    )
}
