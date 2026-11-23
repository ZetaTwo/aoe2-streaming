import { setActivePinia, createPinia } from 'pinia'
import { describe, it, expect, beforeEach, vi } from 'vitest'
import { useTournamentsStore } from '../tournaments'

const list = {
  tournaments: [{ slug: 'royal-tcc', name: 'Royal TCC', brackets: ['Emperor', 'King'] }],
}

describe('Tournaments Store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.unstubAllEnvs()
  })

  it('fetches the list once and finds tournaments by slug', async () => {
    const store = useTournamentsStore()
    global.fetch = vi.fn<typeof fetch>().mockResolvedValue({
      ok: true,
      status: 200,
      json: () => Promise.resolve(list),
    } as Response)

    await store.fetchTournaments()
    await store.fetchTournaments()

    expect(global.fetch).toHaveBeenCalledTimes(1)
    expect(global.fetch).toHaveBeenCalledWith('/api/tournaments')
    expect(store.find('royal-tcc')?.brackets).toEqual(['Emperor', 'King'])
    expect(store.find('nope')).toBeUndefined()
  })

  it('retries after a failure', async () => {
    const store = useTournamentsStore()
    global.fetch = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce({ ok: false, status: 500, statusText: 'Oops' } as Response)
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve(list),
      } as Response)

    await store.fetchTournaments()
    expect(store.error).toBe('Request failed: 500 Oops')

    await store.fetchTournaments()
    expect(store.error).toBe(null)
    expect(store.tournaments).toHaveLength(1)
  })
})
