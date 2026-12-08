<script setup lang="ts">
defineProps<{
  items: Array<{ color: string, label: string }>
}>()
</script>

<template>
  <div class="flex items-center gap-3 text-xs text-muted">
    <span
      v-for="item in items"
      :key="item.label"
      class="flex items-center gap-1"
    >
      <span
        class="size-2 rounded-full"
        :style="{ background: item.color }"
      />{{ item.label }}
    </span>
  </div>
</template>