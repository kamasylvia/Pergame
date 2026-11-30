<template>
  <section class="directory-tree">
    <div class="tree-header">
      <AppCheck v-if="renderedIds.size" :model-value="allSelected" class="select-all" :title="t('nodes.directory.selected', { count: selection.size })" @change="toggleAll" />
      <h2><span class="dir-title">{{ t('nodes.directory.title') }}</span><span v-if="docTotal >= 0" class="doc-total">{{ t('nodes.directory.total', { count: docTotal }) }}</span></h2>
      <div class="header-actions">
        <AppButton v-if="selection.size" type="secondary" small @click="bulkCopy">{{ t('nodes.directory.copyTo') }}</AppButton>
        <AppButton v-if="selection.size" type="secondary" small @click="bulkClone">{{ t('common.actions.cloneTo') }}</AppButton>
        <AppButton v-if="selection.size" type="secondary" small @click="bulkMove">{{ t('common.actions.moveTo') }}</AppButton>
        <AppButton v-if="selection.size" type="danger" small @click="deleteSelected">
          {{ t('nodes.directory.deleteSelected') }} ({{ selection.size }})
        </AppButton>
        <AppButton type="secondary" small :disabled="refreshing" @click="refresh">{{ t('nodes.directory.refresh') }}</AppButton>
        <AppSelect v-model="sortId" :items="sortOptions" size="170px" />
        <AppBtnIcon icon="settings" :tooltip="t('nodes.directory.settings')" @click="openSettings" />
      </div>
    </div>
    <div v-if="loading && !children.length" class="tree-loading">{{ t('common.status.loading') }}</div>
    <template v-else-if="children.length">
      <div v-if="showCreated || showUpdated" class="cols-header">
      <span v-if="showCreated">{{ t('nodes.directory.createdAt') }}</span>
      <span v-if="showUpdated">{{ t('nodes.directory.modifiedAt') }}</span>
      </div>
      <ul class="tree-roots">
      <NodeDirectoryTreeRow v-for="child in children" :key="child.id" :node="child" :depth="0" :sort="sort">
        <template #leading="{ node }">
          <AppCheck :model-value="selection.has(node.id)" @change="toggle(node.id)" @click.stop />
        </template>
        <template #below="{ node, depth }">
          <div v-if="showRefs && visibleOutgoing(node).length" class="refs-line" :style="{ paddingLeft: `${depth * 18 + 30}px` }">
            <Icon name="link" display="xsm" class="refs-icon" />
            <span class="refs-label">{{ t('nodes.directory.references') }}</span>
            <a v-for="ref in visibleOutgoing(node)" :key="ref.id" href="#" @click.prevent="openRef(ref)">{{ ref.name }}</a>
            <button v-if="hiddenOutgoing(node) > 0" class="refs-more" @click="outFull.add(node.id)">+{{ hiddenOutgoing(node) }}</button>
          </div>
          <div v-if="showRefs && visibleIncoming(node).length" class="refs-line refs-incoming" :style="{ paddingLeft: `${depth * 18 + 30}px` }">
            <Icon name="link" display="xsm" class="refs-icon" />
            <span class="refs-label">{{ t('nodes.directory.referencedBy') }}</span>
            <a v-for="ref in visibleIncoming(node)" :key="ref.id" href="#" @click.prevent="openRef(ref)">{{ ref.name }}</a>
            <button v-if="hiddenIncoming(node) > 0" class="refs-more" @click="inFull.add(node.id)">+{{ hiddenIncoming(node) }}</button>
          </div>
        </template>
        <template v-for="(_, name) in $slots" :key="name" #[name]="slotProps">
          <slot :name="name" v-bind="slotProps" />
        </template>
      </NodeDirectoryTreeRow>
      <li v-if="!complete" class="load-more-row">
        <AppButton type="link" :disabled="loading" @click="loadMore">
          {{ loading ? t('common.status.loading') : t('nodes.directory.loadMore') }}
        </AppButton>
      </li>
    </ul>
    </template>
    <span v-else class="dataview-empty">{{ t('nodes.container.noDocuments') }}</span>
  </section>
