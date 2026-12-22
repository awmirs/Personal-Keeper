import { useCallback, useRef, useState } from 'react'
import type { ChangeEvent, KeyboardEvent as ReactKeyboardEvent } from 'react'
import { Loader2, Plus, Send } from 'lucide-react'
import { KIND_LABELS, detectKind } from '../../lib/timeline'
import type { VaultKind } from '../../lib/timeline'

const COMPOSER_KINDS: VaultKind[] = ['note', 'clipboard', 'todo', 'bookmark']

interface TimelineComposerProps {
    onSend: (kind: VaultKind, text: string) => Promise<boolean>
    onOpenCreate: (kind: 'contact' | 'credential') => void
}

export default function TimelineComposer({ onSend, onOpenCreate }: TimelineComposerProps) {
    const [composerText, setComposerText] = useState('')
    const [composerKind, setComposerKind] = useState<'auto' | VaultKind>('auto')
    const [sending, setSending] = useState(false)
    const composerRef = useRef<HTMLTextAreaElement>(null)

    const send = useCallback(async () => {
        const text = composerText.trim()
        if (!text || sending) return
        const kind: VaultKind = composerKind === 'auto' ? detectKind(text) : composerKind
        setSending(true)
        try {
            const ok = await onSend(kind, text)
            if (ok) {
                setComposerText('')
                if (composerRef.current) composerRef.current.style.height = 'auto'
            }
        } finally {
            setSending(false)
        }
    }, [composerKind, composerText, onSend, sending])

    const handleComposerChange = (e: ChangeEvent<HTMLTextAreaElement>) => {
        setComposerText(e.target.value)
        e.target.style.height = 'auto'
        e.target.style.height = `${Math.min(e.target.scrollHeight, 160)}px`
    }

    const handleComposerKeyDown = (e: ReactKeyboardEvent<HTMLTextAreaElement>) => {
        if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault()
            void send()
        }
    }

    return (
        <div className="border-t border-gray-200 bg-white px-3 py-2.5 dark:border-gray-700 dark:bg-gray-800">
            <div className="mx-auto max-w-3xl">
                <div className="mb-2 flex flex-wrap items-center gap-1">
                    <ComposerChip
                        active={composerKind === 'auto'}
                        label="Auto"
                        title="Links are saved as bookmarks, everything else as notes"
                        onClick={() => setComposerKind('auto')}
                    />
                    {COMPOSER_KINDS.map((kind) => (
                        <ComposerChip
                            key={kind}
                            active={composerKind === kind}
                            label={KIND_LABELS[kind]}
                            onClick={() => setComposerKind(kind)}
                        />
                    ))}
                    <button
                        onClick={() => onOpenCreate('contact')}
                        className="ml-auto inline-flex items-center gap-1 rounded-full border border-gray-300 px-2.5 py-1 text-xs text-gray-600 hover:bg-gray-100 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700"
                    >
                        <Plus size={12} />
                        Contact
                    </button>
                    <button
                        onClick={() => onOpenCreate('credential')}
                        className="inline-flex items-center gap-1 rounded-full border border-gray-300 px-2.5 py-1 text-xs text-gray-600 hover:bg-gray-100 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700"
                    >
                        <Plus size={12} />
                        Credential
                    </button>
                </div>
                <div className="flex items-end gap-2">
                    <textarea
                        ref={composerRef}
                        rows={1}
                        dir="auto"
                        value={composerText}
                        onChange={handleComposerChange}
                        onKeyDown={handleComposerKeyDown}
                        placeholder="Write a message… (Enter to save, Shift+Enter for a new line)"
                        className="max-h-40 flex-1 resize-none rounded-2xl border border-gray-300 bg-gray-50 px-4 py-2.5 text-sm outline-none focus:border-blue-500 focus:ring-1 focus:ring-blue-500 dark:border-gray-600 dark:bg-gray-900 dark:text-white"
                    />
                    <button
                        onClick={() => void send()}
                        disabled={!composerText.trim() || sending}
                        title="Save to your vault"
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-blue-600 text-white shadow hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-40"
                    >
                        {sending ? <Loader2 size={18} className="animate-spin" /> : <Send size={18} />}
                    </button>
                </div>
            </div>
        </div>
    )
}

function ComposerChip({
    active,
    label,
    title,
    onClick,
}: {
    active: boolean
    label: string
    title?: string
    onClick: () => void
}) {
    return (
        <button
            onClick={onClick}
            title={title}
            className={[
                'rounded-full border px-2.5 py-1 text-xs font-medium transition-colors',
                active
                    ? 'border-blue-500 bg-blue-500 text-white'
                    : 'border-gray-300 text-gray-600 hover:bg-gray-100 dark:border-gray-600 dark:text-gray-300 dark:hover:bg-gray-700',
            ].join(' ')}
        >
            {label}
        </button>
    )
}
