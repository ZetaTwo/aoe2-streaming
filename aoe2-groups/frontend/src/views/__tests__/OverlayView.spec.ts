import { describe, it, expect, beforeEach, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import OverlayView from '../OverlayView.vue'
import { useStandingsStore } from '@/stores/standings'

describe('OverlayView', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  const mountWith = (bracket: string | null) => {
    const store = useStandingsStore()
    store.fetchStandings = vi.fn<typeof store.fetchStandings>().mockResolvedValue(undefined)
    const wrapper = mount(OverlayView, { props: { tournament: 'tcc2', bracket } })
    return { store, wrapper }
  }

  it('fetches the bracket from its props', () => {
    const { store } = mountWith('Monks')
    expect(store.fetchStandings).toHaveBeenCalledWith('tcc2', 'Monks')
  })

  it('fetches every bracket for the all-brackets route', () => {
    const { store } = mountWith(null)
    expect(store.fetchStandings).toHaveBeenCalledWith('tcc2', null)
  })

  it('refetches when the route changes', async () => {
    const { store, wrapper } = mountWith('Monks')
    await wrapper.setProps({ bracket: 'Knights' })
    expect(store.fetchStandings).toHaveBeenLastCalledWith('tcc2', 'Knights')
  })

  it('shows loading, error and brackets', async () => {
    const { store, wrapper } = mountWith('Monks')

    store.isLoading = true
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.loading-message').exists()).toBe(true)

    store.isLoading = false
    store.error = 'Bracket not found: tcc2 / Monks'
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.error').text()).toContain('Bracket not found')

    store.error = null
    store.brackets = [{ name: 'Monks', groups: [] }]
    await wrapper.vm.$nextTick()
    expect(wrapper.findAll('.bracket-title').map((t) => t.text())).toEqual(['Monks Bracket'])
  })
})
