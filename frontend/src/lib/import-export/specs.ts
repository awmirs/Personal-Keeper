export type ExportFormat = 'json' | 'csv' | 'md'

export type ImportStatus = 'new' | 'duplicate' | 'invalid'

export type ImportStrategy = 'skip' | 'replace' | 'copy'

export interface ImportItem {
    key: string
    data: Record<string, unknown>
    title: string
    detail: string
    status: ImportStatus
    matchId: string | null
    reason: string | null
}

export interface ImportResult {
    created: number
    replaced: number
    skipped: number
    failed: number
    errors: string[]
}

export type Item = Record<string, unknown>

// ---------------------------------------------------------------------------
// Per-vault definitions
// ---------------------------------------------------------------------------

interface VaultSpec {
    endpoint: string
    required: string[]
    titleFields: string[]
    detailFields: string[]
    fingerprint: (item: Item) => string
}

export function normalizeText(value: unknown): string {
    if (value === null || value === undefined) return ''
    if (Array.isArray(value)) return value.map((entry) => normalizeText(entry)).join(',')
    if (typeof value === 'object') return JSON.stringify(value)
    return String(value).trim().replace(/\s+/g, ' ')
}

function normalizeList(value: unknown): string {
    if (Array.isArray(value)) {
        return value
            .map((entry) => normalizeText(entry))
            .filter((entry) => entry !== '')
            .sort()
            .join(',')
    }
    return normalizeText(value)
}

function fingerprintOf(...parts: unknown[]): string {
    return parts.map((part) => normalizeText(part)).join('\u0000')
}

const VAULT_SPECS: Record<string, VaultSpec> = {
    notes: {
        endpoint: 'notes',
        required: ['title'],
        titleFields: ['title'],
        detailFields: ['content'],
        fingerprint: (item) => fingerprintOf(item.title, item.content),
    },
    clipboard: {
        endpoint: 'clipboard',
        required: ['content'],
        titleFields: ['content'],
        detailFields: [],
        fingerprint: (item) => fingerprintOf(item.content),
    },
    todos: {
        endpoint: 'todos',
        required: ['title'],
        titleFields: ['title'],
        detailFields: ['description'],
        fingerprint: (item) => fingerprintOf(item.title, item.description),
    },
    bookmarks: {
        endpoint: 'bookmarks',
        required: ['url'],
        titleFields: ['title', 'url'],
        detailFields: ['url', 'description'],
        fingerprint: (item) => fingerprintOf(typeof item.url === 'string' ? item.url.toLowerCase() : item.url),
    },
    contacts: {
        endpoint: 'contacts',
        required: ['name'],
        titleFields: ['name'],
        detailFields: ['phones', 'emails', 'notes'],
        fingerprint: (item) =>
            fingerprintOf(
                typeof item.name === 'string' ? item.name.toLowerCase() : item.name,
                normalizeList(item.phones),
                normalizeList(item.emails)
            ),
    },
    credentials: {
        endpoint: 'credentials',
        required: ['website', 'username'],
        titleFields: ['website', 'username'],
        detailFields: ['username', 'url'],
        fingerprint: (item) =>
            fingerprintOf(
                typeof item.website === 'string' ? item.website.toLowerCase() : item.website,
                item.username
            ),
    },
}

const VAULT_ALIASES: Record<string, string> = {
    note: 'notes',
    todo: 'todos',
    bookmark: 'bookmarks',
    contact: 'contacts',
    credential: 'credentials',
}

export function vaultSpec(vaultKey: string): VaultSpec {
    const key = (vaultKey || '').trim().toLowerCase()
    const alias = VAULT_ALIASES[key]
    const spec = VAULT_SPECS[key] ?? (alias !== undefined ? VAULT_SPECS[alias] : undefined)
    if (!spec) {
        throw new Error(`Unsupported vault "${vaultKey}".`)
    }
    return spec
}

// The Credentials vault stores encrypted secrets; its create endpoint
// expects plaintext values, so exported items cannot be re-imported.
export function isImportSupported(vaultKey: string): boolean {
    const key = (vaultKey || '').trim().toLowerCase()
    const alias = VAULT_ALIASES[key]
    return key !== 'credentials' && alias !== 'credentials'
}
