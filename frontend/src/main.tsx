import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App'
import './template.css'
import './extra.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
