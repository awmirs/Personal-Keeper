import { useCallback, useEffect, useState } from 'react'
import api, { extractApiError, getList } from '../../lib/api'
import {
    KIND_API_BASES,
    isActive,
    sortTimeline,
    toTimelineItem,
} from '../../lib/timeline'
import type { RawVaultItem, TimelineItem, VaultKind } from '../../lib/timeline'
import { useToast } from '../../context/ToastContext'

export type MutationResult = { ok: true } | { ok: false; error: string }

export function useTimelineData() {
    const { showError } = useToast()
    const [items, setItems] = useState<TimelineItem[]>([])
    const [loading, setLoading] = useState(true)
    const [error, setError] = useState<string | null>(null)

    const loadAll = useCallback(async () => {
        setLoading(true)
        setError(null)
        const kinds: VaultKind[] = ['note', 'clipboard', 'todo', 'bookmark', 'contact', 'credential']
        // Uses getList (first page only, matching the pre-refactor api.get behavior).
        const responses = await Promise.allSettled([
            getList<RawVaultItem>('/notes'),
            getList<RawVaultItem>('/clipboard'),
            getList<RawVaultItem>('/todos'),
            getList<RawVaultItem>('/bookmarks'),
            getList<RawVaultItem>('/contacts'),
            getList<RawVaultItem>('/credentials'),
        ])
        const collected: TimelineItem[] = []
        let reachable = false
        responses.forEach((response, index) => {
            if (response.status !== 'fulfilled') return
            reachable = true
            for (const raw of response.value) {
                if (!raw || raw.id == null || !isActive(raw)) continue
                collected.push(toTimelineItem(kinds[index], raw))
            }
        })
        if (!reachable) {
            setError('Could not load your vaults. Check your connection and try again.')
        }
        setItems(sortTimeline(collected))
        setLoading(false)
    }, [])

    useEffect(() => {
        void loadAll()
    }, [loadAll])

    const toggleTodo = useCallback(
        async (item: TimelineItem) => {
            if (item.kind !== 'todo') return
            const updated = { ...item.raw, completed: !item.raw?.completed }
            setItems((prev) => prev.map((it) => (it.key === item.key ? toTimelineItem('todo', updated) : it)))
            try {
                await api.put(`${KIND_API_BASES.todo}/${item.id}`, updated)
            } catch (err) {
                setItems((prev) => prev.map((it) => (it.key === item.key ? item : it)))
                showError(extractApiError(err, 'Failed to update the todo'))
            }
        },
        [showError]
    )

    const updateItem = useCallback(
        async (target: TimelineItem, payload: Record<string, unknown>): Promise<MutationResult> => {
            try {
                const res = await api.put(`${KIND_API_BASES[target.kind]}/${target.id}`, { ...target.raw, ...payload })
                const updated = toTimelineItem(target.kind, res.data)
                setItems((prev) => prev.map((it) => (it.key === target.key ? updated : it)))
                return { ok: true }
            } catch (err) {
                return { ok: false, error: extractApiError(err, 'Failed to save the changes') }
            }
        },
        []
    )

    const createItem = useCallback(
        async (kind: VaultKind, payload: Record<string, unknown>, fallbackError = 'Failed to create the item'): Promise<MutationResult> => {
            try {
                const res = await api.post(KIND_API_BASES[kind], payload)
                const newItem = toTimelineItem(kind, res.data)
                setItems((prev) => sortTimeline([...prev, newItem]))
                return { ok: true }
            } catch (err) {
                return { ok: false, error: extractApiError(err, fallbackError) }
            }
        },
        []
    )

    const removeItem = useCallback(
        async (target: TimelineItem) => {
            setItems((prev) => prev.filter((it) => it.key !== target.key))
            try {
                await api.delete(`${KIND_API_BASES[target.kind]}/${target.id}`)
            } catch (err) {
                showError(extractApiError(err, 'Failed to delete the item'))
                await loadAll()
            }
        },
        [loadAll, showError]
    )

    return { items, loading, error, loadAll, toggleTodo, updateItem, createItem, removeItem }
}
