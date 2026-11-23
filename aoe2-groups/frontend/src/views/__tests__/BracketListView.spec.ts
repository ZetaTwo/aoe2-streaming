import { describe, it, expect, beforeEach, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import BracketListView from '../BracketListView.vue'
import { createAppRouter } from '@/router'
import { useTournamentsStore } from '@/stores/tournaments'

describe('BracketListView', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  const mountFor = async (tournament: string) => {
    const store = useTournamentsStore()
    store.fetchTournaments = vi.fn<typeof store.fetchTournaments>().mockResolvedValue(undefined)
    store.tournaments = [{ slug: 'tcc3', name: 'TCC 3', brackets: ['Monks', 'Light Cavs'] }]
    const router = createAppRouter(createMemoryHistory())
    await router.push(`/${tournament}`)
    const wrapper = mount(BracketListView, {
      props: { tournament },
      global: { plugins: [router] },
    })
    await flushPromises()
    return wrapper
  }

  it('links each bracket and the all-brackets overlay', async () => {
    const wrapper = await mountFor('tcc3')
    expect(wrapper.find('h1').text()).toBe('TCC 3')
    const hrefs = wrapper.findAll('.index-item a').map((a) => a.attributes('href'))
    expect(hrefs).toEqual(['/tcc3/Monks', '/tcc3/Light%20Cavs', '/tcc3/all'])
  })

  it('copies the absolute overlay URL', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue()
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const wrapper = await mountFor('tcc3')

    await wrapper.findAll('.index-copy')[1]!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith(`${window.location.origin}/tcc3/Light%20Cavs`)
    expect(wrapper.findAll('.index-copy')[1]!.text()).toBe('Copied')
    vi.unstubAllGlobals()
  })

  it('reports an unknown tournament', async () => {
    const wrapper = await mountFor('nope')
    expect(wrapper.find('.error').text()).toContain('Tournament not found: nope')
  })
})
