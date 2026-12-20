import DefaultTheme from 'vitepress/theme'
import AndroidBenchTable from './components/AndroidBenchTable.vue'
import EngineRecommendation from './components/EngineRecommendation.vue'
import LandingData from './components/LandingData.vue'
import './styles/landing.css'

// Bilingual site: English is the root locale, 简体中文 lives under /zh/.
// The default theme carries nav / sidebar / UI labels; we only add the
// components that render committed structured data at build time (no runtime
// dependency on any external repository):
//   - AndroidBenchTable: the filterable per-cell benchmark table,
//   - LandingData: the home page's stat strip, capability matrix, engine
//     coverage, route table and device readings — every number in it comes
//     from the committed snapshot or from the repository source.
export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('AndroidBenchTable', AndroidBenchTable)
    app.component('EngineRecommendation', EngineRecommendation)
    app.component('LandingData', LandingData)
  },
}
