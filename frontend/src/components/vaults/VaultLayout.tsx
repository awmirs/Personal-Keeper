import React, { useEffect, useRef, useState } from 'react'
import { ArrowUpDown, Check, Download, Loader2, MoreVertical, Plus, Search, Upload } from 'lucide-react'
import { classifyImportedItems, exportItems, fetchVaultItems, isImportSupported, parseImportedFile, runImport } from '../../lib/importExport'
import type { ImportItem, ImportResult, ImportStrategy } from '../../lib/importExport'
import ImportReviewModal from '../ImportReviewModal'
import LoadingSpinner from '../LoadingSpinner'
import ViewSwitcher from '../ViewSwitcher'
import ListView from '../views/ListView'
import GridView from '../views/GridView'
import CompactListView from '../views/CompactListView'
import InfiniteScrollSentinel from '../InfiniteScrollSentinel'
import { useViewStore, ViewType } from '../../stores/viewStore'

interface VaultLayoutProps<T> {
    title: string
    vaultKey: string
    search: string
    onSearchChange: (value: string) => void
    searchPlaceholder?: string
    editOrder: boolean
    onToggleEditOrder: () => void
    onAdd?: () => void
    addLabel?: string
    extraActions?: React.ReactNode
    createForm?: React.ReactNode
    loading: boolean
    loadingMessage?: string
    error?: string | null
    emptyMessage?: string
    items: T[]
    renderItem: (item: T, index: number) => React.ReactNode
    detailModal?: React.ReactNode
    loadMore?: {
        hasMore: boolean
        loading: boolean
        error: string | null
        onLoadMore: () => void
    }
}

