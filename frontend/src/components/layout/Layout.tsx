import { useState, useEffect } from 'react'
import {Outlet, Link, useNavigate, useLocation} from 'react-router-dom'
import { useAuthStore } from '../../lib/auth'
import { useViewStore } from '../../stores/viewStore'
import {
    Bookmark,
    CheckSquare,
    Clipboard,
    FileText,
    Lock,
    LogOut,
    Menu,
    MessageSquare,
    PanelLeftClose,
    PanelLeftOpen,
    Settings,
    User,
    X,
} from 'lucide-react'
import GlobalSearch from '../GlobalSearch'

export default function Layout() {
    const navigate = useNavigate()
    const logout = useAuthStore((s) => s.logout)
    const location = useLocation()
    const isFullBleed = location.pathname === '/' || location.pathname === '/saved'

    useEffect(() => {
        const down = (e: KeyboardEvent) => {
            if (e.key.toLowerCase() === 'k' && (e.metaKey || e.ctrlKey)) {
                // Saved Messages handles Ctrl+K with its own search sidebar.
                if (location.pathname === '/' || location.pathname === '/saved') return
                e.preventDefault()
                setGlobalSearchOpen((open) => !open)
            }
        }
        document.addEventListener('keydown', down)
        return () => document.removeEventListener('keydown', down)
    }, [location.pathname])

    const desktopSidebarOpen = useViewStore((s) => s.desktopSidebarOpen)
    const setDesktopSidebarOpen = useViewStore((s) => s.setDesktopSidebarOpen)

    // Determine initial state based on screen size and persisted preference
    const [sidebarOpen, setSidebarOpen] = useState(() => {
        const mq = window.matchMedia('(min-width: 1024px)')
        if (!mq.matches) return false // mobile always starts closed
        return desktopSidebarOpen
    })

    const [mounted, setMounted] = useState(false)

    useEffect(() => {
        setMounted(true)
    }, [])

    // Persist desktop sidebar state in viewStore whenever it changes
    useEffect(() => {
        if (mounted && window.matchMedia('(min-width: 1024px)').matches) {
            setDesktopSidebarOpen(sidebarOpen)
        }
    }, [sidebarOpen, mounted, setDesktopSidebarOpen])

    const [globalSearchOpen, setGlobalSearchOpen] = useState(false)

    const handleLogout = () => {
        logout()
        navigate('/login')
    }

    const navLinks = [
        { to: '/', label: 'Saved Messages', icon: MessageSquare },
        { to: '/notes', label: 'Notes', icon: FileText },
        { to: '/clipboard', label: 'Clipboard', icon: Clipboard },
        { to: '/todos', label: 'Todos', icon: CheckSquare },
        { to: '/bookmarks', label: 'Bookmarks', icon: Bookmark },
        { to: '/contacts', label: 'Contacts', icon: User },
        { to: '/credentials', label: 'Credentials', icon: Lock },
    ]

    return (
        <div className="relative flex h-screen overflow-hidden bg-gray-50 dark:bg-gray-900">
            {/* Sidebar */}
            <aside
                className={`
          fixed inset-y-0 left-0 z-50 w-64 px-3 py-4
          bg-white dark:bg-gray-800 text-gray-900 dark:text-white
          border-r border-gray-200 dark:border-gray-700
          transform
          ${mounted ? 'transition-[transform,width] duration-200 ease-in-out' : ''}
          flex flex-col h-full overflow-y-auto overflow-x-hidden
          lg:translate-x-0
          ${sidebarOpen ? 'translate-x-0 lg:w-64' : '-translate-x-full lg:w-16'}
        `}
            >
                <div className="h-full flex flex-col relative">
                    <div className="flex items-center h-10 mb-5 lg:mb-4">
                        <h1
                            className={`min-w-0 overflow-hidden whitespace-nowrap text-xl font-bold ${
                                mounted ? 'transition-[opacity,max-width,padding] duration-200 ease-in-out' : ''
                            } ${
                                sidebarOpen
                                    ? 'max-w-[12rem] px-2.5 opacity-100'
                                    : 'max-w-[12rem] px-2.5 opacity-100 lg:max-w-0 lg:px-0 lg:opacity-0 lg:pointer-events-none'
                            }`}
                        >
                            Personal Keeper
                        </h1>
                        <button
                            onClick={() => setSidebarOpen((prev) => !prev)}
                            className="ml-auto flex h-10 w-10 shrink-0 items-center justify-center rounded-lg hover:bg-gray-200 dark:hover:bg-gray-700 transition-colors"
                            aria-label={sidebarOpen ? 'Collapse sidebar' : 'Expand sidebar'}
                            title={sidebarOpen ? 'Collapse sidebar' : 'Expand sidebar'}
                        >
                            <X size={20} className="lg:hidden text-gray-600 dark:text-white" />
                            {sidebarOpen ? (
                                <PanelLeftClose size={20} className="hidden lg:block text-gray-600 dark:text-gray-300" />
                            ) : (
                                <PanelLeftOpen size={20} className="hidden lg:block text-gray-600 dark:text-gray-300" />
                            )}
                        </button>
                    </div>

                    <nav className="space-y-1">
                        {navLinks.map((link) => {
                            const Icon = link.icon
                            const isActive = link.to === '/'
                                ? location.pathname === '/'
                                : location.pathname.startsWith(link.to)
                            return (
                                <Link
                                    key={link.to}
                                    to={link.to}
                                    title={!sidebarOpen ? link.label : undefined}
                                    aria-label={link.label}
                                    className={`flex items-center gap-3 h-10 px-2.5 rounded-lg overflow-hidden whitespace-nowrap transition-colors hover:bg-gray-100 dark:hover:bg-gray-700 ${
                                        isActive ? 'bg-gray-200 dark:bg-gray-700 font-semibold' : ''
                                    }`}
                                    onClick={() => {
                                        if (!window.matchMedia('(min-width: 1024px)').matches) {
                                            setSidebarOpen(false)
                                        }
                                    }}
                                >
                                    <Icon size={20} className="shrink-0" />
                                    <span
                                        className={`${mounted ? 'transition-opacity duration-150' : ''} ${
                                            sidebarOpen ? 'opacity-100' : 'opacity-100 lg:opacity-0'
                                        }`}
                                    >
                                        {link.label}
                                    </span>
                                </Link>
                            )
                        })}
                    </nav>

                    <div className="space-y-1 mt-auto pt-2">
                        <Link
                            to="/settings"
                            title={!sidebarOpen ? 'Settings' : undefined}
                            aria-label="Settings"
                            className={`flex items-center gap-3 h-10 w-full px-2.5 rounded-lg overflow-hidden whitespace-nowrap transition-colors hover:bg-gray-100 dark:hover:bg-gray-700 ${
                                location.pathname === '/settings' ? 'bg-gray-200 dark:bg-gray-700 font-semibold' : ''
                            }`}
                            onClick={() => {
                                if (!window.matchMedia('(min-width: 1024px)').matches) {
                                    setSidebarOpen(false)
                                }
                            }}
                        >
                            <Settings size={20} className="shrink-0" />
                            <span
                                className={`${mounted ? 'transition-opacity duration-150' : ''} ${
                                    sidebarOpen ? 'opacity-100' : 'opacity-100 lg:opacity-0'
                                }`}
                            >
                                Settings
                            </span>
                        </Link>
                        <button
                            onClick={handleLogout}
                            title={!sidebarOpen ? 'Logout' : undefined}
                            aria-label="Logout"
                            className="flex items-center gap-3 h-10 w-full px-2.5 rounded-lg overflow-hidden whitespace-nowrap text-left text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/50 transition-colors"
                        >
                            <LogOut size={20} className="shrink-0" />
                            <span
                                className={`${mounted ? 'transition-opacity duration-150' : ''} ${
                                    sidebarOpen ? 'opacity-100' : 'opacity-100 lg:opacity-0'
                                }`}
                            >
                                Logout
                            </span>
                        </button>
                    </div>
                </div>
            </aside>

            {/* Overlay for mobile */}
            {sidebarOpen && (
                <div
                    className="fixed inset-0 bg-black/50 z-40 lg:hidden"
                    onClick={() => setSidebarOpen(false)}
                />
            )}

            {/* Main content */}
            <div className={`flex-1 flex flex-col min-w-0 ${mounted ? 'transition-[margin-left] duration-200 ease-in-out' : ''} ${sidebarOpen ? 'lg:ml-64' : 'lg:ml-16'}`}>
                <header className="lg:hidden shrink-0 bg-white dark:bg-gray-800 border-b border-gray-200 dark:border-gray-700 px-3 py-2 flex items-center">
                    <button
                        onClick={() => setSidebarOpen(true)}
                        className="flex-shrink-0 flex items-center justify-center w-9 h-9 rounded-lg hover:bg-gray-200 dark:hover:bg-gray-700 transition-colors"
                        aria-label="Open sidebar"
                        title="Open sidebar"
                    >
                        <Menu size={20} className="text-gray-700 dark:text-white" />
                    </button>
                </header>

                <main
                    className={`flex-1 min-h-0 dark:text-white ${
                        isFullBleed ? 'overflow-hidden' : 'p-4 lg:p-6 overflow-y-auto'
                    }`}
                >
                    <Outlet />
                </main>
            </div>
            <GlobalSearch isOpen={globalSearchOpen} onClose={() => setGlobalSearchOpen(false)} />
        </div>
    )
}