import { ChevronRight, Coins, Crown, RefreshCw, Sparkles, Users } from 'lucide-react'
import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { getDemoRooms } from '../lib/api'
import { DemoRoom } from '../types'

export function LobbyPage() {
  const [rooms, setRooms] = useState<DemoRoom[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')

  const navigate = useNavigate()

  const fetchRooms = async () => {
    setLoading(true)
    setError('')
    try {
      const data = await getDemoRooms()
      setRooms(data)
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to load rooms')
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void fetchRooms()
  }, [])

  return (
    <div className="container mx-auto px-4 py-10 max-w-6xl">
      <div className="flex items-center justify-between mb-10 animate-fade-in">
        <div>
          <div className="flex items-center gap-3 mb-2">
            <Crown className="w-8 h-8 gold-text" />
            <h1 className="text-4xl font-display gold-text-gradient">Poker Lobby</h1>
          </div>
          <p className="text-gray-500 ml-11">Create a room or join an existing room with a second player.</p>
        </div>

        <button
          onClick={() => void fetchRooms()}
          disabled={loading}
          className="btn-luxury btn-velvet flex items-center gap-2"
        >
          <RefreshCw className={`w-4 h-4 ${loading ? 'animate-spin' : ''}`} />
          Refresh
        </button>
      </div>

      {error ? (
        <div
          className="p-4 rounded-xl mb-6 border animate-fade-in"
          style={{
            background: 'linear-gradient(135deg, hsl(0 70% 20% / 0.2) 0%, hsl(0 70% 15% / 0.1) 100%)',
            borderColor: 'hsl(0 60% 40% / 0.3)',
          }}
        >
          <p className="text-red-400">{error}</p>
        </div>
      ) : null}

      {rooms.length === 0 && !loading ? (
        <div className="text-center py-20 animate-fade-in">
          <div className="w-20 h-20 rounded-full mx-auto mb-6 flex items-center justify-center glass-gold">
            <Sparkles className="w-10 h-10 gold-text" />
          </div>
          <p className="text-xl text-gray-400 mb-2">No tables available</p>
          <p className="text-sm text-gray-600">Retry in a second. API may still be booting.</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
          {rooms.map((room, index) => {
            const isCreate = room.id === 'new'
            const availableSeats = room.availableSeats?.join(', ') ?? '1, 2'

            return (
              <div
                key={`${room.id}-${index}`}
                className="table-card group cursor-pointer animate-slide-up"
                style={{ animationDelay: `${index * 100}ms` }}
                onClick={() => navigate(isCreate ? '/room/new' : `/room/${room.id}`)}
              >
                <div className="flex items-start justify-between mb-5">
                  <h2 className="text-xl font-display text-gray-100 group-hover:gold-text transition-colors">{room.name}</h2>
                  <span
                    className="px-3 py-1 rounded-full text-xs font-semibold uppercase tracking-wider"
                    style={{
                      background:
                        room.status === 'open'
                          ? 'linear-gradient(135deg, hsl(145 70% 35% / 0.2) 0%, hsl(145 70% 25% / 0.1) 100%)'
                          : room.status === 'settled'
                            ? 'linear-gradient(135deg, hsl(0 0% 35% / 0.2) 0%, hsl(0 0% 25% / 0.1) 100%)'
                            : 'linear-gradient(135deg, hsl(43 90% 50% / 0.2) 0%, hsl(43 90% 40% / 0.1) 100%)',
                      color:
                        room.status === 'open'
                          ? 'hsl(145 70% 55%)'
                          : room.status === 'settled'
                            ? 'hsl(0 0% 70%)'
                            : 'hsl(43 90% 60%)',
                      border:
                        room.status === 'open'
                          ? '1px solid hsl(145 70% 40% / 0.3)'
                          : room.status === 'settled'
                            ? '1px solid hsl(0 0% 40% / 0.3)'
                            : '1px solid hsl(43 90% 50% / 0.3)',
                    }}
                  >
                    {isCreate ? 'Create' : room.status === 'open' ? 'Open' : room.status === 'settled' ? 'Settled' : 'In Progress'}
                  </span>
                </div>

                <div className="space-y-3 text-sm">
                  <div className="flex items-center justify-between py-2 border-b border-gray-800/50">
                    <span className="text-gray-500">Blinds</span>
                    <span className="font-medium gold-text">
                      {room.smallBlind} / {room.bigBlind}
                    </span>
                  </div>

                  <div className="flex items-center justify-between py-2 border-b border-gray-800/50">
                    <span className="text-gray-500 flex items-center gap-1.5">
                      <Coins className="w-4 h-4" />
                      Buy-in
                    </span>
                    <span className="font-medium text-gray-200">
                      {room.minBuyIn.toLocaleString()} - {room.maxBuyIn.toLocaleString()}
                    </span>
                  </div>

                  <div className="flex items-center justify-between py-2 border-b border-gray-800/50">
                    <span className="text-gray-500 flex items-center gap-1.5">
                      <Users className="w-4 h-4" />
                      Players
                    </span>
                    <span className="font-medium text-gray-200">
                      {room.currentPlayerCount} / {room.maxPlayers}
                    </span>
                  </div>

                  <div className="flex items-center justify-between py-2">
                    <span className="text-gray-500">Seats Open</span>
                    <span className="font-medium gold-text">{availableSeats}</span>
                  </div>
                </div>

                <button
                  onClick={(event) => {
                    event.stopPropagation()
                    navigate(isCreate ? '/room/new' : `/room/${room.id}`)
                  }}
                  className="w-full mt-6 btn-luxury btn-gold py-3.5 flex items-center justify-center gap-2"
                >
                  <span className="font-semibold">{isCreate ? 'Create Room' : 'Join Room'}</span>
                  <ChevronRight className="w-5 h-5 group-hover:translate-x-1 transition-transform" />
                </button>
              </div>
            )
          })}
        </div>
      )}
    </div>
  )
}
