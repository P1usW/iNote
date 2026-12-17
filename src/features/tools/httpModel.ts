import { base64 } from './devModel'

export type Pair = {
  name: string
  value: string
  enabled: boolean
  secret: boolean
  file?: File
}
export type Named = { name: string; id: string }
export type Variable = Named & { value: string; parent: string; secret: boolean }
export function pair(): Pair {
  return { name: '', value: '', enabled: true, secret: false }
}

export function blankRequest(parent: string) {
  return {
    id: '',
    parent,
    name: '',
    url: '',
    method: 'GET',
    headers: [] as Pair[],
    params: [] as Pair[],
    mode: 'none',
    body: '',
    fields: [] as Pair[],
    timeout: 30,
    auth: 'none',
    authRef: '',
    userRef: '',
    keyName: 'X-API-Key',
  }
}

export type Template = ReturnType<typeof blankRequest>
export function sensitive(name: string) {
  return /auth|cookie|password|secret|token|api[-_]?key|^key$|signature/i.test(
    name.trim(),
  )
}

export function template(draft: Template, user: string, credential: string) {
  const refName = (raw: string) => /^{{\s*([\w.-]+)\s*}}$/.exec(raw)?.[1] || ''
  const clean = (pairs: Pair[]) =>
    pairs
      .filter((p) => !p.file && !p.secret && !sensitive(p.name) && p.name.trim())
      .map((p) => ({ ...p }))

  if (/\/\/[^/?#]*@/.test(draft.url)) {
    throw Error('unsafe')
  }

  const params = new URLSearchParams(draft.url.split('?')[1] || '')

  params.forEach((value, k) => {
    if (sensitive(k) && !/^{{[\w.-]+}}$/.test(value)) {
      throw Error('unsafe')
    }
  })

  return {
    ...draft,
    authRef: refName(credential),
    userRef: refName(user),
    id: draft.id || crypto.randomUUID(),
    headers: clean(draft.headers),
    params: clean(draft.params),
    fields: ['multipart', 'form'].includes(draft.mode) ? clean(draft.fields) : [],
    body: ['JSON', 'raw'].includes(draft.mode) ? draft.body : '',
  }
}

export async function buildRequest(
  draft: Template,
  vars: Map<string, string>,
  user: string,
  secret: string,
) {
  const fill = (s: string) =>
    s.replace(/{{\s*([\w.-]+)\s*}}/g, (_, name) => {
      const value = vars.get(name)

      if (value === undefined) {
        throw Error('missing')
      }

      return value
    })
  const pairs = (rows: Pair[]) =>
    rows
      .filter((r) => r.enabled && r.name.trim())
      .map((r) => [fill(r.name.trim()), fill(r.value)] as [string, string])
  const url = new URL(fill(draft.url))

  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password) {
    throw Error('invalid')
  }

  for (const [k, v] of pairs(draft.params)) {
    url.searchParams.append(k, v)
  }

  const headers = pairs(draft.headers)

  if (draft.auth !== 'none' && !secret) {
    throw Error('missing')
  }

  if (draft.auth === 'Basic') {
    headers.push([
      'Authorization',
      'Basic ' + base64(new TextEncoder().encode(fill(user) + ':' + fill(secret))),
    ])
  }

  if (draft.auth === 'Bearer') {
    headers.push(['Authorization', 'Bearer ' + fill(secret)])
  }

  if (draft.auth === 'API Key') {
    headers.push([draft.keyName, fill(secret)])
  }

  let body = ''
  let multipart = null
  const content = (type: string) => {
    if (!headers.some(([k]) => k.toLowerCase() === 'content-type')) {
      headers.push(['Content-Type', type])
    }
  }

  if (draft.mode === 'JSON') {
    body = fill(draft.body)
    JSON.parse(body)
    content('application/json')
  }

  if (draft.mode === 'raw') {
    body = fill(draft.body)
    content('text/plain; charset=utf-8')
  }

  if (draft.mode === 'form') {
    body = new URLSearchParams(pairs(draft.fields)).toString()
    content('application/x-www-form-urlencoded')
  }

  if (draft.mode === 'multipart') {
    multipart = await Promise.all(
      draft.fields
        .filter((p) => p.enabled && p.name.trim())
        .map(async (p) => {
          const name = fill(p.name)

          if (p.file) {
            return {
              name,
              file: p.file.name,
              value: base64(new Uint8Array(await p.file.arrayBuffer())),
            }
          }

          return { name, value: fill(p.value) }
        }),
    )
  }

  return {
    url: url.href,
    method: draft.method,
    timeout: draft.timeout,
    headers,
    body,
    multipart,
  }
}
