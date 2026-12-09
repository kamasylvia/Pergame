<template>
  <div class="page-card">
    <Teleport to="#navbar-title"><Icon name="cdn" /> {{ props.title || t('cdn.meta.title') }}</Teleport>

    <Teleport to="#navbar-infos">
      <div class="action-row">
        <NodeFilter v-show="!device.isMobile" :nodes="nodes" :total="resourcesTotal" @update:nodes="filteredResources = $event" />
        <ViewSelection v-model="view" />
      </div>
    </Teleport>
    <div class="storage-indicator">
      <div class="storage-info">
        <span class="storage-label">{{ t('cdn.storageUsed') }}</span>
        <span class="storage-values">{{ readableFileSize(quota.used) }} / {{ quota.max === null ? t('cdn.unlimited') : readableFileSize(quota.max) }}</span>
      </div>
      <div v-if="quota.max !== null" class="progress-bar">
        <div
          class="progress-fill"
          :style="{ width: storagePercentage + '%' }"
          :class="{ warning: storagePercentage > 80, danger: storagePercentage > 95 }"
        ></div>
      </div>
      <span v-if="quota.max !== null" class="storage-percentage">{{ storagePercentage.toFixed(1) }}%</span>
    </div>
    <!-- Browser-local attachment cache: file bytes served from this device
         instead of refetching remote S3 on every view. -->
    <div class="orphan-panel">
      <div class="orphan-head">
        <div class="orphan-info">
          <span class="orphan-label">{{ t('cdn.cache.title') }}</span>
          <span class="orphan-desc">
            {{ t('cdn.cache.usage', { used: readableFileSize(attachCache.bytes), count: attachCache.entries }) }}
          </span>
        </div>
        <div class="orphan-actions">
          <label class="cache-limit">
            {{ t('cdn.cache.limitMb') }}
            <input v-model.number="cacheLimitMb" type="number" min="0" step="64" @change="saveCacheLimit" />
          </label>
          <AppButton type="secondary" small :disabled="attachCache.clearing" @click="clearAttachCache">
            {{ t('cdn.cache.clear') }}
          </AppButton>
        </div>
      </div>
    </div>
    <!-- Per-user image host. Instance [Imgbed]/IMGBED_* is the fallback;
         a saved row here overrides it for this account. -->
    <div class="orphan-panel imgbed-config">
      <div class="orphan-head">
        <div class="orphan-info">
          <span class="orphan-label">{{ t('cdn.imgbed.personalTitle') }}</span>
          <span v-if="imgbed.needsResave" class="imgbed-warn">{{ t('cdn.imgbed.needsResave') }}</span>
          <span class="orphan-desc">{{ imgbed.effective ? t('cdn.imgbed.effectivePersonal') : imgbed.instanceFallback ? t('cdn.imgbed.effectiveInstance') : t('cdn.imgbed.effectiveNone') }}</span>
        </div>
        <div class="orphan-actions">
          <label class="imgbed-check">
            <input v-model="imgbed.enabled" type="checkbox" />
            {{ t('cdn.imgbed.enabled') }}
          </label>
          <AppButton type="primary" small :disabled="imgbed.busy || !imgbed.provider" @click="saveImgbed">
            {{ imgbed.busy ? t('cdn.imgbed.running') : t('cdn.imgbed.save') }}
          </AppButton>
          <AppButton type="secondary" small :disabled="imgbed.busy || !imgbed.provider" @click="testImgbed">
            {{ t('cdn.imgbed.test') }}
          </AppButton>
          <AppButton type="secondary" small :disabled="imgbed.busy" @click="resetImgbed">
            {{ t('cdn.imgbed.reset') }}
          </AppButton>
        </div>
      </div>
      <div class="imgbed-form">
        <label class="field">
          <span>{{ t('cdn.imgbed.provider') }}</span>
          <select v-model="imgbed.provider" @change="setProvider(imgbed.provider)">
            <option value="">{{ t('cdn.imgbed.chooseProvider') }}</option>
            <option v-for="provider in imgbed.providers" :key="provider.id" :value="provider.id">{{ provider.name }}</option>
          </select>
        </label>
        <label v-for="field in imgbed.fields" :key="field.key" class="field">
          <span>{{ field.label }}<em v-if="field.required"> *</em></span>
          <select v-if="field.kind === 'select'" v-model="imgbed.config[field.key]">
            <option v-for="choice in field.choices" :key="choice" :value="choice">{{ choice }}</option>
          </select>
          <input
            v-else
            v-model="imgbed.config[field.key]"
            :type="field.kind === 'password' ? 'password' : 'text'"
            :placeholder="field.kind === 'password' && imgbed.configuredSecrets.includes(field.key) ? t('cdn.imgbed.secretKept') : field.default"
          />
        </label>
      </div>
      <p v-if="imgbed.result" class="imgbed-result">{{ imgbed.result }}</p>
    </div>
    <!-- Optional image-host adapter: new media can go there, and existing
         local/external media can be copied over on demand. -->
    <div v-if="imgbed.effective" class="orphan-panel">
      <div class="orphan-head">
        <div class="orphan-info">
          <span class="orphan-label">{{ t('cdn.imgbed.title') }}</span>
          <span class="orphan-desc">{{ imgbed.result || (imgbed.tested ? t('cdn.imgbed.hint') : t('cdn.imgbed.testFirst')) }}</span>
        </div>
        <div class="orphan-actions">
          <label class="imgbed-check">
            <input v-model="imgbed.privateNotes" type="checkbox" @change="saveImgbedPrivate" />
            {{ t('cdn.imgbed.private') }}
          </label>
          <label class="imgbed-check"><input v-model="imgbed.image" type="checkbox" /> {{ t('cdn.imgbed.images') }}</label>
          <label class="imgbed-check"><input v-model="imgbed.video" type="checkbox" /> {{ t('cdn.imgbed.videos') }}</label>
          <AppButton type="secondary" small :disabled="imgbed.busy || !imgbed.tested || (!imgbed.image && !imgbed.video)" @click="transferImgbed('migrate')">
            {{ imgbed.busy ? t('cdn.imgbed.running') : t('cdn.imgbed.migrate') }}
          </AppButton>
          <AppButton type="secondary" small :disabled="imgbed.busy || !imgbed.tested || (!imgbed.image && !imgbed.video)" @click="transferImgbed('import')">
            {{ imgbed.busy ? t('cdn.imgbed.running') : t('cdn.imgbed.import') }}
          </AppButton>
        </div>
      </div>
    </div>
    <!-- Orphan objects: stored bytes no node references (SiYuan's "unused
         assets"). Nothing is deleted until the user asks. -->
    <div class="orphan-panel">
      <div class="orphan-head">
        <div class="orphan-info">
          <span class="orphan-label">{{ t('cdn.orphans.title') }}</span>
          <span class="orphan-desc">
            <template v-if="orphans.scanned">
              {{ orphans.count
                ? t('cdn.orphans.found', { count: orphans.count, size: readableFileSize(orphans.bytes) })
                : t('cdn.orphans.none') }}
            </template>
            <template v-else>{{ t('cdn.orphans.hint') }}</template>
          </span>
        </div>
        <div class="orphan-actions">
          <AppButton type="secondary" small :disabled="orphans.scanning" @click="scanOrphans">
            {{ orphans.scanning ? t('cdn.orphans.scanning') : t('cdn.orphans.scan') }}
          </AppButton>
          <AppButton v-if="orphans.count" type="danger" small :disabled="orphans.purging" @click="purgeOrphans()">
            {{ t('cdn.orphans.deleteAll') }}
          </AppButton>
        </div>
      </div>
      <ul v-if="orphans.count" class="orphan-list">
        <li v-for="item in orphans.items" :key="item.key">
          <span class="orphan-name">{{ item.key }}</span>
          <span class="orphan-size">{{ readableFileSize(item.size) }}</span>
          <span class="orphan-remove" :title="t('cdn.orphans.preview')" @click="previewOrphan(item.key)">
            <Icon name="view" />
          </span>
          <span class="orphan-remove" @click="purgeOrphans([item.key])">
            <Icon name="delete" />
          </span>
        </li>
      </ul>
    </div>
    <!-- Blob dedup migration (admin only): moves legacy per-user objects to
         content-addressed blobs/{sha256}. Idempotent, rerunnable. -->
    <div v-if="userStore.user?.role === 2" class="orphan-panel">
      <div class="orphan-head">
        <div class="orphan-info">
          <span class="orphan-label">{{ t('cdn.dedupe.title') }}</span>
          <span class="orphan-desc">
            <template v-if="migrateResult">{{ t('cdn.dedupe.done', { migrated: migrateResult.migrated, saved: readableFileSize(migrateResult.bytes_saved) }) }}</template>
            <template v-else>{{ t('cdn.dedupe.hint') }}</template>
          </span>
        </div>
        <div class="orphan-actions">
          <AppButton type="secondary" small :disabled="migrating" @click="migrateBlobs">
            {{ migrating ? t('cdn.dedupe.running') : t('cdn.dedupe.run') }}
          </AppButton>
        </div>
      </div>
    </div>
    <AppDrop ref="dropComponent" multiple :max-files="10" @select="selectFiles" />
    <div class="upload-actions">
      <AppButton type="primary" :disabled="!selectedFiles.length" @click="submitFiles">
        {{ selectedFiles.length ? t('cdn.actions.upload.multiple', { n: selectedFiles.length }) : t('cdn.actions.upload.idle') }}
      </AppButton>
      <div v-if="isLoading" class="upload-progress">
        <LoaderSpinner />
        <span>{{ t('cdn.actions.upload.progress', { n: uploadProgress.current, total: uploadProgress.total }) }}</span>
      </div>
    </div>
    <div v-if="fileLinks.length" class="link-section">
      <div class="links-text" v-text="linksText"></div>
      <div class="links-actions">
        <AppButton type="primary" @click="copyLinks">{{ t('common.actions.copy') }} {{ fileLinks.length > 1 ? 'links' : 'link' }}</AppButton>
        <AppButton type="secondary" @click="fileLinks = []">{{ t('common.actions.clear') }}</AppButton>
      </div>
    </div>
    <div v-if="filteredResources.length" class="resources-list">
      <DataTable v-if="view === 'table'" ref="dataTable" :headers="headers" :rows="rows">
        <template #bulk-actions="{ selected }">
          <div class="bulk-actions">
            <span class="selected-count">{{ selected.length }}</span>
            <span class="divider" />
            <AppSelect
              v-model="bulkParentId"
              :items="parentNodes"
              :placeholder="t('common.placeholder.parent')"
              size="240px"
              @update:model-value="parentId => bulkSetParent(selected, parentId)"
            />
            <span @click="bulkDelete(selected)"><Icon name="delete" fill="var(--text-secondary)" class="action-btn" /></span>
          </div>
        </template>
        <template #action="{ cell }">
          <NuxtLink :href="`/dashboard/cdn/${(cell?.data as Node).id}/preview`" style="margin-right: 10px"><Icon name="view" /> </NuxtLink>
          <NuxtLink :to="`/dashboard/cdn/${(cell?.data as Node).id}`"><Icon name="edit" style="margin-right: 10px" /></NuxtLink>
          <span @click="() => deleteResource(cell?.data as Node)"><Icon name="delete" /></span>
        </template>
      </DataTable>
      <div v-else>
        <hr />
        <div class="images-grid">
          <div
            v-for="image in filteredResources"
            :key="image.id"
            class="image-item"
            @click="router.push(`/dashboard/cdn/${image.id}/preview`)"
            @contextmenu="event => openContextMenu(event, image)"
          >
            <img :src="resolvePreviewUrl(image)" crossorigin="use-credentials" :alt="image.name" class="image-preview" />
            <div class="image-info">
              <span class="image-name">{{ image.name }}</span>
              <span class="image-size">{{ readableFileSize(image.size ?? 0) }}</span>
            </div>
          </div>
          <div v-if="!filteredResources.length" class="not-found">
            <p>{{ t('common.search.noResults', { filter: filter }) }}</p>
          </div>
        </div>
      </div>
    </div>
    <NoContent v-else :title="t('cdn.page.empty')"></NoContent>
  </div>
</template>
<script setup lang="ts">
import ResourceContextMenu from '~/components/Node/Action/ResourceContextMenu.vue';
import DeleteNodeModal from '~/components/Node/Modals/Delete.vue';
import OrphanPreviewModal from '~/components/Node/Resource/OrphanPreviewModal.vue';
import { readableFileSize, resolvePreviewUrl } from '~/helpers/resources';
import { assignParent } from '~/helpers/resources-parent';
import { resolveNodeColor } from '~/helpers/node';
import { makeRequest } from '~/stores/_utils';

import type { Field } from '~/components/DataTable.vue';
import type { Node } from '~/stores';
import type { TreeItem } from '~/helpers/TreeBuilder';

const props = defineProps<{
  parentId?: string;
  title?: string;
}>();

const nodesStore = useNodesStore();
const userStore = useUserStore();
const resourcesStore = useResourcesStore();
const preferences = usePreferencesStore();

const router = useRouter();
const { t } = useI18nT();
const { numericDate } = useDateFormatters();
const { resourceURL } = useApi();
const device = useDevice();
const appColors = useAppColors();
const contextMenu = useContextMenu();
const modals = useModal();
const notifications = useNotifications();

const view = ref<'list' | 'table'>('list');
const dataTable = ref<{ selectedRows: Field[] } | null>(null);
const bulkParentId = ref<string | number>('');
const selectedFiles = ref<File[]>([]);
const fileLinks = ref<string[]>([]);
const isLoading = ref(false);
const uploadProgress = ref({ current: 0, total: 0 });
const dropComponent = ref();
const filter = ref('');

const quota = reactive<{ used: number, max: number | null }>({ used: 0, max: null });

const fetchQuota = async () => {
  const response = await makeRequest<{ used_bytes: number, max_file_size: number | null, max_total_size: number | null }>('users/@me/quota', 'GET');
  if (response.status === 'success' && response.result) {
    quota.used = response.result.used_bytes;
    quota.max = response.result.max_total_size;
  }
};

const attachCache = reactive({ entries: 0, bytes: 0, clearing: false });
const cacheLimitMb = ref(512);

const swActive = () => ('serviceWorker' in navigator ? navigator.serviceWorker.controller : null);

const fetchAttachStats = () => {
  const sw = swActive();
  if (!sw) return;
  const channel = new MessageChannel();
  channel.port1.onmessage = (event: MessageEvent) => {
    const payload = (event.data as { payload?: { entries: number, bytes: number } }).payload;
    if (payload) {
      attachCache.entries = payload.entries;
      attachCache.bytes = payload.bytes;
    }
  };
  sw.postMessage({ type: 'ATTACHMENT_CACHE_STATS' }, [channel.port2]);
};

const saveCacheLimit = () => {
  const mb = Math.max(0, Math.floor(cacheLimitMb.value || 0));
  cacheLimitMb.value = mb;
  preferences.set('attachmentCacheMB', mb);
  swActive()?.postMessage({ type: 'SET_ATTACHMENT_CACHE_MB', payload: { cacheMB: mb } });
};

const clearAttachCache = () => {
  const sw = swActive();
  if (!sw) return;
  attachCache.clearing = true;
  const channel = new MessageChannel();
  channel.port1.onmessage = () => {
    attachCache.clearing = false;
    attachCache.entries = 0;
    attachCache.bytes = 0;
  };
  sw.postMessage({ type: 'ATTACHMENT_CACHE_CLEAR' }, [channel.port2]);
};

interface ImgbedField {
  key: string
  label: string
  kind: 'text' | 'password' | 'select'
  required: boolean
  default: string
  choices?: string[]
}

interface ImgbedProvider {
  id: string
  name: string
  fields: ImgbedField[]
}

const imgbed = reactive({
  providers: [] as ImgbedProvider[],
  provider: '',
  enabled: true,
  config: {} as Record<string, string>,
  needsResave: false,
  configuredSecrets: [] as string[],
  fields: [] as ImgbedField[],
  effective: false,
  instanceFallback: false,
  tested: false,
  privateNotes: false,
  image: true,
  video: false,
  busy: false,
  result: '',
});

const setProvider = (id: string) => {
  const provider = imgbed.providers.find(p => p.id === id);
  const config: Record<string, string> = {};
  for (const field of provider?.fields ?? []) config[field.key] = field.default ?? '';
  imgbed.fields = provider?.fields ?? [];
  imgbed.config = config;
  imgbed.configuredSecrets = [];
  imgbed.result = '';
};

const fetchImgbed = async () => {
  const response = await makeRequest<{
    provider: string
    enabled: boolean
    config: Record<string, string>
    configured_secrets: string[]
    private_notes: boolean
    effective: boolean
    instance_fallback: boolean
    needs_resave: boolean
    tested: boolean
    providers: ImgbedProvider[]
  }>('user/imgbed', 'GET');
  if (response.status === 'success' && response.result) {
    const result = response.result;
    imgbed.providers = result.providers;
    imgbed.provider = result.provider;
    imgbed.enabled = result.enabled;
    imgbed.config = result.config ?? {};
    imgbed.configuredSecrets = result.configured_secrets ?? [];
    imgbed.needsResave = result.needs_resave ?? false;
    imgbed.privateNotes = result.private_notes;
    imgbed.effective = result.effective;
    imgbed.instanceFallback = result.instance_fallback;
    imgbed.tested = result.tested ?? false;
    imgbed.fields = imgbed.providers.find(p => p.id === result.provider)?.fields ?? [];
  }
};

const saveImgbed = async () => {
  imgbed.busy = true;
  imgbed.result = '';
  try {
    const response = await makeRequest('user/imgbed', 'PUT', {
      provider: imgbed.provider,
      enabled: imgbed.enabled,
      config: imgbed.config,
    });
    if (response.status === 'success') {
      imgbed.result = t('cdn.imgbed.saved');
      await fetchImgbed();
    } else {
      notifications.add({ type: 'error', title: t('cdn.imgbed.failed'), message: response.message });
    }
  } finally {
    imgbed.busy = false;
  }
};

const testImgbed = async () => {
  imgbed.busy = true;
  imgbed.result = '';
  try {
    const response = await makeRequest<{ url: string, tested: boolean }>('user/imgbed/test', 'POST', {
      provider: imgbed.provider,
      config: imgbed.config,
    });
    if (response.status === 'success' && response.result) {
      imgbed.tested = response.result.tested;
      imgbed.result = t('cdn.imgbed.tested', { url: response.result.url });
    } else {
      imgbed.result = response.message ?? t('cdn.imgbed.failed');
    }
  } finally {
    imgbed.busy = false;
  }
};

const resetImgbed = async () => {
  imgbed.busy = true;
  imgbed.result = '';
  try {
    const response = await makeRequest('user/imgbed', 'DELETE');
    if (response.status === 'success') {
      await fetchImgbed();
      imgbed.result = t('cdn.imgbed.resetDone');
    } else {
      notifications.add({ type: 'error', title: t('cdn.imgbed.failed'), message: response.message });
    }
  } finally {
    imgbed.busy = false;
  }
};

const saveImgbedPrivate = () => preferences.set('imgbedPrivate', imgbed.privateNotes);

const transferImgbed = async (kind: 'migrate' | 'import') => {
  const types = [imgbed.image && 'image', imgbed.video && 'video'].filter(Boolean) as string[];
  if (!types.length) return;
  imgbed.busy = true;
  imgbed.result = '';
  try {
    const response = await makeRequest<{ migrated?: number, imported?: number, documents?: number, failed?: unknown[] }>(
      `resources/imgbed/${kind}`,
      'POST',
      { types },
    );
    if (response.status === 'success' && response.result) {
      const result = response.result;
      const failed = result.failed?.length ?? 0;
      imgbed.result =
        kind === 'migrate'
          ? t('cdn.imgbed.migrated', { n: result.migrated ?? 0, failed })
          : t('cdn.imgbed.imported', { n: result.imported ?? 0, docs: result.documents ?? 0, failed });
      await fetchQuota();
      await nodesStore.refreshLoadedDirs();
      await reloadResources();
    } else {
      notifications.add({ type: 'error', title: t('cdn.imgbed.failed'), message: response.message });
    }
  } finally {
    imgbed.busy = false;
  }
};

const migrating = ref(false);
const migrateResult = ref<{ migrated: number, skipped: number, bytes_saved: number } | null>(null);
const migrateBlobs = async () => {
  migrating.value = true;
  migrateResult.value = null;
  try {
    const response = await makeRequest<{ migrated: number, skipped: number, bytes_saved: number }>('admin/storage/migrate-blobs', 'POST', {});
    if (response.status === 'success' && response.result) {
      migrateResult.value = response.result;
      await fetchQuota();
    } else {
      notifications.add({ type: 'error', title: t('cdn.dedupe.failed'), message: response.message });
    }
  } finally {
    migrating.value = false;
  }
};

const orphans = reactive({ items: [] as { key: string, size: number }[], count: 0, bytes: 0, scanned: false, scanning: false, purging: false });

const scanOrphans = async () => {
  orphans.scanning = true;
  try {
    const response = await makeRequest<{ objects: { key: string, size: number }[], total_bytes: number, count: number }>('resources/orphans', 'GET');
    if (response.status === 'success' && response.result) {
      orphans.items = response.result.objects;
      orphans.count = response.result.count;
      orphans.bytes = response.result.total_bytes;
      orphans.scanned = true;
    } else {
      notifications.add({ type: 'error', title: t('cdn.orphans.scanFailed'), message: response.message });
    }
  } finally {
    orphans.scanning = false;
  }
};

/** `keys` = null deletes every orphan found by the server-side rescan. */
const purgeOrphans = async (keys: string[] | null = null) => {
  orphans.purging = true;
  try {
    const response = await makeRequest<{ deleted: number, bytes: number }>('resources/orphans/purge', 'POST', keys ? { keys } : {});
    if (response.status === 'success' && response.result) {
      notifications.add({
        type: 'success',
        title: t('cdn.orphans.deleted'),
        message: t('cdn.orphans.deletedDetail', { count: response.result.deleted, size: readableFileSize(response.result.bytes) }),
      });
      // Drop any cached previews of the purged keys (same SW bucket).
      if ('caches' in window) {
        const cache = await caches.open('pergame-attachments').catch(() => null);
        if (cache) {
          const reqs = await cache.keys().catch(() => [] as Request[]);
          for (const req of reqs) {
            if (req.url.includes('/api/resources/orphans/preview')) await cache.delete(req);
          }
        }
      }
    } else {
      notifications.add({ type: 'error', title: t('cdn.orphans.deleteFailed'), message: response.message });
    }
  } finally {
    orphans.purging = false;
  }
};

/** Preview one orphan in a modal (same eye-button idiom as file rows). */
const previewOrphan = (key: string) => {
  modals.add(new Modal(shallowRef(OrphanPreviewModal), { props: { fileKey: key }, size: 'large' }));
};
const parentNodes = ref<TreeItem<Node>[]>([]);

const nodes = ref<Node[]>([]);
const resourcesTotal = ref(0);

async function reloadResources(): Promise<void> {
  const page = await nodesStore.fetchFlatAll(4, props.parentId).catch(() => ({ rows: [], total: 0 }));
  nodes.value = page.rows;
  resourcesTotal.value = page.total;
  // Parent/category names for the table column (merged, never clobbering full rows).
  const parents = new Set(page.rows.map(r => r.parent_id).filter((id): id is string => !!id));
  await Promise.allSettled(Array.from(parents).map(pid => nodesStore.ensureAncestors(pid)));
  parentNodes.value = await nodesStore.fetchFolderTree(3).catch(() => []);
}

onMounted(reloadResources);
const filteredResources = ref<Node[]>([]);

const storagePercentage = computed(() => (quota.max ? Math.min((quota.used / quota.max) * 100, 100) : 0));
const linksText = computed(() => fileLinks.value.join('\n'));

// DataTable setup
const headers = [
  { key: 'name', label: t('common.labels.name') },
  { key: 'size', label: t('common.labels.size') },
  { key: 'type', label: t('common.labels.type') },
  { key: 'parent', label: t('common.labels.parent') },
  { key: 'date', label: t('common.labels.date') },
  { key: 'action', label: t('common.labels.action') },
];

const rows: ComputedRef<Field[]> = computed(() =>
  filteredResources.value.map(res => {
    const parent = res.parent_id ? nodesStore.getById(res.parent_id) : null;
    const category = parent ? nodesStore.getById(parent.parent_id || '') : null;
    return {
      action: { data: res, type: 'slot' },
      date: { content: numericDate(res.created_timestamp), type: 'text' },
      name: { content: res.name, type: 'text' },
      parent: { content: category ? `<tag class="${appColors.getAppAccent(category.color)}">${parent?.name}</tag>` : '', type: 'html' },
      size: { content: readableFileSize(res.size ?? 0), type: 'text' },
      type: { content: `<tag class="${resolveNodeColor(res.metadata?.filetype || '')}">${res.metadata?.filetype || ''}</tag>`, type: 'html' },
    };
  }),
);

// Actions
const selectFiles = (files: File | File[] | null) => {
  if (Array.isArray(files)) {
    selectedFiles.value = files;
  } else if (files) {
    selectedFiles.value = [files];
  }
};

const openContextMenu = (event: MouseEvent, node: Node) => {
  if (!node) return;
  contextMenu.open(shallowRef(ResourceContextMenu), event, {
    props: { node: node },
  });
};

const copyLinks = () => navigator.clipboard.writeText(fileLinks.value.join('\n'));

const submitFiles = async () => {
  if (!selectedFiles.value.length) return;
  isLoading.value = true;
  fileLinks.value = [];
  uploadProgress.value = { current: 0, total: selectedFiles.value.length };

  const filesToUpload = [...selectedFiles.value];
  selectedFiles.value = [];
  dropComponent.value.reset();

  for (const file of filesToUpload) {
    const body = new FormData();
    body.append('file', file);
    if (props.parentId) body.append('parent_id', props.parentId);
    try {
      const r = await resourcesStore.post(body);
      fileLinks.value.push(resourceURL(r));
    } catch (e) {
      notifications.add({ message: t('cdn.notifications.error', { error: e, file: file.name }), title: 'Error', type: 'error' });
    }
    uploadProgress.value.current++;
  }

  isLoading.value = false;
  if (fileLinks.value.length) {
    notifications.add({
      message: t('cdn.notifications.successMsg', { n: fileLinks.value.length }),
      title: t('cdn.notifications.successTitle'),
      type: 'success',
    });
  }
};

const deleteResource = async (node: Node) => {
  modals.add(new Modal(shallowRef(DeleteNodeModal), { props: { node: node, redirectTo: '/dashboard/cdn' }, size: 'small' }));
};
const bulkDelete = async (lines: Field[]) => {
  const resources = lines.map(line => line.action?.data as Node);
  modals.add(new Modal(shallowRef(DeleteNodeModal), { props: { nodes: resources, redirectTo: '/dashboard/cdn' }, size: 'small' }));
};

const bulkSetParent = async (lines: Field[], parentId: string | number) => {
  if (!parentId) return;

  const resources = assignParent(
    lines.map(line => line.action?.data as Node),
    parentId,
  );
  try {
    await Promise.all(resources.map(resource => nodesStore.update(resource)));
    bulkParentId.value = '';
    if (dataTable.value) dataTable.value.selectedRows = [];
    notifications.add({ title: t('common.actions.update'), type: 'success' });
  } catch (e) {
    notifications.add({ message: String(e), title: 'Error', type: 'error' });
  }
};

// Shortcuts
function handleKeydown(event: KeyboardEvent) {
  if (event.key !== 'Delete') return;
  if (view.value !== 'table') return;
  const selected = dataTable.value?.selectedRows ?? [];
  if (!selected.length) return;
  event.preventDefault();
  bulkDelete(selected);
}

onMounted(() => {
  fetchQuota();
  fetchImgbed();
  cacheLimitMb.value = preferences.get('attachmentCacheMB').value ?? 512;
  fetchAttachStats();
  swActive()?.postMessage({ type: 'SET_ATTACHMENT_CACHE_MB', payload: { cacheMB: cacheLimitMb.value } });
  document.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown);
});
</script>

