/**
 * Renders plain text with per‑line direction auto‑detection.
 * Each line becomes a <div dir="auto"> – perfect for Clipboard, Todos, Contacts, etc.
 */
export default function AutoDirText({ text, className = '', as: Tag = 'div' }: {
    text: string
    className?: string
    as?: 'div' | 'span' | 'p'
}) {
    if (!text) return null
    const lines = text.split(/\r?\n/)
    return (
        <>
            {lines.map((line, i) => (
                <Tag key={i} dir="auto" className={className}>
                    {line.trim().length > 0 ? line : <br />}
                </Tag>
            ))}
        </>
    )
}