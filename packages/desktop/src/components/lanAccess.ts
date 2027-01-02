/** The desktop serves LAN readers over HTTPS. Local and Tauri windows keep their normal controls. */
export const lanReader =
  globalThis.location?.protocol === 'https:' &&
  !['localhost', '127.0.0.1', '[::1]', 'tauri.localhost'].includes(location.hostname);

/** Return to the device approval screen once a remote session is revoked. */
export function checkLanSession(response: Response) {
  if (lanReader && response.status === 401) location.reload();
}
