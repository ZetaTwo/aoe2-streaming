// Same origin as the page: the Ingress routes /api to the backend (and the
// Vite dev server proxies it, see vite.config.ts).
const API_BASE = '/api'

export const useMockData = () => import.meta.env.VITE_USE_MOCK_DATA === 'true'

export async function getJson<T>(path: string, notFoundMessage: string): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`)
  if (response.status === 404) {
    throw new Error(notFoundMessage)
  }
  if (!response.ok) {
    throw new Error(`Request failed: ${response.status} ${response.statusText}`)
  }
  return (await response.json()) as T
}

export const errorMessage = (err: unknown) =>
  err instanceof Error ? err.message : 'An unknown error occurred'
