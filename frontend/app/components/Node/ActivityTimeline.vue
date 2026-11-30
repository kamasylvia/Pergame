<template>
  <div class="activity-timeline">
    <div v-for="(group, date) in activityByDate" :key="date" class="activity-group">
      <div class="activity-date">{{ date }}</div>
      <div class="activity-items">
        <NuxtLink v-for="item in group" :key="item.id" :to="resolveNodeLink(item)" class="activity-item">
          <Icon
            :name="resolveIcon(item)"
            display="md"
            :class="['activity-icon', getAppAccent(item.color || (getCategory(item.parent_id)?.color as number), true)]"
          />
          <div class="activity-content">
            <span class="activity-name">{{ item.name }}</span>
            <span class="activity-time">{{ formatTime(timeOf(item)) }}</span>
          </div>
        </NuxtLink>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
// Day-grouped activity timeline shared by Home and the folder/workspace
// overview. Grouping/display time defaults to the modification time; callers
// with view history (overview) pass their own accessor.
import { resolveIcon, resolveNodeLink } from '~/helpers/node';
import type { Node } from '~/stores';

const props = withDefaults(
  defineProps<{
    docs: Node[];
    getTime?: (doc: Node) => number;
  }>(),
  {
    getTime: (doc: Node) => doc.updated_timestamp,
  },
);

const nodesStore = useNodesStore();
const { formatTime, shortDateLabel } = useDateFormatters();
const { getAppAccent } = useAppColors();

const getCategory = (id?: string) => nodesStore.getById(id || '');
const timeOf = (doc: Node) => props.getTime(doc);

const activityByDate = computed(() => {
  const groups: Record<string, Node[]> = {};
  props.docs.forEach(doc => {
    const date = shortDateLabel(timeOf(doc));
    if (!groups[date]) groups[date] = [];
    groups[date].push(doc);
  });
  return groups;
});
</script>

<style scoped lang="scss">
.activity-timeline {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
}

.activity-group {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.activity-date {
  font-size: 0.85rem;
  font-weight: 600;
  color: var(--text-secondary);
  text-transform: capitalize;
}

.activity-items {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding-left: 1rem;
  border-left: 2px solid var(--border);
}

.activity-item {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.5rem;
  border-radius: var(--radius-md);
  color: var(--text-body);
  text-decoration: none;
  transition: background $transition-fast;

  &:hover {
    background: var(--surface-raised);
  }
}

.activity-icon {
  padding: 0.3rem;
  border-radius: var(--radius-xs);
}

.activity-content {
  display: flex;
  flex: 1;
  justify-content: space-between;
  align-items: center;
}

.activity-name {
  font-weight: 500;
}

.activity-time {
  font-size: 0.8rem;
  color: var(--text-secondary);
}
</style>
