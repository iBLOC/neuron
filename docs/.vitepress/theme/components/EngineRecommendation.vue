<script setup>
/**
 * **最优引擎推荐**表 —— 由推荐 artifact 渲染（**页面上没有一个手写的数字**）。
 *
 * 数据源：`docs/benchmarks/data/recommendations/recommendations.json`
 * （schema `neuron.engine-recommendation/1`，由 shadow 侧的 bench 产出并提交）。
 * 构建期读取 ⇒ ⇒ 文档构建**不依赖 shadow 仓在场**。
 *
 * ⚠️ **不许假绿**：artifact 里没有条目时，这一块**如实说「还没有读数」**，
 * 不给一张空表，也不给一行编出来的推荐。
 */
import { computed } from 'vue'
import { loadRecommendation, renderRecommendationTable } from '../data/recommendation'

const props = defineProps({
  locale: { type: String, default: 'en' },
})

const ZH = props.locale === 'zh'

const artifact = loadRecommendation()
const entries = computed(() => (artifact && artifact.entries) || [])
const html = computed(() => renderRecommendationTable(artifact))
</script>

<template>
  <div class="engine-recommendation">
    <p v-if="!artifact || entries.length === 0" class="empty">
      {{
        ZH
          ? '还没有推荐条目 —— 推荐 artifact 里一条也没有（没有真读数 ⇒ 不给推荐）。'
          : 'No recommendation entries yet — the artifact carries none (no real readings ⇒ no recommendation).'
      }}
    </p>
    <template v-else>
      <p class="meta">
        {{
          ZH
            ? `schema ${artifact.schema} ｜ 生成于 ${artifact.generated_at} ｜ 事实源：${artifact.source_table?.schema ?? '—'} ｜ 共 ${entries.length} 条`
            : `schema ${artifact.schema} ｜ generated ${artifact.generated_at} ｜ source table ${artifact.source_table?.schema ?? '—'} ｜ ${entries.length} entries`
        }}
      </p>
      <!-- eslint-disable-next-line vue/no-v-html — 由本仓的数据渲染器生成，表格结构固定 -->
      <div class="table" v-html="html"></div>
      <p class="note">
        {{
          ZH
            ? '每一档都带版本戳（引擎／模型／平台／构建指纹）⇒ ⇒ 版本更新后能识别「这条推荐已过期、需重测」。完整条目（含落选候选的读数与版本戳）见 docs/benchmarks/data/recommendations/recommendations.json。'
            : 'Every entry carries a version stamp (engine / model / platform / build fingerprint) ⇒ ⇒ a version bump is detectable as "stale, needs re-measure". The full entries (including the losing candidates\' readings and the stamps) are in docs/benchmarks/data/recommendations/recommendations.json.'
        }}
      </p>
    </template>
  </div>
</template>

<style scoped>
.engine-recommendation {
  margin: 1rem 0;
}
.engine-recommendation .meta,
.engine-recommendation .note {
  font-size: 0.85rem;
  opacity: 0.75;
}
.engine-recommendation .empty {
  padding: 0.75rem 1rem;
  border: 1px dashed var(--vp-c-divider);
  border-radius: 8px;
  font-size: 0.9rem;
}
.engine-recommendation :deep(table) {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.9rem;
}
.engine-recommendation :deep(th),
.engine-recommendation :deep(td) {
  border: 1px solid var(--vp-c-divider);
  padding: 0.35rem 0.6rem;
  text-align: left;
}
</style>
