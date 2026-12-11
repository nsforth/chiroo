// vite.static.config.ts
import { writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { defineConfig, type Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import vueRouter from 'vue-router/vite'
import vueLayouts from 'vite-plugin-vue-layouts-next'
import ui from '@nuxt/ui/vite'

// Frontend build version. CI sets VITE_APP_VERSION (e.g. the git SHA); without
// it the build timestamp is used. The same value is embedded in the bundle as
// __APP_VERSION__ and emitted as version.json next to the static files, so the
// two can never drift apart. A running tab polls version.json to detect a
// newer deployment and reloads (see src/composables/useVersionCheck.ts).
const appVersion = process.env.VITE_APP_VERSION || new Date().toISOString()

function appVersionPlugin(): Plugin {
  let outDir = 'dist/static'
  return {
    name: 'chiroo-app-version',
    config() {
      return {
        define: {
          __APP_VERSION__: JSON.stringify(appVersion)
        }
      }
    },
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir)
    },
    closeBundle() {
      writeFileSync(resolve(outDir, 'version.json'), JSON.stringify({ version: appVersion }))
    }
  }
}

export default defineConfig({
  plugins: [
    vueRouter({ dts: 'src/route-map.d.ts' }),
    vueLayouts(),
    vue(),
    ui({ prose: true, ui: { colors: { primary: 'blue', neutral: 'zinc' } } }),
    appVersionPlugin()
  ],
  build: {
    outDir: 'dist/static'
  },
  preview: {
    port: 5173
  },
  server: {
    proxy: {
      '/api': {
        target: 'http://localhost:3000',
        changeOrigin: true,
        secure: false,
      },
      '/docs': {
        target: 'http://localhost:9090',
        changeOrigin: true,
        secure: false,
      },
    }
  }
})
