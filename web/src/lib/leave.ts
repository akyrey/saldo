/** Sends the browser to another site (a full navigation, leaving the app). */
export function leaveTo(url: string): void {
  window.location.assign(url);
}