</template>

<script setup lang="ts">
import NodeDeleteModal from '~/components/Node/Modals/Delete.vue';
import NodeCloneModal from '~/components/Node/Modals/CloneTo.vue';
import DirectorySettingsModal from '~/components/Node/Modals/DirectorySettings.vue';
import { TREE_SORT, useDirectoryLevel, type DirectorySort } from '~/composables/useDirectoryLevel';
import { resolveNodeLink } from '~/helpers/node';
import type { Node, NodeRefs, RefNode } from '~/stores';

const props = defineProps<{ containerId: string }>();

const nodesStore = useNodesStore();
const preferences = usePreferencesStore();
const modals = useModal();
const router = useRouter();
const { t } = useI18nT();

const showRefs = preferences.get('directoryShowRefs');
const showCreated = preferences.get('directoryShowCreated');
const showUpdated = preferences.get('directoryShowUpdated');

const openSettings = () => {
  modals.add(new Modal(shallowRef(DirectorySettingsModal), { size: 'small' }));
};

// Auto-expand seeding (plugin parity: depth limit + 48-node budget).
// Rows consume the budget on mount; changing the auto-expand prefs
// re-seeds (turning it off collapses everything).
const seed = ref(0);
const autoBudget = reactive({ remaining: 48 });
provide('directorySeed', seed);
provide('directoryAutoBudget', autoBudget);
const autoExpandPref = preferences.get('directoryAutoExpand');
const expandedDepthPref = preferences.get('directoryExpandedDepth');
watch([autoExpandPref, expandedDepthPref], () => {
  autoBudget.remaining = 48;
  seed.value++;
});

type SortId = 'tree' | 'name-asc' | 'name-desc' | 'created-asc' | 'created-desc' | 'modified-asc' | 'modified-desc';

const sortId = ref<SortId>('tree');

const sortOptions = computed(() => [
  { id: 'tree', label: t('nodes.directory.treeOrder') },
  { id: 'name-asc', label: `${t('common.labels.name')} ↑` },
  { id: 'name-desc', label: `${t('common.labels.name')} ↓` },
  { id: 'created-desc', label: `${t('components.filter.created')} ↓` },
  { id: 'created-asc', label: `${t('components.filter.created')} ↑` },
  { id: 'modified-desc', label: `${t('components.filter.modified')} ↓` },
  { id: 'modified-asc', label: `${t('components.filter.modified')} ↑` },
]);

const sort = computed<DirectorySort>(() => {
  if (sortId.value === 'tree') return TREE_SORT;
  const [key, dir] = sortId.value.split('-') as [DirectorySort['key'], DirectorySort['dir']];
  return { key, dir };
});

const { children, complete, loading, ensure, loadMore } = useDirectoryLevel(
  () => props.containerId,
  sort,
);

// Multi-select (plugin parity): rows register while rendered; select-all
// covers rendered rows only, never unloaded pages. Checking cascades down
// to rendered descendants; unchecking cascades down and clears ancestors.
const selection = ref<Set<string>>(new Set());
const renderedIds = ref<Set<string>>(new Set());
const allSelected = computed(() => renderedIds.value.size > 0 && selection.value.size >= renderedIds.value.size);

const renderedChildrenOf = (id: string): string[] =>
  nodesStore.nodes.getChildrenIds(id).filter(cid => renderedIds.value.has(cid));

