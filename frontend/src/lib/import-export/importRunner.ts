import api from '../api'
import { normalizeText, vaultSpec } from './specs'
import type { ImportItem, ImportResult, ImportStatus, ImportStrategy, Item } from './specs'

// ---------------------------------------------------------------------------
// Classification: NEW / DUPLICATE / INVALID against current vault contents
// ---------------------------------------------------------------------------

function itemId(item: Item): string | null {
    const direct = item['id']
    if (typeof direct === 'string' && direct !== '') return direct
    const meta = item['meta']
    if (typeof meta === 'string') {
        try {
            const parsed = JSON.parse(meta) as Record<string, unknown> | null
            const id = parsed?.['id']
            if (typeof id === 'string' && id !== '') return id
        } catch {
            /* ignore malformed meta cells */
        }
    } else if (meta !== null && meta !== undefined && typeof meta === 'object') {
        const id = (meta as Item)['id']
        if (typeof id === 'string' && id !== '') return id
    }
    return null
}

function displayValue(item: Item, fields: string[]): string {
    for (const field of fields) {
        const value = normalizeText(item[field])
        if (value !== '') return value
    }
    return ''
}

function truncate(value: string, max: number): string {
    if (value.length <= max) return value
    return `${value.slice(0, Math.max(0, max - 1))}…`
}

export function classifyImportedItems(
    vaultKey: string,
    parsed: Item[],
    existing: Item[]
): ImportItem[] {
    const spec = vaultSpec(vaultKey)

    const existingById = new Map<string, Item>()
    const existingByFingerprint = new Map<string, Item>()
    for (const item of existing) {
        const id = itemId(item)
        if (id !== null) existingById.set(id, item)
        existingByFingerprint.set(spec.fingerprint(item), item)
    }

    const seenInFile = new Set<string>()
    const classified: ImportItem[] = []

    parsed.forEach((data) => {
        const missing = spec.required.filter((field) => normalizeText(data[field]) === '')
        let status: ImportStatus
        let matchId: string | null = null
        let reason: string | null = null

        if (missing.length > 0) {
            status = 'invalid'
            reason = `Missing required field${missing.length === 1 ? '' : 's'}: ${missing.join(', ')}`
        } else {
            const id = itemId(data)
            const byId = id !== null ? existingById.get(id) : undefined
            const fingerprint = spec.fingerprint(data)
            const byContent = existingByFingerprint.get(fingerprint)
            const inFile = seenInFile.has(fingerprint)

            if (byId !== undefined || byContent !== undefined || inFile) {
                status = 'duplicate'
                matchId =
                    byId !== undefined
                        ? itemId(byId)
                        : byContent !== undefined
                          ? itemId(byContent)
                          : null
                reason =
                    byId !== undefined
                        ? 'Same id as an existing item in this vault'
                        : byContent !== undefined
                          ? 'Same content as an existing item in this vault'
                          : 'Duplicated inside the imported file'
            } else {
                status = 'new'
                seenInFile.add(fingerprint)
            }
        }

        classified.push({
            key: `item-${classified.length}`,
            data,
            title: truncate(displayValue(data, spec.titleFields) || '(untitled)', 80),
            detail: truncate(displayValue(data, spec.detailFields), 100),
            status,
            matchId,
            reason,
        })
    })

    return classified
}

// ---------------------------------------------------------------------------
// Import execution (full-fidelity bulk endpoint)
// ---------------------------------------------------------------------------

// Fetches the FULL vault contents (not the search-filtered view) so that
// duplicate detection is complete.
export async function fetchVaultItems(vaultKey: string): Promise<Item[]> {
    const spec = vaultSpec(vaultKey)
    const res = await api.get(`/${spec.endpoint}`)
    const data: unknown = res.data
    if (!Array.isArray(data)) return []
    return data.filter((entry): entry is Item => entry !== null && typeof entry === 'object')
}

// Returns a copy of the item with its id (top-level flattened metadata or a
// nested meta object) replaced, so the backend upserts over that row.
function withItemId(item: Item, id: string): Item {
    const copy: Item = { ...item, id }
    const meta = copy['meta']
    if (meta !== null && typeof meta === 'object' && !Array.isArray(meta)) {
        copy['meta'] = { ...(meta as Item), id }
    }
    return copy
}

function errorText(err: unknown): string {
    if (typeof err === 'object' && err !== null) {
        const e = err as { response?: { data?: unknown }; message?: string }
        const data = e.response?.data
        if (data && typeof data === 'object') {
            const message = (data as Item)['error']
            if (typeof message === 'string' && message !== '') return message
        }
        if (typeof e.message === 'string' && e.message !== '') return e.message
    }
    return String(err)
}

// Normalizes values the backend models cannot ingest directly: todo due
// dates may arrive as (possibly non-numeric) strings from hand-written CSV
// rows — numeric strings and ISO dates become epoch seconds, and anything
// unparsable becomes null.
function normalizeItemForImport(item: Item): Item {
    const copy: Item = { ...item }
    const due = copy['due_date']
    if (typeof due === 'string') {
        const trimmed = due.trim()
        if (trimmed === '') {
            copy['due_date'] = null
        } else if (/^-?\d+(\.\d+)?$/.test(trimmed)) {
            copy['due_date'] = Number(trimmed)
        } else {
            const parsed = Date.parse(trimmed)
            copy['due_date'] = Number.isNaN(parsed) ? null : Math.floor(parsed / 1000)
        }
    }
    return copy
}

// Sends the confirmed items to the vault's bulk /import endpoint in one
// request. The client applies its classification decisions first (skip
// filtering, and id-rewriting so content-level duplicates overwrite the
// matched item in place); the backend re-checks every id, restores full
// item fidelity and reports per-item failures.
export async function runImport(
    vaultKey: string,
    selected: ImportItem[],
    strategy: ImportStrategy
): Promise<ImportResult> {
    const spec = vaultSpec(vaultKey)

    const payloads: Item[] = []
    let clientSkipped = 0

    for (const entry of selected) {
        if (entry.status === 'invalid') {
            clientSkipped += 1
            continue
        }
        if (entry.status === 'duplicate' && strategy === 'skip') {
            clientSkipped += 1
            continue
        }
        if (entry.status === 'duplicate' && strategy === 'replace' && entry.matchId !== null) {
            payloads.push(normalizeItemForImport(withItemId(entry.data, entry.matchId)))
            continue
        }
        payloads.push(normalizeItemForImport(entry.data))
    }

    if (payloads.length === 0) {
        return { created: 0, replaced: 0, skipped: clientSkipped, failed: 0, errors: [] }
    }

    try {
        const res = await api.post(`/${spec.endpoint}/import`, {
            items: payloads,
            strategy,
        })
        const data = (res.data ?? {}) as Partial<ImportResult>
        const errors = Array.isArray(data.errors)
            ? data.errors.filter((message): message is string => typeof message === 'string')
            : []
        return {
            created: data.created ?? 0,
            replaced: data.replaced ?? 0,
            skipped: (data.skipped ?? 0) + clientSkipped,
            failed: data.failed ?? 0,
            errors,
        }
    } catch (err) {
        throw new Error(`Import failed: ${errorText(err)}`)
    }
}
