import { Coins, Sparkles, Trophy } from 'lucide-react'
import { SessionView } from '../types'
import { ActionButtons } from './ActionButtons'
import { PlayerSeat } from './PlayerSeat'
import { PlayingCard } from './PlayingCard'

interface PokerTableProps {
  session: SessionView
  viewerSeat: 1 | 2
  secondsLeft: number
  busy: boolean
  onAction: (action: 'check_call' | 'raise' | 'fold', amount?: number) => void
  onClaimTimeout: () => void
}

const SEAT_POSITIONS: Record<number, { top: string; left: string }> = {
  1: { top: '82%', left: '50%' },
  2: { top: '12%', left: '50%' },
}

export function PokerTable({
  session,
  viewerSeat,
  secondsLeft,
  busy,
  onAction,
  onClaimTimeout,
}: PokerTableProps) {
  const winner = session.winner
  const showWinner = session.phase === 'SETTLED' && winner !== null

  return (
    <div className="relative w-full h-[calc(100vh-86px)] flex items-center justify-center p-4 overflow-hidden">
      {showWinner ? (
        <div className="absolute inset-0 flex items-center justify-center z-50 pointer-events-none animate-scale-in">
          <div className="winner-overlay animate-winner-glow">
            <div className="flex justify-center mb-4">
              <div
                className="w-16 h-16 rounded-full flex items-center justify-center animate-float"
                style={{
                  background: 'linear-gradient(135deg, hsl(43 96% 56%) 0%, hsl(32 94% 44%) 100%)',
                  boxShadow: '0 0 30px hsl(43 96% 56% / 0.5)',
                }}
              >
                <Trophy className="w-8 h-8 text-gray-900" />
              </div>
            </div>
            <div className="text-3xl font-display gold-text-gradient mb-2">Seat {winner} Wins</div>
            <div className="text-lg text-gray-400 mb-4 flex items-center justify-center gap-2">
              <Sparkles className="w-4 h-4 gold-text" />
              <span>{session.handStatus}</span>
              <Sparkles className="w-4 h-4 gold-text" />
            </div>
            <div className="flex items-center justify-center gap-2 mt-4">
              <Coins className="w-8 h-8 gold-text" />
              <span className="text-4xl font-bold gold-text-gradient animate-shimmer">Pot Settled</span>
            </div>
          </div>
        </div>
      ) : null}

      <div className="poker-table relative w-full max-w-5xl aspect-[2/1] rounded-[50%]">
        <div className="absolute top-1/2 left-1/2 transform -translate-x-1/2 -translate-y-1/2 text-center z-10">
          <div className="pot-display animate-chip-drop">
            <div className="flex items-center justify-center gap-1.5 mb-1">
              <Coins className="w-4 h-4 gold-text" />
              <span className="text-xs uppercase tracking-widest text-gray-400 font-medium">Pot</span>
            </div>
            <div className="text-3xl font-bold gold-text-gradient">{session.pot.toLocaleString()}</div>
          </div>
        </div>

        <div className="absolute top-[34%] left-1/2 transform -translate-x-1/2 z-10">
          <div className="card-container">
            {Array.from({ length: 5 }, (_, index) => {
              const card = session.communityCards[index]
              return (
                <PlayingCard
                  key={`community-${index}`}
                  label={card}
                  faceDown={!card}
                  animate
                  delay={index * 90}
                />
              )
            })}
          </div>
        </div>

        <div className="absolute top-[18%] left-1/2 transform -translate-x-1/2">
          <div
            className="px-4 py-1.5 rounded-full text-xs font-semibold uppercase tracking-widest"
            style={{
              background: 'linear-gradient(135deg, hsl(43 96% 56% / 0.15) 0%, hsl(43 96% 56% / 0.05) 100%)',
              border: '1px solid hsl(43 96% 56% / 0.3)',
              color: 'hsl(43 96% 56%)',
            }}
          >
            {session.phase}
          </div>
        </div>

        {session.players.map((player) => {
          const position = SEAT_POSITIONS[player.seat] ?? SEAT_POSITIONS[1]
          const isCurrentTurn = session.toAct === player.seat
          return (
            <div key={player.seat} className="seat-position" style={{ top: position.top, left: position.left }}>
              <PlayerSeat
                player={player}
                isCurrentTurn={isCurrentTurn}
                isMe={viewerSeat === player.seat}
                timeRemaining={isCurrentTurn ? secondsLeft : undefined}
              />
            </div>
          )
        })}
      </div>

      <div className="fixed top-20 left-4 z-30 flex flex-col gap-2">
        <div className="btn-luxury btn-velvet py-2 px-4 text-center">You are Seat {viewerSeat}</div>
        <button
          className="btn-luxury btn-danger py-2 px-4"
          onClick={onClaimTimeout}
          disabled={!session.canClaimTimeout || busy}
        >
          Claim Timeout
        </button>
      </div>

      <ActionButtons
        canAct={session.canViewerAct && viewerSeat === session.viewerSeat}
        callAmount={session.viewerCallAmount}
        stack={session.players.find((p) => p.seat === viewerSeat)?.stack ?? 0}
        minRaise={session.minRaise}
        defaultRaise={Math.max(session.minRaise, 40)}
        busy={busy}
        onFold={() => onAction('fold')}
        onCheckCall={() => onAction('check_call')}
        onRaise={(amount) => onAction('raise', amount)}
      />
    </div>
  )
}
