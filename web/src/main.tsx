// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import React from 'react'
import ReactDOM from 'react-dom/client'
import './i18n'
import App from './App'
import AppErrorBoundary from './components/AppErrorBoundary'
import './styles/fonts.css'
import './styles/main.css'
import './styles/netra-look.css'
import './styles/tokens.css'
import './styles/apple-cards.css'
import './styles/cards-platform.css'
import './styles/cards-security.css'
import './styles/cards-ai.css'
import './styles/cards-fleetcloud.css'
import './styles/cards-classic.css'

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <AppErrorBoundary surface="app">
      <App />
    </AppErrorBoundary>
  </React.StrictMode>,
)
