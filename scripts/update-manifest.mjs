import { readdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { argv, env } from 'node:process'

export function macPackages(version) {
  const name = `iNote_${version}_universal`

  return { dmg: name + '.dmg', archive: name + '.app.tar.gz' }
}

export async function writeManifest(output, version, base) {
  if (!/^\d+\.\d+\.\d+$/.test(version) || !base?.startsWith('https://')) {
    throw new Error('Expected a stable version and an HTTPS Pages URL')
  }

  const files = await readdir(output)

  async function asset(suffix) {
    const matches = files.filter((file) => file.endsWith(suffix))

    if (matches.length !== 1) {
      throw new Error('Expected one release asset ending in ' + suffix)
    }

    const [file] = matches
    const signature = await readFile(join(output, file + '.sig'), 'utf8')

    if (!signature.trim()) {
      throw new Error('Missing signature for ' + file)
    }

    return { url: base.replace(/\/$/, '') + '/' + encodeURIComponent(file), signature }
  }

  const platforms = {
    'windows-x86_64': await asset('-setup.exe'),
    'linux-x86_64-appimage': await asset('.AppImage'),
    'linux-x86_64-deb': await asset('.deb'),
  }

  // Manual Pages deployments can still serve a release from before macOS support.
  const legacy = /^[01]\.|^2\.0\.0$/.test(version)

  if (!legacy || files.some((file) => /\.(dmg|app\.tar\.gz)(\.sig)?$/.test(file))) {
    const { dmg, archive } = macPackages(version)

    if (!files.includes(dmg) || !files.includes(archive)) {
      throw new Error('Missing universal macOS installer or update archive')
    }

    await asset('.dmg')
    const update = await asset('.app.tar.gz')

    platforms['darwin-aarch64'] = update
    platforms['darwin-x86_64'] = update
  }

  const manifest = JSON.stringify({ version, platforms }, null, 2)

  await writeFile(join(output, 'latest.json'), manifest + '\n')
}

if (import.meta.main) {
  await writeManifest('site', argv[2], env.PAGES_URL)
}
