import { useState } from 'react'
import { Loader2 } from 'lucide-react'

export interface CredentialFormValues {
    website: string
    url: string
    username: string
    password: string
    notes: string
    totp_secret: string
}

const EMPTY_FORM: CredentialFormValues = {
    website: '',
    url: '',
    username: '',
    password: '',
    notes: '',
    totp_secret: '',
}

interface CredentialCreateFormProps {
    onCreate: (values: CredentialFormValues) => Promise<boolean>
    onCancel: () => void
}

export default function CredentialCreateForm({ onCreate, onCancel }: CredentialCreateFormProps) {
    const [form, setForm] = useState<CredentialFormValues>(EMPTY_FORM)
    const [saving, setSaving] = useState(false)

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault()
        if (saving || !form.website.trim()) return
        setSaving(true)
        try {
            const ok = await onCreate(form)
            if (ok) {
                setForm(EMPTY_FORM)
            }
        } finally {
            setSaving(false)
        }
    }

    return (
        <form onSubmit={handleSubmit} className="mb-6 rounded bg-white p-4 shadow dark:bg-gray-800">
            <input
                type="text"
                placeholder="Website (required)"
                value={form.website}
                onChange={e => setForm({ ...form, website: e.target.value })}
                required
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <input
                type="text"
                placeholder="URL (optional)"
                value={form.url}
                onChange={e => setForm({ ...form, url: e.target.value })}
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <input
                type="text"
                placeholder="Username"
                value={form.username}
                onChange={e => setForm({ ...form, username: e.target.value })}
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <input
                type="password"
                placeholder="Password"
                value={form.password}
                onChange={e => setForm({ ...form, password: e.target.value })}
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <textarea
                placeholder="Notes"
                value={form.notes}
                onChange={e => setForm({ ...form, notes: e.target.value })}
                rows={2}
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <input
                type="text"
                placeholder="TOTP Secret (optional)"
                value={form.totp_secret}
                onChange={e => setForm({ ...form, totp_secret: e.target.value })}
                className="mb-3 w-full rounded border p-2 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
            />
            <div className="flex gap-2">
                <button type="submit" disabled={saving || !form.website.trim()} className="flex items-center justify-center gap-2 rounded bg-green-600 px-4 py-2 text-white hover:bg-green-700 disabled:opacity-50">
                    {saving && <Loader2 size={16} className="animate-spin" />}
                    {saving ? 'Saving...' : 'Save'}
                </button>
                <button type="button" onClick={onCancel} disabled={saving} className="rounded bg-gray-300 px-4 py-2 dark:bg-gray-600 dark:text-white disabled:opacity-50">Cancel</button>
            </div>
        </form>
    )
}