const toggle = (id: string) => {
  const next = new Set(selection.value);
  const node = nodesStore.getById(id);
  if (next.has(id)) {
    next.delete(id);
    for (const d of nodesStore.getDescendantIds(id)) if (renderedIds.value.has(d)) next.delete(d);
    let cur = node?.parent_id ? nodesStore.getById(node.parent_id) : undefined;
    while (cur) {
      next.delete(cur.id);
      cur = cur.parent_id ? nodesStore.getById(cur.parent_id) : undefined;
    }
  } else {
    next.add(id);
    for (const d of nodesStore.getDescendantIds(id)) if (renderedIds.value.has(d)) next.add(d);
    let cur = node?.parent_id ? nodesStore.getById(node.parent_id) : undefined;
    while (cur && renderedIds.value.has(cur.id)) {
      const sibs = renderedChildrenOf(cur.id);
      if (sibs.length && sibs.every(s => next.has(s))) next.add(cur.id);
      else break;
      cur = cur.parent_id ? nodesStore.getById(cur.parent_id) : undefined;
    }
  }
  selection.value = next;
};

const toggleAll = () => {
  selection.value = allSelected.value ? new Set() : new Set(renderedIds.value);
};

/** Drop selected nodes covered by a selected ancestor (best-effort on partial data). */
const topmostSelection = (): Node[] => {
  const set = selection.value;
  return [...set]
    .map(id => nodesStore.getById(id))
    .filter((n): n is Node => !!n)
    .filter(n => {
      let cur = n.parent_id ? nodesStore.getById(n.parent_id) : undefined;
      while (cur) {
        if (set.has(cur.id)) return false;
        cur = cur.parent_id ? nodesStore.getById(cur.parent_id) : undefined;
      }
      return true;
    });
};

const pruneSelection = () => {
  selection.value = new Set([...selection.value].filter(id => nodesStore.getById(id)));
  void reloadTotal();
};

const deleteSelected = () => {
  const nodes = topmostSelection();
  if (!nodes.length) return;
  modals.add(
    new Modal(shallowRef(NodeDeleteModal), {
      props: { nodes },
      size: 'small',
      onClose: pruneSelection,
    }),
  );
};

const bulkClone = () => {
  const nodes = topmostSelection();
  if (!nodes.length) return;
  modals.add(new Modal(shallowRef(NodeCloneModal), { props: { nodes }, size: 'small', onClose: trimSelection }));
};

const bulkMove = () => {
  const nodes = topmostSelection();
  if (!nodes.length) return;
  modals.add(new Modal(shallowRef(NodeCloneModal), { props: { nodes, mode: 'move' }, size: 'small', onClose: trimSelection }));
};

/** After clone/move, keep only ids still rendered here (moved-away rows drop out). */
const trimSelection = () => {
  selection.value = new Set([...selection.value].filter(id => renderedIds.value.has(id)));
};

const bulkCopy = () => {
  const nodes = topmostSelection();
  if (!nodes.length) return;
  modals.add(new Modal(shallowRef(NodeCloneModal), { props: { nodes, mode: 'copy' }, size: 'small', onClose: trimSelection }));
};

provide('directoryRegister', (id: string) => {
  renderedIds.value.add(id);
});
provide('directoryUnregister', (id: string) => {
  renderedIds.value.delete(id);
});
provide('directoryResetSort', () => {
  sortId.value = 'tree';
});

// Inline references (plugin parity): one batch per newly rendered set,
// cached per container. Outgoing targets already below the row as
// children are omitted (best-effort on partial data).
const refsCache = ref<Record<string, NodeRefs>>({});
const outFull = ref<Set<string>>(new Set());
const inFull = ref<Set<string>>(new Set());
let refsReq = 0;

const fetchRefsFor = async (ids: string[]): Promise<void> => {
  const missing = ids.filter(id => !refsCache.value[id]).slice(0, 100);
  if (!missing.length) return;
  const req = ++refsReq;
  const batch = await nodesStore.fetchRefs(missing).catch(() => ({} as Record<string, NodeRefs>));
  if (req !== refsReq) return;
  refsCache.value = { ...refsCache.value, ...batch };
};

watch(
  () => [...renderedIds.value],
  ids => {
    void fetchRefsFor(ids);
  },
);

