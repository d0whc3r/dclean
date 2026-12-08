// The theme of the UI: "light", "dark", or the system theme when localStorage has no choice.
// index.html loads this classic script in <head>, so <html> has the class "light" or "dark" before
// the first paint, in Tauri and in `dclean web` alike. The switch in the top bar
// (src/features/shell/ThemeSwitch.tsx) saves the choice and sends a storage event with it, as other tabs do.
;(() => {
  const KEY = 'dclean.theme'
  const system = matchMedia('(prefers-color-scheme: dark)')
  // Any value other than "light" or "dark" (none, "system", "blue") follows the system theme.
  let choice = null
  try {
    choice = localStorage.getItem(KEY)
  } catch {}
  const apply = () => {
    const dark = choice === 'dark' || (choice !== 'light' && system.matches)
    document.documentElement.classList.toggle('dark', dark)
    document.documentElement.classList.toggle('light', !dark)
  }
  apply()
  system.addEventListener('change', apply)
  // The event carries the choice, so the theme changes even when the storage refused to save it.
  addEventListener('storage', (event) => {
    if (event.key === KEY) {
      choice = event.newValue
      apply()
    }
  })
})()
