const absolute = /^https?:\/\//i

// Returns the text when it is exactly one absolute http(s) URL, otherwise null.
export function pastedUrl(text: string): string | null {
  const value = text.trim()

  if (!absolute.test(value) || /\s/.test(value)) {
    return null
  }

  try {
    const url = new URL(value)

    return url.hostname ? value : null
  } catch {
    return null
  }
}
