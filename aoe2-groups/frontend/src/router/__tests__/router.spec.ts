import { describe, it, expect } from 'vitest'
import { createMemoryHistory } from 'vue-router'
import { createAppRouter } from '..'

const router = createAppRouter(createMemoryHistory())

describe('routes', () => {
  it.each([
    ['/', 'tournaments', {}],
    ['/royal-tcc', 'tournament', { tournament: 'royal-tcc' }],
    ['/royal-tcc/all', 'overlay-all', { tournament: 'royal-tcc' }],
    ['/royal-tcc/Emperor', 'overlay', { tournament: 'royal-tcc', bracket: 'Emperor' }],
    ['/tcc3/Light%20Cavs', 'overlay', { tournament: 'tcc3', bracket: 'Light Cavs' }],
  ])('%s resolves to %s', (path, name, params) => {
    const route = router.resolve(path)
    expect(route.name).toBe(name)
    expect(route.params).toEqual(params)
  })

  it('sends deeper paths to not-found', () => {
    expect(router.resolve('/a/b/c').name).toBe('not-found')
  })

  it('builds overlay URLs with encoded bracket names', () => {
    const href = router.resolve({
      name: 'overlay',
      params: { tournament: 'tcc3', bracket: 'Light Cavs' },
    }).href
    expect(href).toBe('/tcc3/Light%20Cavs')
  })
})
