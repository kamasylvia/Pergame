<template>
  <div class="overview-tables">
    <NodeDirectoryTree :container-id="props.containerId" />
    <section>
      <div class="section-header">
        <h2><Icon name="recent" /> {{ t('dashboard.sections.recentActivity') }}</h2>
      </div>
      <NodeActivityTimeline v-if="recent.length" :docs="recent" :get-time="viewedTime" />
      <span v-else class="dataview-empty">{{ loading ? t('common.status.loading') : t('dataview.empty') }}</span>
    </section>
  </div>
</template>

<script setup lang="ts">
// Folder/workspace overview: the interactive directory tree plus the
// recent-activity timeline (the same component Home uses, grouped here by
// view time instead of modification time).
import { recentSource, runDqlQuery, onlyViewed } from '~/helpers/dataview-render';
import type { Node } from '~/stores';

const props = defineProps<{ containerId: string }>();

const config = useRuntimeConfig();
const { t } = useI18nT();

const recent = ref<Node[]>([]);
const loading = ref(true);

// `viewed_timestamp` is merged into DQL result rows at query time, so it is
// not part of the Node type.
function viewedTime(row: Node): number {
  return (row as unknown as Record<string, number | undefined>).viewed_timestamp ?? 0;
}

onMounted(async () => {
  const apiBase = (config.public.baseApi as string) || '';
  try {
    const result = await runDqlQuery(apiBase, recentSource(props.containerId));
    recent.value = onlyViewed(result.rows);
  } catch {
    // Failed queries render as their empty state; a broken query must not
    // break the whole container page.
  }
  loading.value = false;
});
</script>

<style scoped lang="scss">
.overview-tables {
  display: flex;
  flex-direction: column;
  gap: 24px;
}

.section-header {
  margin-bottom: 8px;

  h2 {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 16px;
    font-weight: 600;
  }
}
</style>
