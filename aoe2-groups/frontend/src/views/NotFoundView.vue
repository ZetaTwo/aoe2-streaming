<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>

<template>
  <main class="index-page">
    <h1>Page not found</h1>
    <RouterLink :to="{ name: 'tournaments' }" class="index-back">&larr; All tournaments</RouterLink>
  </main>
</template>
