/** A file as text, which Vite (and so Vitest) imports with the `?raw` query. */
declare module '*?raw' {
  const text: string
  export default text
}
