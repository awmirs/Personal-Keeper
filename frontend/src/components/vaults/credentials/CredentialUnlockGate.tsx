import { useState } from 'react'
import { Loader2, Lock } from 'lucide-react'
import LoadingSpinner from '../../LoadingSpinner'

interface CredentialUnlockGateProps {
    firstTime: boolean | null
    unlockError: string
    onUnlock: (masterPassword: string) => Promise<void>
}

export default function CredentialUnlockGate({
    firstTime,
    unlockError,
    onUnlock,
}: CredentialUnlockGateProps) {
    const [masterPassword, setMasterPassword] = useState('')
    const [unlocking, setUnlocking] = useState(false)

    if (firstTime === null) {
        return (
            <div className="max-w-md mx-auto mt-20">
                <LoadingSpinner message="Checking vault..." />
            </div>
        )
    }

    const handleSubmit = async (e: React.FormEvent) => {
        e.preventDefault()
        if (unlocking || !masterPassword) return
        setUnlocking(true)
        try {
            await onUnlock(masterPassword)
        } finally {
            setUnlocking(false)
        }
    }

    return (
        <div className="max-w-md mx-auto mt-20">
            <div className="bg-white dark:bg-gray-800 rounded shadow p-6 text-center">
                <Lock size={48} className="mx-auto mb-4 text-gray-400" />
                <h2 className="text-xl font-bold dark:text-white mb-2">Credentials Vault</h2>
                <p className="text-gray-500 dark:text-gray-400 mb-4">
                    {firstTime
                        ? 'First time here? Choose a strong master password to protect your credentials.'
                        : 'Enter your master password to unlock.'}
                </p>
                <form onSubmit={handleSubmit}>
                    <input
                        type="password"
                        placeholder={firstTime ? 'New Master Password' : 'Master Password'}
                        value={masterPassword}
                        onChange={e => setMasterPassword(e.target.value)}
                        className="w-full rounded border p-2 mb-3 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                        disabled={unlocking}
                        autoFocus
                    />
                    {unlockError && <p className="text-red-500 text-sm mb-3">{unlockError}</p>}
                    <button
                        type="submit"
                        disabled={unlocking || !masterPassword}
                        className="flex w-full items-center justify-center gap-2 rounded bg-blue-600 py-2 text-white hover:bg-blue-700 disabled:opacity-50"
                    >
                        {unlocking && <Loader2 size={16} className="animate-spin" />}
                        {unlocking ? (firstTime ? 'Setting password...' : 'Unlocking...') : (firstTime ? 'Set Master Password' : 'Unlock')}
                    </button>
                </form>
            </div>
        </div>
    )
}
