import { Coins, User, Users, X } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'

interface JoinTableModalProps {
  open: boolean
  mode: 'create' | 'join'
  availableSeats: number[]
  defaultSeat: 1 | 2
  busy?: boolean
  onClose: () => void
  onSubmit: (payload: { seat: 1 | 2; buyIn: number; playerName: string }) => void
}

export function JoinTableModal({
  open,
  mode,
  availableSeats,
  defaultSeat,
  busy = false,
  onClose,
  onSubmit,
}: JoinTableModalProps) {
  const [seat, setSeat] = useState<1 | 2>(defaultSeat)
  const [buyIn, setBuyIn] = useState(2000)
  const [playerName, setPlayerName] = useState('')

  // Auto-select first available seat when availableSeats or modal open state changes
  useEffect(() => {
    if (open && availableSeats.length > 0 && !availableSeats.includes(seat)) {
      setSeat(availableSeats[0] as 1 | 2)
    }
  }, [open, availableSeats, seat])

  const canJoin = useMemo(
    () => buyIn >= 500 && buyIn <= 5000 && playerName.trim().length >= 2 && availableSeats.includes(seat),
    [buyIn, playerName, seat, availableSeats]
  )

  if (!open) return null

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm animate-fade-in">
      <div
        className="w-[540px] max-w-[calc(100vw-2rem)] rounded-3xl p-6"
        style={{
          background: 'linear-gradient(135deg, hsl(240 15% 12% / 0.98) 0%, hsl(240 15% 6% / 0.98) 100%)',
          border: '1px solid hsl(32 94% 44% / 0.3)',
          boxShadow: '0 30px 80px rgba(0, 0, 0, 0.65)',
        }}
      >
        <div className="flex items-start justify-between">
          <div>
            <h2 className="text-2xl font-display gold-text-gradient">
              {mode === 'create' ? 'Create ZeroHoldem Room' : 'Join ZeroHoldem Room'}
            </h2>
            <p className="text-sm text-gray-500 mt-1">
              {mode === 'create'
                ? 'Create a room and share the URL with player two.'
                : 'Join an existing room with your own seat.'}
            </p>
          </div>
          <button onClick={onClose} className="text-gray-400 hover:text-gray-200">
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="mt-6 grid gap-4">
          <div>
            <label htmlFor="player-name" className="text-xs uppercase tracking-wider text-gray-500">
              Player Name
            </label>
            <div className="mt-2 relative">
              <User className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-amber-300" />
              <input
                id="player-name"
                value={playerName}
                onChange={(event) => setPlayerName(event.target.value)}
                placeholder="Enter your player name"
                className="w-full rounded-xl bg-gray-950/50 border border-gray-800 px-10 py-2.5 text-gray-100 focus:outline-none focus:ring-2 focus:ring-amber-500/40"
              />
            </div>
          </div>

          <div>
            <label className="text-xs uppercase tracking-wider text-gray-500">Seat</label>
            <div className="mt-2 flex gap-2">
              {[1, 2].map((candidate) => {
                const seatCandidate = candidate as 1 | 2
                const available = availableSeats.includes(seatCandidate)
                return (
                  <button
                    key={seatCandidate}
                    className={
                      seat === seatCandidate
                        ? 'btn-luxury btn-gold flex-1 py-2.5 disabled:opacity-40'
                        : 'btn-luxury btn-velvet flex-1 py-2.5 disabled:opacity-40'
                    }
                    onClick={() => setSeat(seatCandidate)}
                    disabled={!available}
                  >
                    <Users className="w-4 h-4 inline mr-2" />
                    Seat {seatCandidate}
                    {!available ? ' (Taken)' : ''}
                  </button>
                )
              })}
            </div>
          </div>

          <div>
            <label htmlFor="buyin" className="text-xs uppercase tracking-wider text-gray-500">
              Buy-in
            </label>
            <div className="mt-2 relative">
              <Coins className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-amber-300" />
              <input
                id="buyin"
                type="number"
                min={500}
                max={5000}
                value={buyIn}
                onChange={(event) => setBuyIn(Number(event.target.value) || 500)}
                className="w-full rounded-xl bg-gray-950/50 border border-gray-800 px-10 py-2.5 text-gray-100 focus:outline-none focus:ring-2 focus:ring-amber-500/40"
              />
            </div>
            <p className="mt-1 text-xs text-gray-500">Allowed range: 500 to 5000</p>
          </div>
        </div>

        <div className="mt-6 flex gap-3 justify-end">
          <button onClick={onClose} className="btn-luxury btn-velvet py-2.5 px-5">
            Cancel
          </button>
          <button
            onClick={() => onSubmit({ seat, buyIn, playerName: playerName.trim() })}
            disabled={!canJoin || busy}
            className="btn-luxury btn-gold py-2.5 px-5 disabled:opacity-50"
          >
            {busy ? 'Setting up cryptography...' : mode === 'create' ? 'Create & Join' : 'Join Room'}
          </button>
        </div>
      </div>
    </div>
  )
}
