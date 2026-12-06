<template>
  <div class="rebuild-page page-card">
    <header class="rebuild-header">
      <div>
        <h1>{{ t('admin.rebuild.title') }}</h1>
        <p>{{ t('admin.rebuild.description') }}</p>
      </div>
    </header>

    <p class="danger">{{ t('admin.rebuild.danger') }}</p>

    <section class="rebuild-card">
      <h2>{{ t('admin.rebuild.targetTitle') }}</h2>
      <p class="hint">{{ t('admin.rebuild.targetHint') }}</p>
      <p class="instance">
        <span>{{ t('admin.rebuild.instanceId') }}</span>
        <code>{{ instanceId || '…' }}</code>
      </p>

      <fieldset>
        <legend>{{ t('admin.rebuild.scopes') }}</legend>
        <label><input v-model="scopes.notes" type="checkbox"> {{ t('admin.rebuild.scopeNotes') }}</label>
        <label><input v-model="scopes.attachments" type="checkbox"> {{ t('admin.rebuild.scopeAttachments') }}</label>
        <label><input v-model="scopes.teams" type="checkbox"> {{ t('admin.rebuild.scopeTeams') }}</label>
        <label><input v-model="scopes.users" type="checkbox"> {{ t('admin.rebuild.scopeUsers') }}</label>
        <label><input v-model="scopes.admins" type="checkbox"> {{ t('admin.rebuild.scopeAdmins') }}</label>
      </fieldset>
      <p class="hint">{{ t('admin.rebuild.contentPackHint') }}</p>

      <label class="field">
        {{ t('admin.rebuild.ttl') }}
        <select v-model.number="ttlSeconds">
          <option :value="300">5 min</option>
          <option :value="900">15 min</option>
          <option :value="3600">1 h</option>
          <option :value="21600">6 h</option>
          <option :value="86400">24 h</option>
        </select>
      </label>

      <label v-if="factor === 'totp'" class="field">
        {{ t('admin.rebuild.totpCode') }}
        <input v-model="totpCode" type="text" inputmode="numeric" autocomplete="one-time-code">
      </label>
      <label v-else-if="factor === 'password'" class="field">
        {{ t('admin.rebuild.confirm') }}
        <input v-model="password" type="password" autocomplete="current-password">
      </label>
      <p v-else class="warning">{{ t('admin.rebuild.noFactor') }}</p>

      <AppButton type="primary" :disabled="generating || !instanceId || !canConfirm" @click="generate">
        {{ generating ? t('common.status.loading') : t('admin.rebuild.generate') }}
      </AppButton>

      <div v-if="token" class="token-box">
        <p>{{ t('admin.rebuild.tokenHint') }}</p>
        <code>{{ token }}</code>
      </div>
    </section>

    <section class="rebuild-card">
      <h2>{{ t('admin.rebuild.sourceTitle') }}</h2>
      <p class="hint">{{ t('admin.rebuild.sourceHint') }}</p>

      <label class="field">
        {{ t('admin.rebuild.targetUrl') }}
        <input v-model="targetUrl" type="url" placeholder="https://target.example">
      </label>
      <label class="field">
        {{ t('admin.rebuild.token') }}
        <input v-model="pushToken" type="text" autocomplete="off">
      </label>
      <label class="check-line">
        <input v-model="pushIncludeContent" type="checkbox">
        {{ t('admin.rebuild.includeContent') }}
      </label>

      <AppButton type="primary" :disabled="pushing || !targetUrl || !pushToken" @click="push">
        {{ pushing ? t('common.status.loading') : t('admin.rebuild.push') }}
      </AppButton>

      <p v-if="result" class="result">{{ result }}</p>
    </section>
  </div>
</template>

<script setup lang="ts">
const { t } = useI18nT();
const notifications = useNotifications();

const instanceId = ref('');
const generating = ref(false);
const token = ref('');
const factor = ref<'totp' | 'password' | 'none'>('none');
const totpCode = ref('');
const password = ref('');

const canConfirm = computed(() => {
  if (factor.value === 'totp') return totpCode.value.trim().length > 0;
  if (factor.value === 'password') return password.value.length > 0;
  return false;
});
const ttlSeconds = ref(900);
const scopes = reactive({ notes: false, attachments: false, teams: false, users: false, admins: false });

const targetUrl = ref('');
const pushToken = ref('');
const pushIncludeContent = ref(true);
const pushing = ref(false);
const result = ref('');

onMounted(async () => {
  const response = await makeRequest<{
    instance_id?: string;
    mfa_enabled?: boolean;
    has_password?: boolean;
  }>('admin/config', 'GET').catch(() => null);
  if (response?.status === 'success') {
    instanceId.value = response.result?.instance_id ?? '';
    factor.value = response.result?.mfa_enabled
      ? 'totp'
      : response.result?.has_password
        ? 'password'
        : 'none';
  }
});

async function generate() {
  generating.value = true;
  try {
    const response = await makeRequest<{ token: string }>('admin/rebuild/tokens', 'POST', {
      scopes,
      ttl_seconds: ttlSeconds.value,
      totp_code: factor.value === 'totp' ? totpCode.value.trim() : '',
      password: factor.value === 'password' ? password.value : '',
    });
    if (response.status === 'success') {
      token.value = response.result?.token ?? '';
      notifications.add({ title: t('admin.rebuild.generated'), type: 'success' });
    } else {
      notifications.add({ title: t('common.status.error'), message: response.message, type: 'error' });
    }
  } finally {
    generating.value = false;
  }
}

async function push() {
  pushing.value = true;
  result.value = '';
  try {
    const response = await makeRequest('admin/rebuild/push', 'POST', {
      target_url: targetUrl.value,
      token: pushToken.value,
      include_content: pushIncludeContent.value,
    });
    result.value = response.status === 'success'
      ? JSON.stringify(response.result, null, 2)
      : (response.message ?? t('common.status.error'));
    notifications.add({ title: t('admin.rebuild.pushed'), type: response.status === 'success' ? 'success' : 'error' });
  } finally {
    pushing.value = false;
  }
}
</script>

<style scoped lang="scss">
.rebuild-page {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  max-width: 48rem;
}

.warning {
  color: var(--text-error, #a11);
  font-size: 0.9em;
}

.danger {
  padding: 0.75rem 1rem;
  border-radius: 8px;
  background: var(--background-error, #fdecec);
  color: var(--text-error, #a11);
}

.rebuild-card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding: 1rem;
  border: 1px solid var(--border);
  border-radius: 8px;
}

.hint { color: var(--text-secondary); font-size: 0.9em; }
.instance { display: flex; gap: 0.5rem; align-items: center; }
.field { display: flex; flex-direction: column; gap: 0.25rem; }
.check-line { display: flex; gap: 0.5rem; align-items: center; }
fieldset { display: flex; flex-direction: column; gap: 0.35rem; border: 0; padding: 0; }
legend { font-weight: 600; margin-bottom: 0.35rem; }
.token-box { display: flex; flex-direction: column; gap: 0.5rem; padding: 0.75rem; background: var(--background-secondary); border-radius: 6px; }
.token-box code, .instance code { word-break: break-all; }
.result { white-space: pre-wrap; font-family: monospace; font-size: 0.85em; }
</style>
