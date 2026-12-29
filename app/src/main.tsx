import '@fontsource-variable/outfit/wght.css'
import '@fontsource-variable/plus-jakarta-sans/wght.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App.tsx'
import { loadBackend } from './engine/index.ts'
import './styles/base.css'
import './styles/screens.css'

const root = document.getElementById('app')
if (root) {
  void loadBackend().then((backend) => createRoot(root).render(<StrictMode><App backend={backend} /></StrictMode>))
}

if (import.meta.env.PROD && import.meta.env.MODE === 'web' && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register(`${import.meta.env.BASE_URL}sw.js`)
}
