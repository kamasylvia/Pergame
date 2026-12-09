<template>
  <div class="modal">
    <h3>{{ t('cdn.imgbed.transferTitle') }}</h3>
    <p>{{ t('cdn.imgbed.transferHint', { name: props.nodeName }) }}</p>
    <label class="imgbed-check">
      <input v-model="image" type="checkbox" />
      {{ t('cdn.imgbed.images') }}
    </label>
    <label class="imgbed-check">
      <input v-model="video" type="checkbox" />
      {{ t('cdn.imgbed.videos') }}
    </label>
    <p v-if="result" class="imgbed-result">{{ result }}</p>
    <div class="footer">
      <AppButton type="secondary" @click="emit('close')">{{ t('common.actions.cancel') }}</AppButton>
      <AppButton type="secondary" :disabled="busy || (!image && !video)" @click="run('migrate')">
        {{ busy ? t('cdn.imgbed.running') : t('cdn.imgbed.migrate') }}
      </AppButton>
      <AppButton type="primary" :disabled="busy || (!image && !video)" @click="run('import')">
        {{ busy ? t('cdn.imgbed.running') : t('cdn.imgbed.import') }}
      </AppButton>
    </div>
  </div>
</template>

<script setup lang="ts">
// Single-document image-host transfer (Monolith #186, document scope).
// Reuses the CDN panel's migrate/import endpoints with node_id set.
const props = defineProps<{ nodeId: string; nodeName: string }>();
const emit = defineEmits(['close']);

const { t } = useI18nT();
const notifications = useNotifications();

const image = ref(true);
const video = ref(false);
const busy = ref(false);
const result = ref('');

async function run(kind: 'migrate' | 'import') {
  const types = [image.value && 'image', video.value && 'video'].filter(Boolean) as string[];
  busy.value = true;
  result.value = '';
  try {
    const response = await makeRequest<{ migrated?: number; imported?: number; documents?: number; failed?: unknown[] }>(
      `resources/imgbed/${kind}`,
      'POST',
      { types, node_id: props.nodeId },
    );
    const data = response.result;
    if (response.status === 'success' && data) {
      const failed = data.failed?.length ?? 0;
      result.value =
        kind === 'migrate'
          ? t('cdn.imgbed.migrated', { n: data.migrated ?? 0, failed })
          : t('cdn.imgbed.imported', { n: data.imported ?? 0, docs: data.documents ?? 0, failed });
    } else {
      notifications.add({ type: 'error', title: t('cdn.imgbed.failed'), message: response.message });
    }
  } finally {
    busy.value = false;
  }
}
</script>

<style scoped lang="scss">
.imgbed-check {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-right: 16px;
  cursor: pointer;
}

.imgbed-result {
  margin-top: 8px;
  color: var(--text-secondary);
}
</style>
