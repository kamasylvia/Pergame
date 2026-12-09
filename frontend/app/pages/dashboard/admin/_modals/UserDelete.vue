<template>
  <div class="modal">
    <h3>{{ t('admin.users.deleteTitle') }}</h3>
    <p>{{ t('admin.users.deleteConfirm', { n: users.length }) }}</p>
    <ul class="user-list">
      <li v-for="u in users" :key="u.id">{{ u.username }}</li>
    </ul>
    <label v-if="factor === 'totp'" class="field">
      {{ t('admin.rebuild.totpCode') }}
      <input v-model="totpCode" type="text" inputmode="numeric" autocomplete="one-time-code" />
    </label>
    <label v-else-if="factor === 'password'" class="field">
      {{ t('admin.rebuild.confirm') }}
      <input v-model="password" type="password" autocomplete="current-password" />
    </label>
    <p v-else-if="factorLoaded" class="warning">{{ t('admin.rebuild.noFactor') }}</p>
    <div class="footer">
      <AppButton type="secondary" @click="emit('close')">{{ t('common.actions.cancel') }}</AppButton>
      <AppButton type="danger" :disabled="busy || !canConfirm" @click="remove">{{ t('common.actions.confirm') }}</AppButton>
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
const factor = ref<'totp' | 'password' | 'none'>('none');
const factorLoaded = ref(false);
const totpCode = ref('');
const password = ref('');

const canConfirm = computed(() => {
  if (factor.value === 'totp') return totpCode.value.trim().length > 0;
  if (factor.value === 'password') return password.value.length > 0;
  return false;
});

onMounted(async () => {
  const response = await makeRequest<{ mfa_enabled?: boolean, has_password?: boolean }>('admin/config', 'GET').catch(() => null);
  if (response?.status === 'success') {
    factor.value = response.result?.mfa_enabled
      ? 'totp'
      : response.result?.has_password
        ? 'password'
        : 'none';
  }
  factorLoaded.value = true;
});

async function remove() {
  busy.value = true;
  const proof = factor.value === 'totp'
    ? { totp_code: totpCode.value.trim() }
    : { password: password.value };
  let failed = 0;
  for (const u of props.users) {
    try {
      await adminStore.deleteUser(u.id, proof);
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

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 8px;
}

.warning {
  color: var(--text-error, #a11);
}
</style>
