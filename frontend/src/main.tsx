import React from 'react'
import ReactDOM from 'react-dom/client'
import App from './App'
import './index.css'
import ErrorBoundary from './components/ErrorBoundary'
import { ConfirmationProvider } from './context/ConfirmationContext'   // add
import { ToastProvider } from './context/ToastContext'

ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
        <ErrorBoundary>
            <ConfirmationProvider>      {/* wrap */}
                <ToastProvider>
                    <App />
                </ToastProvider>
            </ConfirmationProvider>
        </ErrorBoundary>
    </React.StrictMode>,
)