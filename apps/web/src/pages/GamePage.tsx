import { ArrowLeft, Copy, ShieldCheck, UserPlus, Wifi } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router-dom'
import { claimTimeout, getDemoRooms, getSession, joinSession, startSession, submitAction } from '../lib/api'
import { ProofPanel } from '../components/ProofPanel'
import { JoinTableModal } from '../components/JoinTableModal'
import { PokerTable } from '../components/PokerTable'
import { SessionView } from '../types'

interface SeatAuth {
  seat: 1 | 2
  seatToken: string
  playerName: string
}

function authStorageKey(sessionId: number): string {
  return `zeroholdem.auth.${sessionId}`
}

function loadSeatAuth(sessionId: number): SeatAuth | null {
  const raw = window.localStorage.getItem(authStorageKey(sessionId))
  if (!raw) return null
  try {
    const parsed = JSON.parse(raw) as SeatAuth
    if ((parsed.seat === 1 || parsed.seat === 2) && typeof parsed.seatToken === 'string' && parsed.seatToken.length > 0) {
      return parsed
    }
  } catch {
    return null
  }
  return null
}

function saveSeatAuth(sessionId: number, auth: SeatAuth): void {
  window.localStorage.setItem(authStorageKey(sessionId), JSON.stringify(auth))
}

