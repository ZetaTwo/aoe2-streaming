import { ref } from 'vue'
import { defineStore } from 'pinia'
import { mockBrackets } from '@/mocks/standings'
import { errorMessage, getJson, useMockData } from './api'

export interface PlayerStanding {
  rank: number
  name: string
  setsWon: number
  setsLost: number
  mapsWon: number
  mapsLost: number
}

export interface GroupStanding {
  name: string
  players: PlayerStanding[]
}

export interface BracketStanding {
  name: string
  groups: GroupStanding[]
}

interface TournamentResponse {
  brackets: BracketStanding[]
}

export const useStandingsStore = defineStore('standings', () => {
  const brackets = ref<BracketStanding[]>([])
  const isLoading = ref(false)
  const error = ref<string | null>(null)

  /** Loads one bracket, or every bracket of the tournament when `bracket` is null. */
  const fetchStandings = async (tournament: string, bracket: string | null) => {
    isLoading.value = true
    error.value = null
    brackets.value = []
    const notFound = bracket
      ? `Bracket not found: ${tournament} / ${bracket}`
      : `Tournament not found: ${tournament}`
    try {
      if (useMockData()) {
        // Any tournament slug works in mock mode; the bracket must exist.
        const found = bracket ? mockBrackets.filter((b) => b.name === bracket) : mockBrackets
        if (found.length === 0) throw new Error(notFound)
        brackets.value = found
        return
      }

      const t = encodeURIComponent(tournament)
      if (bracket) {
        const path = `/tournaments/${t}/brackets/${encodeURIComponent(bracket)}`
        brackets.value = [await getJson<BracketStanding>(path, notFound)]
      } else {
        const data = await getJson<TournamentResponse>(`/tournaments/${t}`, notFound)
        brackets.value = data.brackets ?? []
      }
    } catch (err: unknown) {
      error.value = errorMessage(err)
    } finally {
      isLoading.value = false
    }
  }

  return { brackets, isLoading, error, fetchStandings }
})
