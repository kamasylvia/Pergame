/**
 * Public instance flags (`GET /api/config`): currently whether registration is
 * closed. Loaded once per session and shared through `useState`, so the signup
 * page and every "Sign up" link react to the admin toggle without a reload.
 */
export interface InstanceConfig {
  loaded: boolean;
  disableSignup: boolean;
}

export function useInstanceConfig() {
  const state = useState<InstanceConfig>('instance-config', () => ({
    loaded: false,
    disableSignup: false,
  }));

  async function load(force = false): Promise<InstanceConfig> {
    if (state.value.loaded && !force) return state.value;
    try {
      const response = await makeRequest<{ disable_signup?: boolean }>('config', 'GET');
      const disabled = response.status === 'success' && Boolean(response.result?.disable_signup);
      state.value = { loaded: true, disableSignup: disabled };
    } catch {
      // Public flags are cosmetic; a failed fetch must not break the page.
      state.value = { loaded: true, disableSignup: false };
    }
    return state.value;
  }

  return { state, load };
}
