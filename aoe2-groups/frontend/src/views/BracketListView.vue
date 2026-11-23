<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { RouterLink, useRouter, type RouteLocationRaw } from 'vue-router'
import { useTournamentsStore } from '@/stores/tournaments'

const props = defineProps<{ tournament: string }>()

const store = useTournamentsStore()
const router = useRouter()
onMounted(() => store.fetchTournaments())

const tournament = computed(() => store.find(props.tournament))

const overlayLink = (bracket: string | null): RouteLocationRaw =>
  bracket
    ? { name: 'overlay', params: { tournament: props.tournament, bracket } }
    : { name: 'overlay-all', params: { tournament: props.tournament } }

// The absolute URL to paste into OBS/XSplit.
const overlayUrl = (bracket: string | null) =>
  new URL(router.resolve(overlayLink(bracket)).href, window.location.origin).href

const copied = ref<string | null>(null)
const copyUrl = async (bracket: string | null) => {
  await navigator.clipboard.writeText(overlayUrl(bracket))
  copied.value = bracket ?? ''
}
</script>

<template>
  <main class="index-page">
    <RouterLink :to="{ name: 'tournaments' }" class="index-back">&larr; All tournaments</RouterLink>
    <div v-if="store.isLoading" class="loading-message">Loading tournaments...</div>
    <div v-else-if="store.error" class="error">{{ store.error }}</div>
    <div v-else-if="!tournament" class="error">Tournament not found: {{ props.tournament }}</div>
    <template v-else>
      <h1>{{ tournament.name }}</h1>
      <p class="index-hint">
        Open a bracket to preview its overlay, or copy its URL into a Browser Source.
      </p>
      <ul class="index-list">
        <li v-for="bracket in tournament.brackets" :key="bracket" class="index-item">
          <RouterLink :to="overlayLink(bracket)">{{ bracket }}</RouterLink>
          <button type="button" class="index-copy" @click="copyUrl(bracket)">
            {{ copied === bracket ? 'Copied' : 'Copy URL' }}
          </button>
        </li>
        <li class="index-item index-item-all">
          <RouterLink :to="overlayLink(null)">All brackets</RouterLink>
          <button type="button" class="index-copy" @click="copyUrl(null)">
            {{ copied === '' ? 'Copied' : 'Copy URL' }}
          </button>
        </li>
      </ul>
    </template>
  </main>
</template>
