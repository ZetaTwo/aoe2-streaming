import { setActivePinia, createPinia } from 'pinia'
import { describe, it, expect, beforeEach, vi } from 'vitest'
import { useStandingsStore } from '../standings'

const okResponse = (body: unknown) =>
  ({ ok: true, status: 200, json: () => Promise.resolve(body) }) as Response

const champions = {
  name: 'Champions',
  groups: [
    {
      name: 'Group A',
      players: [{ rank: 1, name: 'TheViper', setsWon: 2, setsLost: 0, mapsWon: 4, mapsLost: 1 }],
    },
  ],
}

describe('Standings Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.unstubAllEnvs()
  })

  it('fetches every bracket of a tournament when no bracket is given', async () => {
    const store = useStandingsStore()
    global.fetch = vi.fn<typeof fetch>().mockResolvedValue(okResponse({ brackets: [champions] }))

    await store.fetchStandings('tcc2', null)

    expect(global.fetch).toHaveBeenCalledWith('/api/tournaments/tcc2')
    expect(store.isLoading).toBe(false)
    expect(store.error).toBe(null)
    expect(store.brackets).toHaveLength(1)
    expect(store.brackets[0]!.groups[0]!.players[0]!.name).toBe('TheViper')
  })

  it('fetches a single bracket, URL-encoding its name', async () => {
    const store = useStandingsStore()
    global.fetch = vi
      .fn<typeof fetch>()
      .mockResolvedValue(okResponse({ ...champions, name: 'Light Cavs' }))

    await store.fetchStandings('tcc3', 'Light Cavs')

    expect(global.fetch).toHaveBeenCalledWith('/api/tournaments/tcc3/brackets/Light%20Cavs')
    expect(store.brackets.map((b) => b.name)).toEqual(['Light Cavs'])
  })

  it('surfaces 404 as a not-found error', async () => {
    const store = useStandingsStore()
    global.fetch = vi
      .fn<typeof fetch>()
      .mockResolvedValue({ ok: false, status: 404, statusText: 'Not Found' } as Response)

    await store.fetchStandings('tcc3', 'Nope')

    expect(store.error).toBe('Bracket not found: tcc3 / Nope')
    expect(store.brackets).toEqual([])
  })

  it('surfaces other failures with the status', async () => {
    const store = useStandingsStore()
    global.fetch = vi
      .fn<typeof fetch>()
      .mockResolvedValue({ ok: false, status: 502, statusText: 'Bad Gateway' } as Response)

    await store.fetchStandings('tcc3', null)

    expect(store.error).toBe('Request failed: 502 Bad Gateway')
  })

  it('serves fixture data in mock mode without fetching', async () => {
    vi.stubEnv('VITE_USE_MOCK_DATA', 'true')
    const store = useStandingsStore()
    global.fetch = vi.fn<typeof fetch>()

    await store.fetchStandings('anything', 'Militia')

    expect(global.fetch).not.toHaveBeenCalled()
    expect(store.brackets.map((b) => b.name)).toEqual(['Militia'])
  })
})