// Manual refresh: reload every held directory page plus this tree's refs.
// Selection, expansion and temp sort are preserved.
const refreshing = ref(false);
const refresh = async (): Promise<void> => {
  if (refreshing.value) return;
  refreshing.value = true;
  try {
    refsCache.value = {};
    await nodesStore.refreshLoadedDirs();
    await fetchRefsFor([...renderedIds.value]);
    await reloadTotal();
  } finally {
    refreshing.value = false;
  }
};

const outgoingOf = (node: Node): RefNode[] => {
  const all = refsCache.value[node.id]?.outgoing ?? [];
  return all.filter(r => r.id !== node.id && !nodesStore.isDescendant(node, r.id));
};

const incomingOf = (node: Node): RefNode[] => refsCache.value[node.id]?.incoming ?? [];

const visibleOutgoing = (node: Node): RefNode[] => {
  const list = outgoingOf(node);
  return outFull.value.has(node.id) ? list : list.slice(0, 2);
};

const hiddenOutgoing = (node: Node): number =>
  outFull.value.has(node.id) ? 0 : Math.max(0, outgoingOf(node).length - 2);

const visibleIncoming = (node: Node): RefNode[] => {
  const list = incomingOf(node);
  return inFull.value.has(node.id) ? list : list.slice(0, 2);
};

const hiddenIncoming = (node: Node): number =>
  inFull.value.has(node.id) ? 0 : Math.max(0, incomingOf(node).length - 2);

const openRef = (ref: RefNode) => router.push(resolveNodeLink(ref as unknown as Node));

const docTotal = ref(-1);

const reloadTotal = async (): Promise<void> => {
  const stats = await nodesStore.fetchStats(props.containerId).catch(() => null);
  if (stats) docTotal.value = stats.documents;
};

watch(
  () => props.containerId,
  () => {
    // Temporary sorting resets when the container changes (plugin parity).
    sortId.value = 'tree';
    selection.value = new Set();
    refsCache.value = {};
    outFull.value = new Set();
    inFull.value = new Set();
    docTotal.value = -1;
    autoBudget.remaining = 48;
    seed.value++;
    ensure();
    void reloadTotal();
  },
  { immediate: true },
);
</script>

<style scoped lang="scss">
.directory-tree {
  .tree-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
    padding-bottom: 6px;
    padding-left: 4px;
    border-bottom: 1px solid var(--border);

    .select-all {
      margin: 0;
    }

    h2 {
      display: flex;
      flex: 1;
      align-items: center;
      gap: 8px;
      margin: 0;
      padding-bottom: 0;
      border-bottom: none;
      font-size: 16px;
      font-weight: 600;
      line-height: 20px;
    }
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  // Labels for the row time columns (created/modified). Each label is the
  // same fixed width as its .row-time cell (12ch, tabular nums, right
  // aligned), so both column edges line up exactly; the cluster's right
  // padding mirrors .row-main's trailing pin button (~19px) + gap + padding.
  .cols-header {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding: 0 29px 2px 0;
    font-size: 0.78rem;
    color: var(--text-tertiary, var(--text-secondary));

    span {
      min-width: 12ch;
      text-align: right;
      font-variant-numeric: tabular-nums;
    }
  }

  .refs-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 1px 4px 3px 30px;
    font-size: 0.78rem;
    color: var(--text-secondary);

    a {
      color: var(--primary);
      text-decoration: none;

      &:hover {
        text-decoration: underline;
      }
    }
  }

  .refs-icon {
    flex-shrink: 0;
  }

  .refs-label {
    flex-shrink: 0;
  }

  .refs-more {
    border: none;
    background: transparent;
    color: var(--primary);
    cursor: pointer;
    font-size: 0.78rem;
    padding: 0;
  }

  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }

  .doc-total {
    margin-left: 8px;
    font-size: 0.8rem;
    font-weight: 400;
    color: var(--text-secondary);
  }

  .tree-header .doc-total {
    margin-left: 0;
  }

  .tree-roots {
    margin: 0;
    padding: 0;
  }

  .tree-loading {
    color: var(--text-secondary);
    font-size: 0.85rem;
  }

  .load-more-row {
    list-style: none;
  }
}
</style>
