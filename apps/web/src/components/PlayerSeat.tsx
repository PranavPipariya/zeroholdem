import { clsx } from 'clsx'
import { Coins, Crown, Timer } from 'lucide-react'
import { PlayerView } from '../types'
import { PlayingCard } from './PlayingCard'

interface PlayerSeatProps {
  player: PlayerView
  isCurrentTurn: boolean
  isMe: boolean
  timeRemaining?: number
}

export function PlayerSeat({ player, isCurrentTurn, isMe, timeRemaining }: PlayerSeatProps) {
  return (
    <div
      className={clsx(
        'player-seat animate-fade-in',
        isCurrentTurn && 'current-turn animate-pulse-gold',
        isMe && 'is-me',
        player.folded && 'folded'
      )}
    >
      {isCurrentTurn && typeof timeRemaining === 'number' && (
        <div
          className={clsx(
            'turn-timer absolute -top-8 left-1/2 transform -translate-x-1/2 z-20',
            timeRemaining <= 10 && 'urgent animate-timer-pulse'
          )}
        >
          <Timer className="w-3.5 h-3.5" />
          <span>{Math.max(timeRemaining, 0)}s</span>
        </div>
      )}

      <div className="flex gap-1.5 mb-2 justify-center">
        <PlayingCard label={player.holeCards[0]} faceDown={player.holeCards[0] === '🂠'} size="small" animate delay={0} />
        <PlayingCard label={player.holeCards[1]} faceDown={player.holeCards[1] === '🂠'} size="small" animate delay={100} />
      </div>

      <div
        className={clsx('relative rounded-xl px-4 py-2.5 text-center min-w-[120px]', 'transition-all duration-300')}
        style={{
          background: isMe
            ? 'linear-gradient(135deg, hsl(43 96% 56% / 0.15) 0%, hsl(240 15% 10% / 0.95) 100%)'
            : 'linear-gradient(135deg, hsl(240 15% 14% / 0.95) 0%, hsl(240 15% 8% / 0.95) 100%)',
          backdropFilter: 'blur(8px)',
          border: isMe ? '1px solid hsl(43 96% 56% / 0.3)' : '1px solid hsl(240 12% 20% / 0.5)',
        }}
      >
        <div className="flex items-center justify-center gap-1.5 mb-1">
          {isMe ? <Crown className="w-3 h-3 gold-text" /> : null}
          <span className={clsx('text-sm font-medium truncate max-w-[85px]', isMe ? 'gold-text' : 'text-gray-100')}>
            {player.name}
          </span>
        </div>

        <div className="flex items-center justify-center gap-1">
          <Coins className="w-3.5 h-3.5 gold-text" />
          <span className="text-base font-bold gold-text-gradient">{player.stack.toLocaleString()}</span>
        </div>

        <div className="flex flex-wrap justify-center gap-1 mt-1.5">
          {player.folded ? (
            <span className="px-2 py-0.5 rounded text-[10px] font-medium uppercase tracking-wider bg-gray-700/80 text-gray-400">
              Folded
            </span>
          ) : null}
          <span
            className="px-2 py-0.5 rounded text-[10px] font-semibold"
            style={{
              background: 'linear-gradient(135deg, hsl(210 70% 50%) 0%, hsl(210 75% 40%) 100%)',
              color: 'white',
            }}
          >
            In Pot: {player.contribution.toLocaleString()}
          </span>
          {player.lastAction ? (
            <span className="px-2 py-0.5 rounded text-[10px] font-medium uppercase tracking-wider bg-gray-800/80 text-gray-300">
              {player.lastAction}
            </span>
          ) : null}
        </div>

        <div className="flex justify-center gap-1 mt-1.5">
          {player.isDealer ? <span className="badge badge-dealer">D</span> : null}
        </div>
      </div>

      {isCurrentTurn ? (
        <div
          className="absolute inset-0 rounded-2xl pointer-events-none"
          style={{
            background: 'radial-gradient(ellipse at center, hsl(43 96% 56% / 0.1) 0%, transparent 70%)',
          }}
        />
      ) : null}
    </div>
  )
}
