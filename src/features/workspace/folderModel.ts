import type { DocumentEntry, Folder, FolderPreferences } from '@/api'

export function parentOf(path: string) {
  return path.substring(0, path.lastIndexOf('/'))
}

export function leafOf(path: string) {
  return path.slice(path.lastIndexOf('/') + 1)
}

export function joinFolder(parent: string, name: string) {
  return parent ? parent + '/' + name : name
}

export function inBranch(path: string, branch: string) {
  return path === branch || path.startsWith(branch + '/')
}

export function breadcrumbs(path: string) {
  const result = []
  let current = ''

  for (const name of path.split('/')) {
    if (name) {
      current = joinFolder(current, name)
      result.push({ name, path: current })
    }
  }

  return result
}

export function compareItems<T extends Folder | DocumentEntry>(
  sort: FolderPreferences['sort'],
  collator: Intl.Collator,
  title: (name: string) => string = (name) => name,
) {
  return (a: T, b: T) => {
    if ('pinned' in a && 'pinned' in b && a.pinned !== b.pinned) {
      return a.pinned ? -1 : 1
    }

    if (sort === 'date' && a.createdAt !== b.createdAt) {
      return (b.createdAt ?? -Infinity) - (a.createdAt ?? -Infinity)
    }

    return (
      collator.compare(title(a.name), title(b.name)) ||
      collator.compare(a.name, b.name) ||
      (a.name < b.name ? -1 : a.name === b.name ? 0 : 1)
    )
  }
}

export function indexFolders(folders: Folder[], locale: string) {
  const byPath = new Map(folders.map((folder) => [folder.path, folder]))
  const children = new Map<string, Folder[]>()
  const collator = new Intl.Collator(locale, { numeric: true, sensitivity: 'base' })

  for (const folder of folders) {
    const parent = parentOf(folder.path)
    const siblings = children.get(parent) ?? []

    siblings.push(folder)
    children.set(parent, siblings)
  }

  for (const [parent, siblings] of children) {
    siblings.sort(compareItems(byPath.get(parent)?.preferences.sort ?? 'date', collator))
  }

  return { byPath, children, collator }
}

export function visibleFolders(children: Map<string, Folder[]>, expanded: Set<string>) {
  const pending = [...(children.get('') ?? [])].reverse()
  const result = []

  while (pending.length) {
    const folder = pending.pop()!
    const nested = children.get(folder.path) ?? []

    result.push({
      folder,
      depth: folder.path.split('/').length - 1,
      expandable: nested.length > 0,
    })

    if (expanded.has(folder.path)) {
      for (let i = nested.length - 1; i >= 0; i--) {
        pending.push(nested[i])
      }
    }
  }

  return result
}