export function GamePage() {
  const { id } = useParams<{ id: string }>()
  const navigate = useNavigate()

  const [session, setSession] = useState<SessionView | null>(null)
  const [auth, setAuth] = useState<SeatAuth | null>(null)
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [showJoinModal, setShowJoinModal] = useState(false)
  const [joinMode, setJoinMode] = useState<'create' | 'join'>('join')
  const [availableSeats, setAvailableSeats] = useState<number[]>([1, 2])
  const [nowTs, setNowTs] = useState(() => Math.floor(Date.now() / 1000))
  const [copyState, setCopyState] = useState('')

  const numericId = useMemo(() => {
    if (!id) return null
    const parsed = Number(id)
    return Number.isFinite(parsed) ? parsed : null
  }, [id])

  useEffect(() => {
    const timer = window.setInterval(() => {
      setNowTs(Math.floor(Date.now() / 1000))
    }, 1000)
    return () => window.clearInterval(timer)
  }, [])

  const refreshSession = async (sessionId: number, credentials: SeatAuth, skipLoading = false) => {
    if (!skipLoading) setLoading(true)

    try {
      const latest = await getSession({
        sessionId,
        seat: credentials.seat,
        seatToken: credentials.seatToken,
      })
      setSession(latest)
      setError('')
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to load session')
    } finally {
      if (!skipLoading) setLoading(false)
    }
  }

  const openJoinModalForExistingRoom = async (sessionId: number) => {
    setJoinMode('join')
    setShowJoinModal(true)

    try {
      const rooms = await getDemoRooms()
      const room = rooms.find((candidate) => Number(candidate.id) === sessionId)
      if (room?.availableSeats?.length) {
        setAvailableSeats(room.availableSeats)
      } else {
        setAvailableSeats([1, 2])
      }
    } catch {
      setAvailableSeats([1, 2])
    }
  }

  useEffect(() => {
    let cancelled = false

    const bootstrap = async () => {
      if (id === 'new') {
        if (cancelled) return
        setJoinMode('create')
        setAvailableSeats([1, 2])
        setShowJoinModal(true)
        setLoading(false)
        return
      }

      if (!numericId) {
        navigate('/')
        return
      }

      const existingAuth = loadSeatAuth(numericId)
      if (existingAuth) {
        if (cancelled) return
        setAuth(existingAuth)
        await refreshSession(numericId, existingAuth)
      } else {
        if (cancelled) return
        setLoading(false)
        await openJoinModalForExistingRoom(numericId)
      }
    }

    void bootstrap()

    return () => {
      cancelled = true
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, numericId])

  useEffect(() => {
    if (!session || !auth) {
      return
    }

    const poll = window.setInterval(() => {
      void refreshSession(session.sessionId, auth, true)
    }, 2000)

    return () => window.clearInterval(poll)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session?.sessionId, auth?.seatToken])

  const handleJoinOrCreate = async (payload: { seat: 1 | 2; buyIn: number; playerName: string }) => {
    setBusy(true)
    setError('')

    try {
      if (joinMode === 'create') {
        const created = await startSession({
          hostSeat: payload.seat,
          hostName: payload.playerName,
          buyIn: payload.buyIn,
        })

        const credentials: SeatAuth = {
          seat: created.seat as 1 | 2,
          seatToken: created.seatToken,
          playerName: payload.playerName,
        }

        saveSeatAuth(created.sessionId, credentials)
        setAuth(credentials)
        setSession(created.session)
        setShowJoinModal(false)
        navigate(`/room/${created.sessionId}`, { replace: true })
        return
      }

      if (!numericId) {
        throw new Error('Invalid room id')
      }

      const joined = await joinSession({
        sessionId: numericId,
        seat: payload.seat,
        playerName: payload.playerName,
      })

      const credentials: SeatAuth = {
        seat: joined.seat as 1 | 2,
        seatToken: joined.seatToken,
        playerName: payload.playerName,
      }

      saveSeatAuth(joined.sessionId, credentials)
      setAuth(credentials)
      setSession(joined.session)
      setShowJoinModal(false)
      navigate(`/room/${joined.sessionId}`, { replace: true })
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to join room')
    } finally {
      setBusy(false)
      setLoading(false)
    }
  }

  const handleAction = async (action: 'check_call' | 'raise' | 'fold', amount?: number) => {
    if (!session || !auth) return

    setBusy(true)
    setError('')
    try {
      const next = await submitAction({
        sessionId: session.sessionId,
        seatToken: auth.seatToken,
        action,
        amount,
      })
      setSession(next)
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Action rejected')
    } finally {
      setBusy(false)
    }
  }

  const handleTimeout = async () => {
    if (!session || !auth) return

    setBusy(true)
    setError('')
    try {
      const next = await claimTimeout({
        sessionId: session.sessionId,
        seatToken: auth.seatToken,
      })
      setSession(next)
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Timeout claim rejected')
    } finally {
      setBusy(false)
    }
  }

  const handleCopyInvite = async () => {
    if (!session) return
    const url = `${window.location.origin}/room/${session.sessionId}`
    try {
      await navigator.clipboard.writeText(url)
      setCopyState('Invite URL copied')
      window.setTimeout(() => setCopyState(''), 1800)
    } catch {
      setCopyState('Copy failed')
      window.setTimeout(() => setCopyState(''), 1800)
    }
  }

  const secondsLeft = session ? Math.max(0, session.deadlineTs - nowTs) : 0

  if (loading && !session && id !== 'new') {
    return (
      <div className="min-h-screen flex items-center justify-center">
        <div className="flex flex-col items-center gap-4 animate-fade-in">
          <div className="w-16 h-16 rounded-2xl flex items-center justify-center animate-float glass-gold">
            <ShieldCheck className="w-8 h-8 gold-text" />
          </div>
          <div className="text-xl text-gray-400">Loading table...</div>
        </div>
      </div>
    )
  }

  return (
    <div className="min-h-screen">
      <div
        className="fixed top-0 left-0 right-0 z-40"
        style={{
          background: 'linear-gradient(180deg, hsl(240 15% 6% / 0.98) 0%, hsl(240 15% 6% / 0.9) 100%)',
          backdropFilter: 'blur(12px)',
          borderBottom: '1px solid hsl(32 94% 44% / 0.15)',
        }}
      >
        <div className="container mx-auto px-6 py-3 flex items-center justify-between">
          <div className="flex items-center gap-5">
            <Link to="/" className="flex items-center gap-2 px-3 py-2 rounded-lg text-gray-400 hover:text-gray-200 hover:bg-gray-800/50 transition-all duration-200">
              <ArrowLeft className="w-4 h-4" />
              <span className="text-sm font-medium">Lobby</span>
            </Link>

            <div className="w-px h-8 bg-gray-800" />

            <div>
              <h1 className="text-lg font-display gold-text-gradient">ZeroHoldem Room</h1>
              <div className="flex items-center gap-2 text-sm text-gray-500">
                <ShieldCheck className="w-3.5 h-3.5" />
                <span>
                  {session
                    ? `Session #${session.sessionId} • ${session.handStatus} • You are Seat ${auth?.seat ?? '?'}`
                    : 'Join a room'}
                </span>
              </div>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <button onClick={handleCopyInvite} className="btn-luxury btn-velvet py-2 px-4 flex items-center gap-2" disabled={!session}>
              <Copy className="w-4 h-4" />
              Invite Link
            </button>
            <div
              className="flex items-center gap-2 px-3 py-1.5 rounded-full text-xs font-medium"
              style={{
                background: 'linear-gradient(135deg, hsl(145 70% 35% / 0.2) 0%, hsl(145 70% 25% / 0.1) 100%)',
                border: '1px solid hsl(145 70% 40% / 0.3)',
                color: 'hsl(145 70% 55%)',
              }}
            >
              <Wifi className="w-3.5 h-3.5" />
              <span>Live</span>
            </div>
          </div>
        </div>
      </div>

      {error ? (
        <div className="fixed top-20 left-1/2 transform -translate-x-1/2 z-50 px-4 py-2 rounded-xl bg-red-900/45 border border-red-500/40 text-red-200 text-sm">
          {error}
        </div>
      ) : null}

      {copyState ? (
        <div className="fixed top-20 right-6 z-50 px-4 py-2 rounded-xl bg-emerald-900/45 border border-emerald-500/40 text-emerald-200 text-sm">
          {copyState}
        </div>
      ) : null}

      <div className="pt-16">
        {session ? (
          <>
            {!session.status.includes('in_progress') ? (
              <div className="fixed left-1/2 top-24 -translate-x-1/2 z-50 px-4 py-2 rounded-xl bg-amber-900/45 border border-amber-500/40 text-amber-200 text-sm flex items-center gap-2">
                <UserPlus className="w-4 h-4" />
                Waiting for second player to join. Share the invite URL.
              </div>
            ) : null}

            <PokerTable
              session={session}
              viewerSeat={auth?.seat ?? 1}
              secondsLeft={secondsLeft}
              busy={busy}
              onAction={handleAction}
              onClaimTimeout={handleTimeout}
            />

            <ProofPanel
              checkpoints={session.checkpoints}
              transcript={session.transcript}
              verificationRate={session.verificationRate}
              transcriptRoot={session.transcriptRoot}
              relayRoot={session.relayRoot}
              transcriptChainValid={session.transcriptChainValid}
            />
          </>
        ) : (
          <div className="h-[calc(100vh-86px)] flex items-center justify-center">
            <button
              className="btn-luxury btn-gold"
              onClick={() => {
                if (id === 'new') {
                  setJoinMode('create')
                  setAvailableSeats([1, 2])
                } else {
                  setJoinMode('join')
                }
                setShowJoinModal(true)
              }}
            >
              {id === 'new' ? 'Create New Room' : 'Join Room'}
            </button>
          </div>
        )}
      </div>

      <JoinTableModal
        open={showJoinModal}
        mode={joinMode}
        availableSeats={availableSeats}
        defaultSeat={(availableSeats[0] as 1 | 2) ?? 1}
        busy={busy}
        onClose={() => {
          setShowJoinModal(false)
          if (id === 'new') {
            navigate('/')
          }
        }}
        onSubmit={(payload) => {
          void handleJoinOrCreate(payload)
        }}
      />
    </div>
  )
}
