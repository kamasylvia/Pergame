<template>
  <div class="page-card">
    <header>
      <h1>{{ t('admin.users.title') }}</h1>
    </header>
    <DataTable v-if="rows?.length" ref="tableRef" :headers="headers" :rows="rows || []">
      <template #username="{ cell }"> <UserAvatar :user="cell?.data as User" />&nbsp;&nbsp;&nbsp;{{ (cell?.data as User).username }} </template>
      <template #bulk-actions="{ selected }">
        <div class="bulk-actions">
          <span class="selected-count">{{ selected.length }}</span>
          <span class="divider" />
          <span :title="t('admin.users.deleteUser')" @click="bulkDelete(selected)"><Icon name="delete" fill="var(--red)" class="action-btn" /></span>
        </div>
      </template>
      <template #action="{ cell }">
        <NuxtLink :to="`/dashboard/admin/users/${(cell?.data as User).id}`"><Icon name="edit" style="margin-right: 14px" /></NuxtLink>
        <span style="cursor: pointer" :title="t('admin.users.deleteUser')" @click="deleteUsers([(cell?.data as User)])"><Icon name="delete" fill="var(--red)" /></span>
      </template>
    </DataTable>
    <div v-else>{{ t('admin.users.noUsers') }}</div>
  </div>
</template>
<script setup lang="ts">
import { useAdminStore } from '~/stores/admin.store';
import UserDeleteModal from '../_modals/UserDelete.vue';
import type { User } from '~/stores';
import type { Field } from '~/components/DataTable.vue';

const adminStore = useAdminStore();
const modals = useModal();

const { t } = useI18nT();
const { numericDate } = useDateFormatters();

const headers = computed(() => [
  { label: t('admin.users.headers.name'), key: 'username' },
  { label: t('admin.users.headers.firstname'), key: 'firstname' },
  { label: t('admin.users.headers.lastname'), key: 'lastname' },
  { label: t('admin.users.headers.email'), key: 'email' },
  { label: t('admin.users.headers.role'), key: 'role' },
  { label: t('admin.users.headers.createdAt'), key: 'created_at' },
  { label: t('admin.users.headers.action'), key: 'action' },
]);

const rows = computed(() =>
  adminStore.users?.map(u => {
    return {
      username: {
        type: 'slot' as const,
        data: u,
      },
      firstname: { content: u.firstname, type: 'text' as const },
      lastname: { content: u.lastname, type: 'text' as const },
      email: { content: u.email, type: 'text' as const },
      role: { content: u.role == 2 ? `<tag class="red">Admin</tag>` : `<tag class="blue">User</tag>`, type: 'html' as const },
      created_at: { content: numericDate(u.created_timestamp), type: 'text' as const },
      action: { type: 'slot' as const, data: u },
    };
  }),
);

const tableRef = ref<{ selectedRows: Field[] } | null>(null);
function deleteUsers(users: User[]) {
  modals.add(
    new Modal(shallowRef(UserDeleteModal), {
      props: { users },
      size: 'small',
      onClose: () => {
        if (tableRef.value) tableRef.value.selectedRows = [];
      },
    }),
  );
}

function bulkDelete(lines: Field[]) {
  deleteUsers(lines.map(line => line.username?.data as User).filter(Boolean));
}
</script>

<style scoped lang="scss">
.bulk-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.selected-count {
  font-weight: 600;
}

.divider {
  width: 1px;
  height: 18px;
  background: var(--border);
}

.action-btn {
  cursor: pointer;
}
</style>
