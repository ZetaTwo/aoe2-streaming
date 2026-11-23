import { ref } from 'vue'
import { defineStore } from 'pinia'
import { mockTournaments } from '@/mocks/standings'
import { errorMessage, getJson, useMockData } from './api'

export interface TournamentSummary {
  slug: string
  name: string
  brackets: string[]
}

interface TournamentListResponse {
  tournaments: TournamentSummary[]
}

export const useTournamentsStore = defineStore('tournaments', () => {
  const tournaments = ref<TournamentSummary[]>([])
  const isLoading = ref(false)
  const error = ref<string | null>(null)
  let loaded = false

  /** Fetches the list once; later calls (e.g. navigating back) reuse it. */
  const fetchTournaments = async () => {
    if (loaded || isLoading.value) return
    isLoading.value = true
    error.value = null
    try {
      tournaments.value = useMockData()
        ? mockTournaments
        : (await getJson<TournamentListResponse>('/tournaments', 'Tournament list not found'))
            .tournaments
      loaded = true
    } catch (err: unknown) {
      error.value = errorMessage(err)
    } finally {
      isLoading.value = false
    }
  }

  const find = (slug: string) => tournaments.value.find((t) => t.slug === slug)

  return { tournaments, isLoading, error, fetchTournaments, find }
})