<style scoped lang="scss">
.orphan-panel {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 100%;
  margin: 12px 0;
  padding: 12px 16px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);

  .orphan-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }

  .orphan-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .orphan-label {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .orphan-desc {
    font-size: 13px;
  }

  .orphan-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .imgbed-check {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
  }

  .orphan-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 260px;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;

    li {
      display: flex;
      align-items: center;
      gap: 12px;
      padding: 4px 0;
      border-top: 1px solid var(--border);
      font-size: 12px;
    }

    .orphan-name {
      flex: 1;
      text-overflow: ellipsis;
      white-space: nowrap;
      overflow: hidden;
    }

    .orphan-preview {
      color: var(--accent);
      cursor: pointer;
    }

    .orphan-size {
      color: var(--text-secondary);
      white-space: nowrap;
    }

    .orphan-remove {
      display: inline-flex;
      cursor: pointer;
    }
  }
}

.storage-indicator {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  margin: 12px 0;
  padding: 12px 16px;
  border-radius: var(--radius-md);

  .storage-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 180px;

    .storage-label {
      font-size: 12px;
      color: var(--text-secondary);
    }

    .storage-values {
      font-size: 14px;
      font-weight: 600;
      color: var(--text-primary);
    }
  }

  .progress-bar {
    flex: 1;
    height: 8px;
    border-radius: var(--radius-xs);
    background: var(--surface-transparent);
    overflow: hidden;

    .progress-fill {
      height: 100%;
      border-radius: var(--radius-xs);
      background: var(--primary);
      transition: width $transition-medium ease;

      &.warning {
        background: #f59e0b;
      }

      &.danger {
        background: #ef4444;
      }
    }
  }

  .storage-percentage {
    min-width: 50px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
    text-align: right;
  }
}

