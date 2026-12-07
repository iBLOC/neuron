import DefaultTheme from 'vitepress/theme'
import AndroidBenchTable from './components/AndroidBenchTable.vue'

// Bilingual site: English is the root locale, 简体中文 lives under /zh/.
// The default theme carries nav / sidebar / UI labels; we only add one
// component so the benchmark pages can render a filterable table from the
// committed structured snapshot at **build time** (no runtime dependency on
// any external repository).
export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('AndroidBenchTable', AndroidBenchTable)
  },
}
