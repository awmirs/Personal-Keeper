import type { ExportFormat, Item } from './specs'

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

export function exportItems(items: Item[], format: ExportFormat, baseName: string): void {
    if (!items || items.length === 0) return
    const safe = sanitizeBaseName(baseName)
    const stamp = timestamp()
    if (format === 'json') {
        downloadFile(`${safe}-${stamp}.json`, JSON.stringify(items, null, 2), 'application/json')
    } else if (format === 'csv') {
        downloadFile(`${safe}-${stamp}.csv`, toCsv(items), 'text/csv;charset=utf-8')
    } else {
        downloadFile(`${safe}-${stamp}.md`, toMarkdown(items), 'text/markdown;charset=utf-8')
    }
}

function timestamp(): string {
    const d = new Date()
    const pad = (n: number) => String(n).padStart(2, '0')
    return (
        `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}` +
        `-${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`
    )
}

function sanitizeBaseName(name: string): string {
    const cleaned = name
        .trim()
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
    return cleaned || 'export'
}

function downloadFile(filename: string, content: string, mimeType: string): void {
    const blob = new Blob([content], { type: mimeType })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = filename
    document.body.appendChild(anchor)
    anchor.click()
    anchor.remove()
    URL.revokeObjectURL(url)
}

function collectColumns(items: Item[]): string[] {
    const columns: string[] = []
    for (const item of items) {
        for (const key of Object.keys(item)) {
            if (!columns.includes(key)) columns.push(key)
        }
    }
    return columns
}

function toCell(value: unknown): string {
    if (value === null || value === undefined) return ''
    if (typeof value === 'object') return JSON.stringify(value)
    return String(value)
}

function csvEscape(value: string): string {
    if (/[",\r\n]/.test(value)) {
        return `"${value.replace(/"/g, '""')}"`
    }
    return value
}

function toCsv(items: Item[]): string {
    const columns = collectColumns(items)
    const lines: string[] = [columns.map((column) => csvEscape(column)).join(',')]
    for (const item of items) {
        lines.push(columns.map((column) => csvEscape(toCell(item[column]))).join(','))
    }
    return lines.join('\r\n')
}

function mdEscape(value: string): string {
    return value.replace(/\|/g, '\\|').replace(/\r?\n/g, '<br>')
}

function toMarkdown(items: Item[]): string {
    const columns = collectColumns(items)
    const header = `| ${columns.map((column) => mdEscape(column)).join(' | ')} |`
    const divider = `| ${columns.map(() => '---').join(' | ')} |`
    const rows = items.map((item) => `| ${columns.map((column) => mdEscape(toCell(item[column]))).join(' | ')} |`)
    return [header, divider, ...rows].join('\n')
}
