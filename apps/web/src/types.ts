export type ProofStatus = 'pending' | 'verified' | 'failed'

export interface ProofCheckpoint {
  id: string
  title: string
  detail: string
  status: ProofStatus
  latencyMs: number
}

export interface PlayerView {
  seat: number
  name: string
  stack: number
  contribution: number
  isDealer: boolean
  isActive: boolean
  folded: boolean
  lastAction: string
  holeCards: [string, string]
}

export interface TranscriptRow {
  phase: string
  actor: string
  payloadHash: string
  proofHash: string
  prevRoot: string
  root: string
  timestamp: string
  signatureValid: boolean
}

export interface SessionView {
  sessionId: number
  seed: number
  viewerSeat: number
  phase: string
  status: string
  pot: number
  toAct: number | null
  timeoutSecs: number
  deadlineTs: number
  canClaimTimeout: boolean
  canViewerAct: boolean
  viewerCallAmount: number
  minRaise: number
  winner: number | null
  handStatus: string
  joinedCount: number
  availableSeats: number[]
  players: [PlayerView, PlayerView]
  communityCards: string[]
  checkpoints: ProofCheckpoint[]
  transcript: TranscriptRow[]
  transcriptRoot: string
  relayRoot: string
  verificationRate: number
  transcriptChainValid: boolean
}

export interface DemoRoom {
  id: string
  name: string
  smallBlind: number
  bigBlind: number
  minBuyIn: number
  maxBuyIn: number
  maxPlayers: number
  status: 'open' | 'in_progress' | 'settled'
  currentPlayerCount: number
  phase?: string
  pot?: number
  availableSeats?: number[]
}

export interface JoinSessionResponse {
  sessionId: number
  seat: number
  seatToken: string
  session: SessionView
}
