import { createRouter, createWebHistory, type RouterHistory, type RouteRecordRaw } from 'vue-router'
import TournamentListView from '@/views/TournamentListView.vue'
import BracketListView from '@/views/BracketListView.vue'
import OverlayView from '@/views/OverlayView.vue'
import NotFoundView from '@/views/NotFoundView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', name: 'tournaments', component: TournamentListView },
  { path: '/:tournament', name: 'tournament', component: BracketListView, props: true },
  // Static segment, so it outranks /:tournament/:bracket. The backend rejects
  // brackets named "all" for this reason.
  {
    path: '/:tournament/all',
    name: 'overlay-all',
    component: OverlayView,
    props: (route) => ({ tournament: route.params.tournament, bracket: null }),
  },
  { path: '/:tournament/:bracket', name: 'overlay', component: OverlayView, props: true },
  { path: '/:pathMatch(.*)*', name: 'not-found', component: NotFoundView },
]

export const createAppRouter = (history: RouterHistory = createWebHistory()) =>
  createRouter({ history, routes })
