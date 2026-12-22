// src/stores/viewStore.ts
import { create } from 'zustand'
import { persist } from 'zustand/middleware'

export type ViewType = 'list' | 'grid' | 'compact' | 'card' | 'table'

function getInitialDesktopSidebarOpen(): boolean {
    if (typeof window === 'undefined') return true
    const stored = localStorage.getItem('desktopSidebarOpen')
    return stored === null ? true : stored === 'true'
}

interface ViewState {
    views: Record<string, ViewType>
    desktopSidebarOpen: boolean
    setView: (vault: string, view: ViewType) => void
    getView: (vault: string) => ViewType
    setDesktopSidebarOpen: (open: boolean) => void
}

export const useViewStore = create<ViewState>()(
    persist(
        (set, get) => ({
            views: {
                notes: 'list',
                clipboard: 'list',
                todos: 'list',
                bookmarks: 'list',
                contacts: 'list',
                credentials: 'list',
            },
            setView: (vault, view) =>
                set((state) => ({ views: { ...state.views, [vault]: view } })),
            desktopSidebarOpen: getInitialDesktopSidebarOpen(),
            getView: (vault) => get().views[vault] || 'list',
            setDesktopSidebarOpen: (open) => set({ desktopSidebarOpen: open }),
        }),
        { name: 'view-preferences' }
    )
)