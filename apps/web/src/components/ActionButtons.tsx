import { clsx } from 'clsx'
import { Check, Coins, Flame, TrendingUp, X } from 'lucide-react'
import { useEffect, useState } from 'react'

interface ActionButtonsProps {
  canAct: boolean
  callAmount: number
  stack: number
  minRaise: number
  defaultRaise: number
  busy: boolean
  onFold: () => void
  onCheckCall: () => void
  onRaise: (amount: number) => void
}

export function ActionButtons({
  canAct,
  callAmount,
  stack,
  minRaise,
  defaultRaise,
  busy,
  onFold,
  onCheckCall,
  onRaise,
}: ActionButtonsProps) {
  const effectiveMinRaise = Math.max(minRaise, 20)
  const maxRaise = Math.max(effectiveMinRaise, stack - callAmount)
  const canRaise = canAct && maxRaise >= effectiveMinRaise && stack > callAmount

  const [raiseAmount, setRaiseAmount] = useState(Math.min(Math.max(defaultRaise, effectiveMinRaise), maxRaise))

  useEffect(() => {
    setRaiseAmount(Math.min(Math.max(defaultRaise, effectiveMinRaise), maxRaise))
  }, [defaultRaise, effectiveMinRaise, maxRaise])

  const presets = [
    { label: 'Min', amount: effectiveMinRaise },
    { label: '2x', amount: effectiveMinRaise * 2 },
    { label: '3x', amount: effectiveMinRaise * 3 },
    { label: 'All', amount: maxRaise },
  ].filter((item) => item.amount >= effectiveMinRaise && item.amount <= maxRaise)

  return (
    <div className="fixed bottom-28 left-1/2 transform -translate-x-1/2 z-30 animate-slide-up">
      <div
        className="rounded-2xl p-5 min-w-[420px]"
        style={{
          background: 'linear-gradient(135deg, hsl(240 15% 10% / 0.98) 0%, hsl(240 15% 6% / 0.98) 100%)',
          backdropFilter: 'blur(20px)',
          border: '1px solid hsl(32 94% 44% / 0.3)',
          boxShadow: '0 20px 60px rgba(0, 0, 0, 0.5), 0 0 40px hsl(32 94% 44% / 0.1), inset 0 1px 0 hsl(32 94% 44% / 0.1)',
        }}
      >
        {canRaise ? (
          <div className="mb-5">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-2">
                <TrendingUp className="w-4 h-4 gold-text" />
                <span className="text-sm text-gray-400 font-medium uppercase tracking-wider">Raise To</span>
              </div>
              <div className="flex items-center gap-1.5">
                <Coins className="w-4 h-4 gold-text" />
                <span className="text-xl font-bold gold-text-gradient">{(callAmount + raiseAmount).toLocaleString()}</span>
              </div>
            </div>

            <input
              type="range"
              min={effectiveMinRaise}
              max={maxRaise}
              value={raiseAmount}
              onChange={(event) => setRaiseAmount(Number(event.target.value))}
              className="w-full h-2 rounded-lg appearance-none cursor-pointer focus-gold"
              disabled={!canAct || busy}
            />

            <div className="flex gap-2 mt-3">
              {presets.map((preset) => (
                <button
                  key={preset.label}
                  onClick={() => setRaiseAmount(preset.amount)}
                  className={clsx(
                    'flex-1 px-3 py-2 rounded-lg text-sm font-semibold transition-all duration-200',
                    raiseAmount === preset.amount
                      ? 'bg-gradient-to-br from-amber-500/20 to-amber-600/20 border border-amber-500/40 text-amber-400'
                      : 'bg-gray-800/60 border border-gray-700/50 text-gray-400 hover:bg-gray-700/60 hover:text-gray-300'
                  )}
                  disabled={!canAct || busy}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </div>
        ) : null}

        <div className="flex gap-3">
          <button
            onClick={onFold}
            disabled={!canAct || busy}
            className="btn-luxury btn-danger flex-1 py-3.5 flex items-center justify-center gap-2 disabled:opacity-50"
          >
            <X className="w-5 h-5" />
            <span className="font-semibold">Fold</span>
          </button>

          <button
            onClick={onCheckCall}
            disabled={!canAct || busy}
            className="btn-luxury btn-velvet flex-1 py-3.5 flex items-center justify-center gap-2 disabled:opacity-50"
          >
            <Check className="w-5 h-5" />
            <span className="font-semibold">{callAmount > 0 ? `Call ${callAmount}` : 'Check'}</span>
          </button>

          <button
            onClick={() => onRaise(raiseAmount)}
            disabled={!canRaise || busy}
            className="btn-luxury btn-success flex-1 py-3.5 flex items-center justify-center gap-2 disabled:opacity-50"
          >
            <TrendingUp className="w-5 h-5" />
            <span className="font-semibold">Raise</span>
          </button>

          <button
            onClick={() => onRaise(maxRaise)}
            disabled={!canRaise || busy}
            className="btn-luxury btn-gold py-3.5 px-5 flex items-center justify-center gap-2 disabled:opacity-50"
          >
            <Flame className="w-5 h-5" />
            <div className="flex flex-col items-start leading-tight">
              <span className="font-bold text-sm">ALL-IN</span>
              <span className="text-xs opacity-80">{stack.toLocaleString()}</span>
            </div>
          </button>
        </div>
      </div>
    </div>
  )
}
