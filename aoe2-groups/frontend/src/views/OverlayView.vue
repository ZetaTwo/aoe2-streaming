<script setup lang="ts">
import { watch } from 'vue'
import { useStandingsStore } from '@/stores/standings'
import BracketStanding from '@/components/BracketStanding.vue'

const props = defineProps<{ tournament: string; bracket: string | null }>()

const standingsStore = useStandingsStore()
watch(
  () => [props.tournament, props.bracket] as const,
  ([tournament, bracket]) => standingsStore.fetchStandings(tournament, bracket),
  { immediate: true },
)
</script>

<template>
  <main class="app-main">
    <div v-if="standingsStore.isLoading" class="loading-message">Loading standings...</div>
    <div v-else-if="standingsStore.error" class="error">{{ standingsStore.error }}</div>
    <div v-else class="brackets-container">
      <BracketStanding
        v-for="bracket in standingsStore.brackets"
        :key="bracket.name"
        :bracket="bracket"
      />
    </div>
  </main>
</template>

<style scoped>
main {
  font-family: system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif;
  font-size: 1.2rem;
  font-weight: bold;
  color: #e0e0e0;
}
</style>
