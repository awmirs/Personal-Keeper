import { useEffect, useState } from 'react'
import { Check, Copy, Eye, EyeOff, Loader2 } from 'lucide-react'
import type { Credential } from '../../../types'
import AutoDirText from '../../AutoDirText'
import LoadingSpinner from '../../LoadingSpinner'
import type { CredentialFormValues } from './CredentialCreateForm'

interface CredentialDetailPanelProps {
    detail: Credential | null
    loading: boolean
    onSave: (form: CredentialFormValues) => Promise<boolean>
    onClose: () => void
}

function toEditForm(detail: Credential | null): CredentialFormValues {
    return {
        website: detail?.website || '',
        url: detail?.url || '',
        username: detail?.username || '',
        password: '',
        notes: detail?.notes_plain || '',
        totp_secret: detail?.totp_secret_plain || '',
    }
}

export default function CredentialDetailPanel({
    detail,
    loading,
    onSave,
    onClose,
}: CredentialDetailPanelProps) {
    const [editing, setEditing] = useState(false)
    const [editForm, setEditForm] = useState<CredentialFormValues>(() => toEditForm(detail))
    const [showPassword, setShowPassword] = useState(false)
    const [showTotp, setShowTotp] = useState(false)
    const [copiedField, setCopiedField] = useState<string | null>(null)
    const [saving, setSaving] = useState(false)

    useEffect(() => {
        setEditing(false)
        setShowPassword(false)
        setShowTotp(false)
        setEditForm(toEditForm(detail))
    }, [detail])

    const handleSave = async () => {
        if (saving) return
        setSaving(true)
        try {
            const ok = await onSave(editForm)
            if (ok) {
                setEditing(false)
            }
        } finally {
            setSaving(false)
        }
    }

    const copyToClipboard = async (text: string, field: string) => {
        try {
            await navigator.clipboard.writeText(text)
            setCopiedField(field)
            window.setTimeout(() => setCopiedField(null), 2000)
        } catch {
            const textarea = document.createElement('textarea')
            textarea.value = text
            document.body.appendChild(textarea)
            textarea.select()
            document.execCommand('copy')
            document.body.removeChild(textarea)
            setCopiedField(field)
            window.setTimeout(() => setCopiedField(null), 2000)
        }
    }

    return (
        <div className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center" onClick={onClose}>
            <div className="bg-white dark:bg-gray-800 rounded shadow-lg p-6 w-full max-w-md max-h-[80vh] overflow-y-auto" onClick={e => e.stopPropagation()}>
                {loading ? (
                    <LoadingSpinner message="Decrypting..." />
                ) : detail ? (
                    <>
                        <h3 className="text-xl font-bold dark:text-white mb-4">
                            {editing ? (
                                <input
                                    type="text"
                                    value={editForm.website}
                                    onChange={e => setEditForm({ ...editForm, website: e.target.value })}
                                    className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                                />
                            ) : (
                                detail.website
                            )}
                        </h3>
                        {editing ? (
                            <div className="space-y-3">
                                <input type="text" placeholder="URL" value={editForm.url} onChange={e => setEditForm({ ...editForm, url: e.target.value })} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                                <input type="text" placeholder="Username" value={editForm.username} onChange={e => setEditForm({ ...editForm, username: e.target.value })} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                                <input type="password" placeholder="New password (leave blank to keep)" value={editForm.password} onChange={e => setEditForm({ ...editForm, password: e.target.value })} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                                <textarea placeholder="Notes" value={editForm.notes} onChange={e => setEditForm({ ...editForm, notes: e.target.value })} rows={2} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                                <input type="text" placeholder="TOTP Secret" value={editForm.totp_secret} onChange={e => setEditForm({ ...editForm, totp_secret: e.target.value })} className="w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white" />
                                <div className="flex gap-2">
                                    <button onClick={handleSave} disabled={saving} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                                        {saving && <Loader2 size={16} className="animate-spin" />}
                                        {saving ? 'Saving...' : 'Save'}
                                    </button>
                                    <button onClick={() => setEditing(false)} disabled={saving} className="rounded bg-gray-300 px-4 py-2 dark:bg-gray-600 dark:text-white disabled:opacity-50">Cancel</button>
                                </div>
                            </div>
                        ) : (
                            <>
                                <div className="space-y-3">
                                    <div>
                                        <label className="text-xs text-gray-500 uppercase">URL</label>
                                        <p className="dark:text-white">{detail.url || '—'}</p>
                                    </div>
                                    <div>
                                        <label className="text-xs text-gray-500 uppercase">Username</label>
                                        <div className="flex items-start justify-between gap-2">
                                            <span className="min-w-0 flex-1 break-all dark:text-white">{detail.username}</span>
                                            <div className="flex shrink-0 items-center gap-1">
                                                <button type="button" onClick={() => copyToClipboard(detail.username, 'username')} aria-label="Copy username" title="Copy username" className="text-gray-400 hover:text-blue-500 p-1">
                                                    {copiedField === 'username' ? <Check size={20} className="text-green-500" /> : <Copy size={20} />}
                                                </button>
                                            </div>
                                        </div>
                                    </div>
                                    {detail.password_plain && (
                                        <div>
                                            <label className="text-xs text-gray-500 uppercase">Password</label>
                                            <div className="flex items-start justify-between gap-2">
                                                <span className="min-w-0 flex-1 break-all font-mono dark:text-white">{showPassword ? detail.password_plain : '••••••••'}</span>
                                                <div className="flex shrink-0 items-center gap-1">
                                                    <button
                                                        type="button"
                                                        onClick={() => setShowPassword((v) => !v)}
                                                        aria-label={showPassword ? 'Hide password' : 'Show password'}
                                                        title={showPassword ? 'Hide password' : 'Show password'}
                                                        className="text-gray-400 hover:text-blue-500 p-1"
                                                    >
                                                        {showPassword ? <EyeOff size={20} /> : <Eye size={20} />}
                                                    </button>
                                                    <button type="button" onClick={() => copyToClipboard(detail.password_plain!, 'password')} aria-label="Copy password" title="Copy password" className="text-gray-400 hover:text-blue-500 p-1">
                                                        {copiedField === 'password' ? <Check size={20} className="text-green-500" /> : <Copy size={20} />}
                                                    </button>
                                                </div>
                                            </div>
                                        </div>
                                    )}
                                    {detail.notes_plain && (
                                        <div>
                                            <label className="text-xs text-gray-500 uppercase">Notes</label>
                                            <AutoDirText text={detail.notes_plain || ''} as="p" className="dark:text-white whitespace-pre-wrap" />
                                        </div>
                                    )}
                                    {detail.totp_secret_plain && (
                                        <div>
                                            <label className="text-xs text-gray-500 uppercase">TOTP Secret</label>
                                            <div className="flex items-start justify-between gap-2">
                                                <div className="min-w-0 flex-1 break-all">
                                                    <AutoDirText text={showTotp ? detail.totp_secret_plain || '' : '••••••••'} as="span" className="font-mono dark:text-white" />
                                                </div>
                                                <div className="flex shrink-0 items-center gap-1">
                                                    <button
                                                        type="button"
                                                        onClick={() => setShowTotp((v) => !v)}
                                                        aria-label={showTotp ? 'Hide TOTP secret' : 'Show TOTP secret'}
                                                        title={showTotp ? 'Hide TOTP secret' : 'Show TOTP secret'}
                                                        className="text-gray-400 hover:text-blue-500 p-1"
                                                    >
                                                        {showTotp ? <EyeOff size={20} /> : <Eye size={20} />}
                                                    </button>
                                                    <button type="button" onClick={() => copyToClipboard(detail.totp_secret_plain!, 'totp')} aria-label="Copy TOTP secret" title="Copy TOTP secret" className="text-gray-400 hover:text-blue-500 p-1">
                                                        {copiedField === 'totp' ? <Check size={20} className="text-green-500" /> : <Copy size={20} />}
                                                    </button>
                                                </div>
                                            </div>
                                        </div>
                                    )}
                                </div>
                                <div className="flex gap-2 mt-4">
                                    <button onClick={() => setEditing(true)} className="flex-1 rounded bg-blue-600 py-2 text-white">Edit</button>
                                    <button onClick={onClose} className="flex-1 rounded bg-gray-300 py-2 dark:bg-gray-600 dark:text-white">Close</button>
                                </div>
                            </>
                        )}
                    </>
                ) : (
                    <p className="text-red-500">Failed to load details.</p>
                )}
            </div>
        </div>
    )
}
