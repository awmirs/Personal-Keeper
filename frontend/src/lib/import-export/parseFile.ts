import type { Item } from './specs'

// ---------------------------------------------------------------------------
// Parsing (JSON / CSV / Markdown — the formats produced by export)
// ---------------------------------------------------------------------------

export async function parseImportedFile(file: File): Promise<Item[]> {
    const text = (await file.text()).replace(/^\uFEFF/, '')
    const name = file.name.toLowerCase()
    if (name.endsWith('.json')) return parseJson(text)
    if (name.endsWith('.csv')) return parseCsv(text)
    if (name.endsWith('.md') || name.endsWith('.markdown')) return parseMarkdownTable(text)
    const trimmed = text.trim()
    if (trimmed.startsWith('[') || trimmed.startsWith('{')) return parseJson(text)
    if (trimmed.startsWith('|')) return parseMarkdownTable(text)
    return parseCsv(text)
}

function parseJson(text: string): Item[] {
    const data: unknown = JSON.parse(text)
    if (Array.isArray(data)) {
        return data.filter((entry) => entry !== null && typeof entry === 'object') as Item[]
    }
    if (data !== null && typeof data === 'object') {
        const record = data as Record<string, unknown>
        for (const value of Object.values(record)) {
            if (
                Array.isArray(value) &&
                value.length > 0 &&
                value.every((entry) => entry !== null && typeof entry === 'object')
            ) {
                return value as Item[]
            }
        }
        return [record]
    }
    throw new Error('Unsupported JSON structure: expected an array of items.')
}

function parseCsv(text: string): Item[] {
    const rows = splitCsvRows(text)
    if (rows.length === 0) return []
    const header = (rows[0] ?? []).map((column) => column.trim())
    const items: Item[] = []
    for (let r = 1; r < rows.length; r += 1) {
        const row = rows[r] ?? []
        if (row.every((cell) => cell === '')) continue
        const item: Item = {}
        header.forEach((key, i) => {
            if (key !== '') item[key] = coerceValue(row[i] ?? '')
        })
        items.push(item)
    }
    return items
}

// Minimal RFC-4180-style CSV splitter: handles quoted cells, escaped double
// quotes (""), and commas or newlines inside quotes.
function splitCsvRows(text: string): string[][] {
    const rows: string[][] = []
    let row: string[] = []
    let cell = ''
    let inQuotes = false
    const src = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n')
    for (let i = 0; i < src.length; i += 1) {
        const ch = src[i] ?? ''
        if (inQuotes) {
            if (ch === '"') {
                if (src[i + 1] === '"') {
                    cell += '"'
                    i += 1
                } else {
                    inQuotes = false
                }
            } else {
                cell += ch
            }
        } else if (ch === '"') {
            inQuotes = true
        } else if (ch === ',') {
            row.push(cell)
            cell = ''
        } else if (ch === '\n') {
            row.push(cell)
            rows.push(row)
            row = []
            cell = ''
        } else {
            cell += ch
        }
    }
    if (cell !== '' || row.length > 0) {
        row.push(cell)
        rows.push(row)
    }
    return rows
}

// Parses the Markdown table emitted by toMarkdown(): "| a | b |" rows,
// "\|" escapes, "<br>" for embedded newlines, "---" divider skipped.
function parseMarkdownTable(text: string): Item[] {
    const lines = text
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter((line) => line.length > 0 && line.startsWith('|'))
    if (lines.length === 0) return []

    const rows = lines.map((line) => splitMarkdownRow(line))
    const header = rows[0] ?? []
    const body = rows.slice(1).filter((cells) => !cells.every((cell) => /^:?-{2,}:?$/.test(cell.trim())))

    const items: Item[] = []
    for (const cells of body) {
        if (cells.every((cell) => cell === '')) continue
        const item: Item = {}
        header.forEach((key, i) => {
            const name = key.trim()
            if (name !== '') {
                item[name] = coerceValue((cells[i] ?? '').replace(/<br\s*\/?>/gi, '\n'))
            }
        })
        items.push(item)
    }
    return items
}

function splitMarkdownRow(line: string): string[] {
    let body = line
    if (body.startsWith('|')) body = body.slice(1)
    if (body.endsWith('|')) body = body.slice(0, -1)
    const cells: string[] = []
    let cell = ''
    for (let i = 0; i < body.length; i += 1) {
        const ch = body[i] ?? ''
        if (ch === '\\' && body[i + 1] === '|') {
            cell += '|'
            i += 1
        } else if (ch === '|') {
            cells.push(cell.trim())
            cell = ''
        } else {
            cell += ch
        }
    }
    cells.push(cell.trim())
    return cells
}

// Best-effort CSV cell coercion so create DTOs receive proper types.
function coerceValue(raw: string): unknown {
    const value = raw.trim()
    if (value === '') return ''
    if (value === 'true') return true
    if (value === 'false') return false
    if (value === 'null') return null
    if (
        (value.startsWith('[') && value.endsWith(']')) ||
        (value.startsWith('{') && value.endsWith('}'))
    ) {
        try {
            return JSON.parse(value) as unknown
        } catch {
            return raw
        }
    }
    if (/^-?\d+(\.\d+)?$/.test(value)) {
        return Number(value)
    }
    return raw
}
