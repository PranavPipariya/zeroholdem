import { Route, Routes } from 'react-router-dom'
import { Layout } from './components/Layout'
import { GamePage } from './pages/GamePage'
import { LobbyPage } from './pages/LobbyPage'

export default function App() {
  return (
    <Routes>
      <Route
        path="/"
        element={
          <Layout sessionsOnline={1}>
            <LobbyPage />
          </Layout>
        }
      />
      <Route path="/room/:id" element={<GamePage />} />
      <Route
        path="*"
        element={
          <Layout sessionsOnline={1}>
            <LobbyPage />
          </Layout>
        }
      />
    </Routes>
  )
}
