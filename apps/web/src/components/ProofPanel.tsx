import { ShieldCheck, ShieldX, TimerReset, ScrollText } from 'lucide-react'
import { ProofCheckpoint, TranscriptRow } from '../types'

interface ProofPanelProps {
  checkpoints: ProofCheckpoint[]
  transcript: TranscriptRow[]
  verificationRate: number
  transcriptRoot: string
  relayRoot: string
  transcriptChainValid: boolean
}

export function ProofPanel({
  checkpoints,
  transcript,
  verificationRate,
  transcriptRoot,
  relayRoot,
  transcriptChainValid,
}: ProofPanelProps) {
  return (
    <div className="fixed right-4 top-20 w-[360px] h-[calc(100vh-100px)] overflow-hidden z-30 animate-slide-in-right hidden xl:flex xl:flex-col gap-3">
      <section
        className="rounded-2xl p-4"
        style={{
          background: 'linear-gradient(135deg, hsl(240 15% 10% / 0.95) 0%, hsl(240 15% 6% / 0.95) 100%)',
          border: '1px solid hsl(32 94% 44% / 0.25)',
          backdropFilter: 'blur(12px)',
        }}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-lg font-display gold-text-gradient">Judge Mode</h3>
          <span className="text-sm text-emerald-300">{verificationRate}% pass</span>
        </div>

        <div className="mt-3 space-y-2 max-h-56 overflow-y-auto pr-1">
          {checkpoints.map((checkpoint) => (
            <div
              key={checkpoint.id}
              className="rounded-xl p-2.5 text-xs"
              style={{
                border:
                  checkpoint.status === 'verified'
                    ? '1px solid hsl(145 70% 40% / 0.35)'
                    : checkpoint.status === 'failed'
                      ? '1px solid hsl(0 70% 50% / 0.35)'
                      : '1px solid hsl(240 12% 24% / 0.6)',
                background:
                  checkpoint.status === 'verified'
                    ? 'linear-gradient(135deg, hsl(145 70% 35% / 0.15) 0%, hsl(145 70% 25% / 0.08) 100%)'
                    : checkpoint.status === 'failed'
                      ? 'linear-gradient(135deg, hsl(0 70% 35% / 0.12) 0%, hsl(0 70% 25% / 0.08) 100%)'
                      : 'linear-gradient(135deg, hsl(240 15% 15% / 0.6) 0%, hsl(240 15% 10% / 0.6) 100%)',
              }}
            >
              <div className="flex items-center gap-2">
                {checkpoint.status === 'verified' ? (
                  <ShieldCheck className="w-3.5 h-3.5 text-emerald-300" />
                ) : checkpoint.status === 'failed' ? (
                  <ShieldX className="w-3.5 h-3.5 text-red-300" />
                ) : (
                  <TimerReset className="w-3.5 h-3.5 text-gray-400" />
                )}
                <span className="font-semibold text-gray-100">{checkpoint.title}</span>
              </div>
              <p className="mt-1 text-gray-400">{checkpoint.detail}</p>
              <p className="mt-1 text-[10px] text-amber-300">{checkpoint.latencyMs}ms</p>
            </div>
          ))}
        </div>
      </section>

      <section
        className="rounded-2xl p-4 flex-1 overflow-hidden"
        style={{
          background: 'linear-gradient(135deg, hsl(240 15% 10% / 0.95) 0%, hsl(240 15% 6% / 0.95) 100%)',
          border: '1px solid hsl(32 94% 44% / 0.25)',
          backdropFilter: 'blur(12px)',
        }}
      >
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-lg font-display gold-text-gradient flex items-center gap-2">
            <ScrollText className="w-4 h-4" /> Transcript
          </h3>
          <span className={transcriptChainValid ? 'text-emerald-300 text-xs' : 'text-red-300 text-xs'}>
            {transcriptChainValid ? 'Chain Valid' : 'Chain Invalid'}
          </span>
        </div>

        <div className="mt-2 text-[11px] text-gray-500 space-y-1">
          <p>Root: {transcriptRoot.slice(0, 16)}...</p>
          <p>Relay: {relayRoot.slice(0, 16)}...</p>
        </div>

        <div className="mt-3 h-[calc(100%-80px)] overflow-y-auto space-y-2 pr-1">
          {transcript.map((row, index) => (
            <div key={`${row.phase}-${index}`} className="rounded-xl border border-gray-800/80 bg-gray-950/40 p-2 text-[11px]">
              <p className="text-amber-300 font-semibold">{row.phase}</p>
              <p className="text-gray-300">{row.actor}</p>
              <p className="text-gray-500">payload {row.payloadHash}</p>
              <p className="text-gray-500">proof {row.proofHash}</p>
              <p className="text-gray-600">root {row.root}</p>
            </div>
          ))}
        </div>
      </section>
    </div>
  )
}
