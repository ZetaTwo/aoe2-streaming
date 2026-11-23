<script setup lang="ts">
import { onMounted } from 'vue'
import { RouterLink } from 'vue-router'
import { useTournamentsStore } from '@/stores/tournaments'

const store = useTournamentsStore()
onMounted(() => store.fetchTournaments())
</script>

<template>
  <main class="index-page">
    <h1>AoE2 tournament groups</h1>
    <p class="index-hint">
      Pick a tournament, then a bracket, and add that bracket's page as a Browser Source.
    </p>
    <div v-if="store.isLoading" class="loading-message">Loading tournaments...</div>
    <div v-else-if="store.error" class="error">{{ store.error }}</div>
    <ul v-else class="index-list">
      <li v-for="t in store.tournaments" :key="t.slug" class="index-item">
        <RouterLink :to="{ name: 'tournament', params: { tournament: t.slug } }">
          {{ t.name }}
        </RouterLink>
      </li>
    </ul>
  </main>
</template>
