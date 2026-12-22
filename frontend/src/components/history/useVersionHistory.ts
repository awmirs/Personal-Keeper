import { useEffect, useMemo, useState } from 'react'
import {
    getDiff,
    listVersions,
    purgeHistory,
    restoreVersion,
} from '../../lib/versioning'
import type { ItemVersion, VersionDiff } from '../../lib/versioning'

export function useVersionHistory(itemType: string, itemId: string, onRestored?: () => void) {
    const [versions, setVersions] = useState<ItemVersion[] | null>(null)
    const [loadError, setLoadError] = useState<string | null>(null)
    const [selectedVersion, setSelectedVersion] = useState<number | null>(null)
    const [mode, setMode] = useState<'diff' | 'snapshot'>('diff')
    const [diff, setDiff] = useState<VersionDiff | null>(null)
    const [diffError, setDiffError] = useState<string | null>(null)
    const [diffLoading, setDiffLoading] = useState(false)
    const [compare, setCompare] = useState<number[]>([])
    const [restoring, setRestoring] = useState(false)
    const [notice, setNotice] = useState<string | null>(null)
    const [noticeError, setNoticeError] = useState<string | null>(null)
    const [confirmPurge, setConfirmPurge] = useState(false)
    const [purging, setPurging] = useState(false)

    useEffect(() => {
        let cancelled = false
        setVersions(null)
        setLoadError(null)
        setSelectedVersion(null)
        setCompare([])
        listVersions(itemType, itemId)
            .then((result) => {
                if (cancelled) return
                setVersions(result)
                if (result.length > 0) setSelectedVersion(result[0].version)
            })
            .catch((err: unknown) => {
                if (cancelled) return
                setVersions([])
                setLoadError(err instanceof Error ? err.message : String(err))
            })
        return () => {
            cancelled = true
        }
    }, [itemType, itemId])

    const selected = useMemo(
        () => versions?.find((v) => v.version === selectedVersion) ?? null,
        [versions, selectedVersion],
    )

    const previousVersion = useMemo(() => {
        if (selectedVersion == null || !versions || versions.length === 0) return null
        const smaller = versions.map((v) => v.version).filter((n) => n < selectedVersion)
        if (smaller.length === 0) return null
        return Math.max(...smaller)
    }, [versions, selectedVersion])

    useEffect(() => {
        if (mode !== 'diff') return
        let a: number | null = null
        let b: number | null = null
        if (compare.length === 2) {
            const first = compare[0]
            const second = compare[1]
            if (first != null && second != null) {
                a = Math.min(first, second)
                b = Math.max(first, second)
            }
        } else if (selectedVersion != null) {
            a = previousVersion
            b = selectedVersion
        }
        if (a == null || b == null || a === b) {
            setDiff(null)
            setDiffError(null)
            setDiffLoading(false)
            return
        }
        let cancelled = false
        setDiffLoading(true)
        setDiffError(null)
        getDiff(itemType, itemId, a, b)
            .then((result) => {
                if (!cancelled) setDiff(result)
            })
            .catch((err: unknown) => {
                if (!cancelled) {
                    setDiff(null)
                    setDiffError(err instanceof Error ? err.message : String(err))
                }
            })
            .finally(() => {
                if (!cancelled) setDiffLoading(false)
            })
        return () => {
            cancelled = true
        }
    }, [mode, compare, selectedVersion, previousVersion, itemType, itemId])

    const selectVersion = (version: number) => {
        setSelectedVersion(version)
        if (compare.length > 0) setCompare([])
    }

    const toggleCompare = (version: number) => {
        setCompare((current) => {
            if (current.includes(version)) return current.filter((v) => v !== version)
            const next = [...current, version]
            if (next.length <= 2) return next
            return [next[next.length - 2] ?? version, next[next.length - 1] ?? version]
        })
        setMode('diff')
    }

    const handleRestore = async () => {
        if (selectedVersion == null || restoring) return
        setRestoring(true)
        setNotice(null)
        setNoticeError(null)
        try {
            await restoreVersion(itemType, itemId, selectedVersion)
            const refreshed = await listVersions(itemType, itemId)
            setVersions(refreshed)
            setCompare([])
            setSelectedVersion(refreshed[0]?.version ?? null)
            setNotice(`Version ${selectedVersion} restored — recorded as a new version.`)
            if (onRestored) window.setTimeout(onRestored, 800)
        } catch (err: unknown) {
            setNoticeError(err instanceof Error ? err.message : String(err))
        } finally {
            setRestoring(false)
        }
    }

    const handlePurge = async () => {
        if (purging) return
        setPurging(true)
        setNotice(null)
        setNoticeError(null)
        try {
            await purgeHistory(itemType, itemId)
            setVersions([])
            setSelectedVersion(null)
            setCompare([])
            setDiff(null)
            setConfirmPurge(false)
            setNotice('History purged. Future changes will start a fresh history.')
        } catch (err: unknown) {
            setNoticeError(err instanceof Error ? err.message : String(err))
        } finally {
            setPurging(false)
        }
    }

    const count = versions?.length ?? 0
    const newest = versions != null && versions.length > 0 ? versions[0] : null
    const wasDeleted = newest?.operation === 'deleted'

    return {
        versions,
        loadError,
        selectedVersion,
        selected,
        mode,
        setMode,
        diff,
        diffError,
        diffLoading,
        compare,
        restoring,
        notice,
        noticeError,
        confirmPurge,
        setConfirmPurge,
        purging,
        count,
        wasDeleted,
        selectVersion,
        toggleCompare,
        handleRestore,
        handlePurge,
    }
}
