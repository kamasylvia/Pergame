import { useInstanceConfig } from '~/composables/useInstanceConfig';

/** Preload the public instance flags before the first page renders. */
export default defineNuxtPlugin(async () => {
  await useInstanceConfig().load();
});
