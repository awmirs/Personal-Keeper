// src/components/ViewSwitcher.tsx
import { LayoutList, LayoutGrid, AlignJustify } from 'lucide-react'
import { useViewStore, ViewType } from '../stores/viewStore'

const icons: Record<string, React.ReactNode> = {
    list: <LayoutList size={18} />,
    grid: <LayoutGrid size={18} />,
    compact: <AlignJustify size={18} />,
}

const allowedViews: ViewType[] = ['list', 'grid', 'compact'] // we'll expand later

export default function ViewSwitcher({ vaultKey }: { vaultKey: string }) {
    const view = useViewStore((s) => s.views[vaultKey] || 'list')
    const setView = useViewStore((s) => s.setView)

    return (
        <div className="flex items-center gap-0.5 rounded-lg bg-gray-100 p-0.5 dark:bg-gray-700/80">
            {allowedViews.map((key) => (
                <button
                    key={key}
                    type="button"
                    aria-label={`Switch to ${key} view`}
                    aria-pressed={view === key}
                    onClick={() => setView(vaultKey, key)}
                    className={`rounded-md p-1.5 transition-colors ${
                        view === key
                            ? 'bg-white text-gray-900 shadow-sm dark:bg-gray-600 dark:text-white'
                            : 'text-gray-500 hover:bg-gray-200 hover:text-gray-800 dark:text-gray-400 dark:hover:bg-gray-600 dark:hover:text-gray-200'
                    }`}
                    title={key.charAt(0).toUpperCase() + key.slice(1)}
                >
                    {icons[key]}
                </button>
            ))}
        </div>
    )
}