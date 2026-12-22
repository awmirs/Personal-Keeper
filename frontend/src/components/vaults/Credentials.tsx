import { useEffect, useState } from 'react'
import api, { extractApiError, reorderVault } from '../../lib/api'
import { usePaginatedList, VAULT_PAGE_SIZE } from '../../lib/usePaginatedList'
import type { Credential } from '../../types'
import { Trash2, Lock, Loader2, ChevronUp, ChevronDown } from 'lucide-react'
import { calculateFractionalPosition } from '../../lib/reorder'
import { useConfirmation } from '../../context/ConfirmationContext'
import { useToast } from '../../context/ToastContext'
import { useViewStore } from '../../stores/viewStore'
import VaultLayout from './VaultLayout'
import ItemHistoryButton from '../history/ItemHistoryButton'
import CredentialUnlockGate from './credentials/CredentialUnlockGate'
import CredentialCreateForm, { type CredentialFormValues } from './credentials/CredentialCreateForm'
import CredentialDetailPanel from './credentials/CredentialDetailPanel'

export default function Credentials() {
    const { confirm } = useConfirmation()
    const { showError } = useToast()
    const [unlockError, setUnlockError] = useState('')
    const [unlocked, setUnlocked] = useState(false)
    const [firstTime, setFirstTime] = useState<boolean | null>(null)

    useEffect(() => {
        api.get('/credentials/status')
            .then(res => setFirstTime(!res.data.configured))
            .catch(() => setFirstTime(false))
    }, [])

    const {
        items: credentials,
        setItems: setCredentials,
        loading,
        error: listError,
        nextCursor,
        loadingMore,
        loadMoreError,
        reload: fetchCredentials,
        loadMore,
    } = usePaginatedList<Credential>(
        unlocked ? '/credentials' : null,
        VAULT_PAGE_SIZE.credentials,
    )
    const [search, setSearch] = useState('')
    const [showCreate, setShowCreate] = useState(false)
    const [selectedId, setSelectedId] = useState<string | null>(null)
    const [detail, setDetail] = useState<Credential | null>(null)
    const [detailLoading, setDetailLoading] = useState(false)
    const [editOrder, setEditOrder] = useState(false)
    const [locking, setLocking] = useState(false)
    const [deletingId, setDeletingId] = useState<string | null>(null)
    const view = useViewStore((s) => s.views.credentials || 'list')

    const handleUnlock = async (masterPassword: string) => {
        setUnlockError('')
        try {
            const res = await api.post('/credentials/unlock', { master_password: masterPassword })
            if (res.data.status === 'master_password_set') {
                setFirstTime(false)
            }
            setUnlocked(true)
            // The hook picks up the url change and fetches page 1.
        } catch (err) {
            setUnlockError(extractApiError(err, 'Unlock failed'))
        }
    }

    const handleLock = async () => {
        if (locking) return
        setLocking(true)
        try {
            await api.post('/credentials/lock')
            setUnlocked(false)
            setSelectedId(null)
            setDetail(null)
        } finally {
            setLocking(false)
        }
    }

    const handleCreate = async (values: CredentialFormValues): Promise<boolean> => {
        try {
            await api.post('/credentials', {
                website: values.website,
                url: values.url,
                username: values.username,
                password: values.password || undefined,
                notes: values.notes || undefined,
                totp_secret: values.totp_secret || undefined,
            })
            setShowCreate(false)
            fetchCredentials()
            return true
        } catch (err) {
            showError('Failed to create: ' + extractApiError(err, 'Unknown error'))
            return false
        }
    }

    const handleDelete = async (id: string) => {
        const ok = await confirm('Delete this credential?')
        if (!ok) return
        setDeletingId(id)
        try {
            await api.delete(`/credentials/${id}`)
            if (selectedId === id) {
                setSelectedId(null)
                setDetail(null)
            }
            fetchCredentials()
        } catch (err) {
            showError('Failed to delete: ' + extractApiError(err, 'Unknown error'))
        } finally {
            setDeletingId(null)
        }
    }

    const moveCredential = async (index: number, direction: 'up' | 'down') => {
        const newPos = calculateFractionalPosition(filtered, index, direction)
        if (newPos === null) return

        const targetItem = filtered[index]
        const updatedCreds = credentials.map((c) => (c.id === targetItem.id ? { ...c, position: newPos } : c))
        updatedCreds.sort((a, b) => a.position - b.position)
        setCredentials(updatedCreds)

        try {
            await reorderVault('credentials', [{ id: targetItem.id, position: newPos }])
        } catch (err) {
            fetchCredentials()
            showError('Failed to reorder: ' + extractApiError(err, 'Unknown error'))
        }
    }

    const fetchDetail = async (id: string) => {
        setSelectedId(id)
        setDetailLoading(true)
        try {
            const res = await api.get(`/credentials/${id}`)
            setDetail(res.data)
        } catch (err) {
            showError('Failed to load credential: ' + extractApiError(err, 'Unknown error'))
            setSelectedId(null)
        } finally {
            setDetailLoading(false)
        }
    }

    const handleUpdate = async (editForm: CredentialFormValues): Promise<boolean> => {
        if (!detail) return false
        try {
            const payload: {
                website?: string
                url?: string
                username?: string
                password?: string
                notes?: string
                totp_secret?: string
            } = {}
            if (editForm.website !== detail.website) payload.website = editForm.website
            if (editForm.url !== detail.url) payload.url = editForm.url
            if (editForm.username !== detail.username) payload.username = editForm.username
            if (editForm.password) payload.password = editForm.password
            if (editForm.notes !== (detail.notes_plain || '')) payload.notes = editForm.notes
            if (editForm.totp_secret !== (detail.totp_secret_plain || '')) payload.totp_secret = editForm.totp_secret

            await api.put(`/credentials/${detail.id}`, payload)
            fetchDetail(detail.id)
            fetchCredentials()
            return true
        } catch (err) {
            showError('Failed to update: ' + extractApiError(err, 'Unknown error'))
            return false
        }
    }

    const filtered = credentials.filter(c =>
        c.website.toLowerCase().includes(search.toLowerCase()) ||
        c.username.toLowerCase().includes(search.toLowerCase())
    )

    if (!unlocked) {
        return (
            <CredentialUnlockGate
                firstTime={firstTime}
                unlockError={unlockError}
                onUnlock={handleUnlock}
            />
        )
    }

    const renderCredential = (cred: Credential, index: number) => (
        <div
            key={cred.id}
            className={`rounded bg-white p-3 shadow dark:bg-gray-800 flex items-center justify-between group cursor-pointer hover:bg-gray-50 dark:hover:bg-gray-700 ${
                view === 'grid' ? 'h-24 overflow-hidden' : ''
            }`}
            onClick={() => fetchDetail(cred.id)}
        >
            <div className="flex-1 min-w-0">
                <div className="font-semibold dark:text-white truncate">{cred.website}</div>
                <div className="text-sm text-gray-500 dark:text-gray-400">{cred.username}</div>
            </div>
            <div className="flex items-center gap-2" onClick={(e) => e.stopPropagation()}>
                {editOrder && (
                    <div className="flex flex-col gap-0.5">
                        <button
                            onClick={(e) => { e.stopPropagation(); moveCredential(index, 'up') }}
                            disabled={index === 0}
                            className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                            title="Move up"
                        >
                            <ChevronUp size={18} />
                        </button>
                        <button
                            onClick={(e) => { e.stopPropagation(); moveCredential(index, 'down') }}
                            disabled={index === filtered.length - 1}
                            className="text-gray-400 hover:text-blue-500 disabled:opacity-30 p-0.5"
                            title="Move down"
                        >
                            <ChevronDown size={18} />
                        </button>
                    </div>
                )}
                <button
                    onClick={(e) => { e.stopPropagation(); handleDelete(cred.id) }}
                    disabled={deletingId === cred.id}
                    className={`text-gray-400 hover:text-red-500 transition-opacity p-1 disabled:opacity-70 ${
                        deletingId === cred.id ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
                    }`}
                >
                    {deletingId === cred.id ? <Loader2 size={20} className="animate-spin" /> : <Trash2 size={20} />}
                </button>
                <ItemHistoryButton itemType="credential" itemId={String(cred.id)} onRestored={fetchCredentials} />
            </div>
        </div>
    )

    return (
        <VaultLayout
            title="Credentials"
            vaultKey="credentials"
            search={search}
            onSearchChange={setSearch}
            editOrder={editOrder}
            onToggleEditOrder={() => setEditOrder(!editOrder)}
            onAdd={() => setShowCreate(!showCreate)}
            addLabel="Add"
            extraActions={
                <button
                    type="button"
                    onClick={handleLock}
                    disabled={locking}
                    aria-label={locking ? 'Locking vault' : 'Lock vault'}
                    title={locking ? 'Locking…' : 'Lock vault'}
                    className="rounded-lg p-2 text-gray-600 transition-colors hover:bg-gray-200 disabled:opacity-50 dark:text-gray-300 dark:hover:bg-gray-700"
                >
                    {locking ? <Loader2 size={18} className="animate-spin" /> : <Lock size={18} />}
                </button>
            }
            loading={loading}
            error={listError}
            items={filtered}
            renderItem={renderCredential}
            loadMore={{
                hasMore: nextCursor !== null,
                loading: loadingMore,
                error: loadMoreError,
                onLoadMore: loadMore,
            }}
            createForm={showCreate && (
                <CredentialCreateForm
                    onCreate={handleCreate}
                    onCancel={() => setShowCreate(false)}
                />
            )}
            detailModal={selectedId && (
                <CredentialDetailPanel
                    key={selectedId}
                    detail={detail}
                    loading={detailLoading}
                    onSave={handleUpdate}
                    onClose={() => { setSelectedId(null); setDetail(null) }}
                />
            )}
        />
    )
}
