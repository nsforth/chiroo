<template>
  <div class="flex flex-col gap-2 rounded-lg bg-default/50 p-4 ring ring-default">
    <div
      v-if="$slots.header"
      class="flex items-center justify-between gap-2"
    >
      <slot name="header" />
    </div>
    <slot />
  </div>
</template>