<template>
  <div class="modal">
    <h3>{{ t('admin.users.deleteTitle') }}</h3>
    <p>{{ t('admin.users.deleteConfirm', { n: users.length }) }}</p>
    <ul class="user-list">
      <li v-for="u in users" :key="u.id">{{ u.username }}</li>
    </ul>
    <div class="footer">
      <AppButton type="secondary" @click="emit('close')">{{ t('common.actions.cancel') }}</AppButton>
      <AppButton type="danger" :disabled="busy" @click="remove">{{ t('common.actions.confirm') }}</AppButton>
    </div>
  </div>
</template>

<script setup lang="ts">
import { useAdminStore } from '~/stores/admin.store';
import type { User } from '~/stores';

const props = defineProps<{ users: User[] }>();
const emit = defineEmits(['close', 'deleted']);

const adminStore = useAdminStore();
const { t } = useI18nT();
const notifications = useNotifications();

const busy = ref(false);

async function remove() {
  busy.value = true;
  let failed = 0;
  for (const u of props.users) {
    try {
      await adminStore.deleteUser(u.id);
    } catch (e) {
      failed += 1;
      notifications.add({ type: 'error', title: u.username, message: String(e) });
    }
  }
  busy.value = false;
  notifications.add({
    type: failed ? 'error' : 'success',
    title: t('admin.users.deleteDone', { n: props.users.length - failed, failed }),
  });
  emit('deleted');
  emit('close');
}
</script>

<style scoped lang="scss">
.user-list {
  max-height: 160px;
  margin: 8px 0;
  padding-left: 20px;
  color: var(--text-secondary);
  overflow-y: auto;
}
</style>
