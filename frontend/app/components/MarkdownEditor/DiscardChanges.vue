<template>
  <div class="modal">
    <h3>{{ t('markdown.discard.title') }}</h3>
    <p>{{ t('markdown.discard.message') }}</p>
    <div class="footer">
      <AppButton type="secondary" @click="emit('close')">{{ t('markdown.discard.keepEditing') }}</AppButton>
      <AppButton type="danger" @click="discard">{{ t('markdown.discard.confirm') }}</AppButton>
    </div>
  </div>
</template>

<script setup lang="ts">
const props = defineProps<{ onDiscard: () => void }>();
const emit = defineEmits(['close']);

const { t } = useI18nT();

const discard = () => {
  emit('close');
  props.onDiscard();
};
</script>

<style scoped lang="scss">
.modal {
  display: flex;
  flex-direction: column;
  gap: 12px;

  h3 {
    margin: 0;
    font-size: 15px;
  }

  p {
    margin: 0;
    color: var(--text-secondary);
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
}
</style>