.upload-actions {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 12px 0;
}

.action-row {
  display: flex;
  align-items: center;
}

.upload-progress {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 14px;
  color: var(--text-secondary);
}

.link-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 100%;
  margin: 6px 0;

  .links-text {
    width: 100%;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    font-family: $font-mono;
    font-size: 13px;
    color: var(--text-primary);
    word-break: break-all;
    white-space: pre-wrap;
  }

  .links-actions {
    display: flex;
    gap: 10px;
  }
}

.bulk-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
}

.action-btn {
  cursor: pointer;

  &:hover {
    background: var(--surface-transparent);
  }
}

.selected-count {
  display: flex;
  justify-content: center;
  align-items: center;
  width: 32px;
  height: 34px;
  padding: 4px;
  border: 1px solid var(--border);
  border-radius: var(--radius-xs);
  font-size: 12px;
  font-weight: bold;
  color: var(--text-secondary);
}

.divider {
  height: 32px;
  margin-left: 4px;
  border-left: 1px solid var(--border);
}

.resources-list {
  width: 100%;
}

.not-found {
  grid-column: 1 / -1;
  color: var(--text-secondary);
  text-align: center;
}

.images-grid {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 16px;
  padding: 16px 0;
}

.image-item {
  border: 2px solid transparent;
  border-radius: var(--radius-md);
  cursor: pointer;

  &:hover {
    border-color: var(--primary);
    box-shadow: var(--shadow-lg);
    transform: translateY(-2px);
  }

  .image-preview {
    width: 100%;
    height: 150px;
    border-radius: var(--radius-sm);
    object-fit: cover;
  }

  .image-info {
    padding: 12px;

    .image-name {
      display: block;
      margin-bottom: 4px;
      font-size: 14px;
      font-weight: 500;
      color: var(--text-primary);
      text-overflow: ellipsis;
      white-space: nowrap;
      overflow: hidden;
    }

    .image-size {
      display: block;
      font-size: 12px;
      color: var(--text-secondary);
    }
  }
}

.imgbed-form {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 0.75rem;
  padding: 0 1rem 1rem;
}

.imgbed-form .field {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.imgbed-form input,
.imgbed-form select {
  width: 100%;
}

.imgbed-result {
  padding: 0 1rem 1rem;
  color: var(--text-secondary);
  word-break: break-all;
}

.imgbed-warn {
  color: var(--text-error, #a11);
  font-size: 0.85em;
}
</style>