export default function VaultLayout<T>({
    title,
    vaultKey,
    search,
    onSearchChange,
    searchPlaceholder,
    editOrder,
    onToggleEditOrder,
    onAdd,
    addLabel = 'Add',
    extraActions,
    createForm,
    loading,
    loadingMessage,
    error,
    emptyMessage,
    items,
    renderItem,
    detailModal,
    loadMore,
}: VaultLayoutProps<T>) {
    const view = useViewStore((s) => (s.views[vaultKey] || 'list') as ViewType)

    const [menuOpen, setMenuOpen] = useState(false)
    const [importReview, setImportReview] = useState<ImportItem[] | null>(null)
    const [importBusy, setImportBusy] = useState(false)
    const [importResult, setImportResult] = useState<ImportResult | null>(null)
    const [importError, setImportError] = useState<string | null>(null)
    const fileInputRef = useRef<HTMLInputElement>(null)
    const menuRef = useRef<HTMLDivElement>(null)

    useEffect(() => {
        if (!menuOpen) return
        const handleMouseDown = (e: MouseEvent) => {
            if (!menuRef.current?.contains(e.target as Node)) setMenuOpen(false)
        }
        const handleKeyDown = (e: KeyboardEvent) => {
            if (e.key === 'Escape') setMenuOpen(false)
        }
        document.addEventListener('mousedown', handleMouseDown)
        document.addEventListener('keydown', handleKeyDown)
        return () => {
            document.removeEventListener('mousedown', handleMouseDown)
            document.removeEventListener('keydown', handleKeyDown)
        }
    }, [menuOpen])

    const handleExport = (format: 'json' | 'csv' | 'md') => {
        setMenuOpen(false)
        exportItems(items as unknown as Record<string, unknown>[], format, title || vaultKey)
    }

    const handleImportFile = async (file: File) => {
        setImportError(null)
        setImportResult(null)
        if (!isImportSupported(vaultKey)) {
            setImportError(
                'Import is not available for the Credentials vault: secrets are stored encrypted and cannot be re-imported through the API.'
            )
            return
        }
        try {
            const parsed = await parseImportedFile(file)
            if (parsed.length === 0) {
                setImportError('No items found in the selected file.')
                return
            }
            // Classify against the full vault contents rather than the
            // currently displayed (possibly search-filtered) items.
            const existing = await fetchVaultItems(vaultKey)
            setImportReview(classifyImportedItems(vaultKey, parsed, existing))
        } catch (err) {
            setImportError(err instanceof Error ? err.message : 'Could not read the selected file.')
        }
    }

    const handleConfirmImport = async (strategy: ImportStrategy, selectedKeys: string[]) => {
        if (!importReview) return
        const keySet = new Set(selectedKeys)
        const selected = importReview.filter((entry) => keySet.has(entry.key))
        if (selected.length === 0) return
        setImportBusy(true)
        setImportError(null)
        try {
            const result = await runImport(vaultKey, selected, strategy)
            setImportResult(result)
        } catch (err) {
            setImportError(err instanceof Error ? err.message : 'Import failed.')
        } finally {
            setImportBusy(false)
        }
    }

    const handleFinishImport = () => {
        const changed = (importResult?.created ?? 0) > 0 || (importResult?.replaced ?? 0) > 0
        setImportReview(null)
        setImportResult(null)
        setImportError(null)
        if (changed) window.location.reload()
    }

    return (
        <div>
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <h2 className="text-2xl font-bold dark:text-white">{title}</h2>
                <div className="flex items-center gap-1.5">
                    <ViewSwitcher vaultKey={vaultKey} />
                    <button
                        type="button"
                        onClick={onToggleEditOrder}
                        aria-label={editOrder ? 'Done reordering' : 'Edit order'}
                        aria-pressed={editOrder}
                        title={editOrder ? 'Done reordering' : 'Edit order'}
                        className={`rounded-lg p-2 transition-colors ${
                            editOrder
                                ? 'bg-green-600 text-white hover:bg-green-700'
                                : 'text-gray-600 hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-700'
                        }`}
                    >
                        {editOrder ? <Check size={18} /> : <ArrowUpDown size={18} />}
                    </button>
                    {extraActions}
                    {onAdd && (
                        <button
                            type="button"
                            onClick={onAdd}
                            aria-label={addLabel}
                            title={addLabel}
                            className="rounded-lg bg-blue-600 p-2 text-white transition-colors hover:bg-blue-700"
                        >
                            <Plus size={18} />
                        </button>
                    )}
                    <div ref={menuRef} className="relative">
                        <button
                            type="button"
                            onClick={() => setMenuOpen((open) => !open)}
                            aria-label="More actions"
                            aria-haspopup="menu"
                            aria-expanded={menuOpen}
                            title={importBusy ? 'Importing…' : 'More actions'}
                            className={`rounded-lg p-2 transition-colors ${
                                menuOpen
                                    ? 'bg-gray-200 text-gray-800 dark:bg-gray-700 dark:text-white'
                                    : 'text-gray-600 hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-700'
                            }`}
                        >
                            {importBusy ? <Loader2 size={18} className="animate-spin" /> : <MoreVertical size={18} />}
                        </button>
                        {menuOpen && (
                            <div
                                role="menu"
                                className="absolute right-0 z-20 mt-1.5 w-48 rounded-lg border border-gray-200 bg-white py-1 shadow-lg dark:border-gray-600 dark:bg-gray-800"
                            >
                                <button
                                    type="button"
                                    role="menuitem"
                                    onClick={() => {
                                        setMenuOpen(false)
                                        fileInputRef.current?.click()
                                    }}
                                    disabled={importBusy}
                                    title="Import items from a JSON, CSV or Markdown file"
                                    className="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:text-gray-200 dark:hover:bg-gray-700"
                                >
                                    {importBusy ? <Loader2 size={15} className="animate-spin" /> : <Upload size={15} />}
                                    {importBusy ? 'Importing…' : 'Import'}
                                </button>
                                <div className="my-1 border-t border-gray-200 dark:border-gray-700" />
                                <div className="px-3 py-1 text-[11px] font-medium uppercase tracking-wide text-gray-400">
                                    Export
                                </div>
                                {([
                                    ['json', 'JSON'],
                                    ['csv', 'CSV'],
                                    ['md', 'Markdown'],
                                ] as const).map(([format, label]) => (
                                    <button
                                        key={format}
                                        type="button"
                                        role="menuitem"
                                        onClick={() => handleExport(format)}
                                        disabled={items.length === 0}
                                        className="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:text-gray-200 dark:hover:bg-gray-700"
                                    >
                                        <Download size={15} />
                                        {label}
                                    </button>
                                ))}
                                {/* Future vault actions go here */}
                            </div>
                        )}
                    </div>
                    <input
                        ref={fileInputRef}
                        type="file"
                        accept=".json,.csv,.md,.markdown"
                        className="hidden"
                        onChange={(e) => {
                            const file = e.target.files?.[0]
                            if (file) void handleImportFile(file)
                            e.target.value = ''
                        }}
                    />
                </div>
            </div>

            {importError && !importReview && (
                <p className="mb-4 text-sm text-red-500">{importError}</p>
            )}

            <div className="relative mb-4">
                <Search className="absolute left-3 top-2.5 text-gray-400" size={18} />
                <input
                    type="text"
                    placeholder={searchPlaceholder || `Search ${title.toLowerCase()}...`}
                    value={search}
                    onChange={(e) => onSearchChange(e.target.value)}
                    className="w-full rounded border pl-10 pr-4 py-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                />
            </div>

            {createForm}

            {loading && <LoadingSpinner message={loadingMessage || `Loading ${title.toLowerCase()}...`} />}
            {error && <p className="text-red-500">Error: {error}</p>}
            {!loading && !error && items.length === 0 && (
                <p className="text-gray-500">{emptyMessage || `No ${title.toLowerCase()} found.`}</p>
            )}

            {view === 'list' && <ListView items={items} renderItem={renderItem} />}
            {view === 'grid' && <GridView items={items} renderItem={renderItem} />}
            {view === 'compact' && <CompactListView items={items} renderItem={renderItem} />}

            {loadMore && !loading && (
                <InfiniteScrollSentinel
                    hasMore={loadMore.hasMore}
                    loading={loadMore.loading}
                    error={loadMore.error}
                    onLoadMore={loadMore.onLoadMore}
                />
            )}

            {detailModal}

            {importReview && (
                <ImportReviewModal
                    vaultTitle={title}
                    items={importReview}
                    busy={importBusy}
                    result={importResult}
                    error={importError}
                    onCancel={() => {
                        setImportReview(null)
                        setImportResult(null)
                        setImportError(null)
                    }}
                    onConfirm={handleConfirmImport}
                    onFinish={handleFinishImport}
                />
            )}
        </div>
    )
}
