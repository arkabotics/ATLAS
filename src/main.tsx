import { createRoot } from 'react-dom/client'
import '@fontsource-variable/inter'
import '@fontsource/jetbrains-mono/latin-400.css'
import './styles/studio.css'
import './styles/chat.css'
import './styles/dialogs.css'
import App from './App'
createRoot(document.getElementById('root')!).render(<App />)
