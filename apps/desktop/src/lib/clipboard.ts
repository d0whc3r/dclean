import { toast } from 'sonner'

/** Copies `text` and says so in a toast, such as "Copied the command.", or says that it failed. */
export async function copyText(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text)
    toast(`Copied the ${what}.`)
  } catch {
    toast('The clipboard is not available.')
  }
}
