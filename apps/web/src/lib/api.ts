import { DemoRoom, JoinSessionResponse, SessionView } from '../types'

const API_BASE = (import.meta.env.VITE_ZEROHOLDEM_API as string | undefined) ?? 'http://127.0.0.1:7070'

interface ApiErrorBody {
  error?: string
}

interface SessionSummaryApi {
  sessionId: number
  status: string
  phase: string
  joinedCount: number
  maxPlayers: number
  availableSeats: number[]
  pot: number
  createdAt: number
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  })

  const text = await response.text()
  const payload = text ? (JSON.parse(text) as T | ApiErrorBody) : null

  if (!response.ok) {
    const body = payload as ApiErrorBody | null
    throw new Error(body?.error ?? `Request failed with ${response.status}`)
  }

  return payload as T
}

export async function getHealth(): Promise<{ status: string; sessions: number }> {
  return request('/api/health')
}

export async function getDemoRooms(): Promise<DemoRoom[]> {
  const sessions = await request<SessionSummaryApi[]>('/api/sessions')

  const mapped = sessions.map((session) => ({
    id: String(session.sessionId),
    name: `ZeroHoldem Room #${session.sessionId}`,
    smallBlind: 10,
    bigBlind: 20,
    minBuyIn: 500,
    maxBuyIn: 5000,
    maxPlayers: session.maxPlayers,
    status: (session.status as DemoRoom['status']) ?? 'open',
    currentPlayerCount: session.joinedCount,
    phase: session.phase,
    pot: session.pot,
    availableSeats: session.availableSeats,
  }))

  return [{
    id: 'new',
    name: 'Create New ZeroHoldem Room',
    smallBlind: 10,
    bigBlind: 20,
    minBuyIn: 500,
    maxBuyIn: 5000,
    maxPlayers: 2,
    status: 'open',
    currentPlayerCount: 0,
    availableSeats: [1, 2],
  }, ...mapped]
}

export async function startSession(payload: {
  hostSeat: 1 | 2
  hostName?: string
  seed?: number
  buyIn?: number
  timeoutSecs?: number
}): Promise<JoinSessionResponse> {
  return request('/api/session/start', {
    method: 'POST',
    body: JSON.stringify({
      host_seat: payload.hostSeat,
      host_name: payload.hostName,
      seed: payload.seed,
      buy_in: payload.buyIn,
      timeout_secs: payload.timeoutSecs,
    }),
  })
}

export async function joinSession(payload: {
  sessionId: number
  seat: 1 | 2
  playerName?: string
}): Promise<JoinSessionResponse> {
  return request(`/api/session/${payload.sessionId}/join`, {
    method: 'POST',
    body: JSON.stringify({
      seat: payload.seat,
      player_name: payload.playerName,
    }),
  })
}

export async function getSession(payload: {
  sessionId: number
  seat: 1 | 2
  seatToken: string
}): Promise<SessionView> {
  const token = encodeURIComponent(payload.seatToken)
  return request(`/api/session/${payload.sessionId}?seat=${payload.seat}&token=${token}`)
}

export async function submitAction(payload: {
  sessionId: number
  seatToken: string
  action: 'check_call' | 'raise' | 'fold'
  amount?: number
}): Promise<SessionView> {
  return request(`/api/session/${payload.sessionId}/action`, {
    method: 'POST',
    body: JSON.stringify({
      token: payload.seatToken,
      action: payload.action,
      amount: payload.amount,
    }),
  })
}

export async function claimTimeout(payload: {
  sessionId: number
  seatToken: string
}): Promise<SessionView> {
  return request(`/api/session/${payload.sessionId}/timeout`, {
    method: 'POST',
    body: JSON.stringify({ token: payload.seatToken }),
  })
}
