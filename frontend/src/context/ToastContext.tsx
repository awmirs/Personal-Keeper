import { createContext, useCallback, useContext, useEffect, useRef, useState, ReactNode } from 'react'
import { AlertCircle, CheckCircle2, Info, X } from 'lucide-react'

export type ToastKind = 'error' | 'success' | 'info'

interface ToastItem {
    id: number
    message: string
    kind: ToastKind
}

interface ToastContextType {
    showToast: (message: string, kind?: ToastKind) => void
    showError: (message: string) => void
}

const ToastContext = createContext<ToastContextType | null>(null)

const KIND_STYLES: Record<ToastKind, string> = {
    error: 'border-red-200 bg-red-50 text-red-900 dark:border-red-800 dark:bg-red-950/90 dark:text-red-100',
    success: 'border-green-200 bg-green-50 text-green-900 dark:border-green-800 dark:bg-green-950/90 dark:text-green-100',
    info: 'border-gray-200 bg-white text-gray-900 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-100',
}

function ToastIcon({ kind }: { kind: ToastKind }) {
    if (kind === 'error') return <AlertCircle size={18} className="shrink-0 text-red-600 dark:text-red-400" />
    if (kind === 'success') return <CheckCircle2 size={18} className="shrink-0 text-green-600 dark:text-green-400" />
    return <Info size={18} className="shrink-0 text-blue-600 dark:text-blue-400" />
}

export function ToastProvider({ children }: { children: ReactNode }) {
    const [toasts, setToasts] = useState<ToastItem[]>([])
    const nextIdRef = useRef(1)
    const timersRef = useRef<Map<number, number>>(new Map())

    const dismiss = useCallback((id: number) => {
        const timer = timersRef.current.get(id)
        if (timer !== undefined) {
            window.clearTimeout(timer)
            timersRef.current.delete(id)
        }
        setToasts((prev) => prev.filter((t) => t.id !== id))
    }, [])

    const showToast = useCallback((message: string, kind: ToastKind = 'info') => {
        const id = nextIdRef.current++
        setToasts((prev) => [...prev, { id, message, kind }])
        const timeoutMs = kind === 'error' ? 6000 : 4000
        const timer = window.setTimeout(() => {
            timersRef.current.delete(id)
            setToasts((prev) => prev.filter((t) => t.id !== id))
        }, timeoutMs)
        timersRef.current.set(id, timer)
    }, [])

    const showError = useCallback((message: string) => {
        showToast(message, 'error')
    }, [showToast])

    useEffect(() => {
        const timers = timersRef.current
        return () => {
            timers.forEach((timer) => window.clearTimeout(timer))
            timers.clear()
        }
    }, [])

    return (
        <ToastContext.Provider value={{ showToast, showError }}>
            {children}
            {toasts.length > 0 && (
                <div
                    className="fixed bottom-4 right-4 z-50 flex w-full max-w-sm flex-col gap-2 px-4 sm:px-0"
                    aria-live="polite"
                >
                    {toasts.map((toast) => (
                        <div
                            key={toast.id}
                            role={toast.kind === 'error' ? 'alert' : 'status'}
                            className={`flex items-start gap-2.5 rounded-lg border p-3 text-sm shadow-xl ${KIND_STYLES[toast.kind]}`}
                        >
                            <ToastIcon kind={toast.kind} />
                            <p className="min-w-0 flex-1 break-words">{toast.message}</p>
                            <button
                                type="button"
                                onClick={() => dismiss(toast.id)}
                                aria-label="Dismiss notification"
                                className="shrink-0 rounded p-0.5 opacity-60 hover:opacity-100"
                            >
                                <X size={16} />
                            </button>
                        </div>
                    ))}
                </div>
            )}
        </ToastContext.Provider>
    )
}

export function useToast() {
    const context = useContext(ToastContext)
    if (!context) {
        throw new Error('useToast must be used within a ToastProvider')
    }
    return context
}
