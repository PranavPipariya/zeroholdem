import { clsx } from 'clsx'

interface PlayingCardProps {
  label?: string
  faceDown?: boolean
  size?: 'small' | 'medium' | 'large'
  animate?: boolean
  delay?: number
}

const sizeClasses = {
  small: 'w-11 h-16 text-sm',
  medium: 'w-16 h-24 text-xl',
  large: 'w-24 h-36 text-3xl',
}

function parseLabel(label: string): { rank: string; suit: string } | null {
  if (!label || label === '🂠' || label === '•') {
    return null
  }

  const suit = label.slice(-1)
  const rank = label.slice(0, -1)
  if (!rank || !suit) {
    return null
  }
  return { rank, suit }
}

export function PlayingCard({ label, faceDown, size = 'medium', animate = false, delay = 0 }: PlayingCardProps) {
  if (faceDown || !label || label === '🂠' || label === '•') {
    return (
      <div
        className={clsx(
          'playing-card face-down relative rounded-xl flex items-center justify-center overflow-hidden',
          animate && 'animate-card-deal opacity-0',
          sizeClasses[size]
        )}
        style={{ animationDelay: `${delay}ms` }}
      />
    )
  }

  const parsed = parseLabel(label)
  if (!parsed) {
    return <div className={clsx('playing-card face-down', sizeClasses[size])} />
  }

  const isRed = parsed.suit === '♥' || parsed.suit === '♦'

  return (
    <div
      className={clsx(
        'playing-card relative rounded-xl flex flex-col items-center justify-center overflow-hidden',
        isRed ? 'card-red' : 'card-black',
        animate && 'animate-card-deal opacity-0',
        sizeClasses[size]
      )}
      style={{ animationDelay: `${delay}ms` }}
    >
      <div className="absolute top-1 left-1.5 flex flex-col items-center leading-none text-xs">
        <span className="font-bold">{parsed.rank}</span>
        <span>{parsed.suit}</span>
      </div>

      <span className="relative z-10 text-3xl">{parsed.suit}</span>

      <div className="absolute bottom-1 right-1.5 flex flex-col items-center leading-none rotate-180 text-xs">
        <span className="font-bold">{parsed.rank}</span>
        <span>{parsed.suit}</span>
      </div>
    </div>
  )
}
