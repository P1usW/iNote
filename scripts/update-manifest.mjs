import { execFileSync } from 'node:child_process'
import { copyFile, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import process from 'node:process'

export function macPackages(version) {
  const name = `iNote_${version}_universal`

  return { dmg: name + '.dmg', archive: name + '.app.tar.gz' }
}

export function selectReleases(releases) {
  const stable = releases
    .filter(({ tag_name, draft, prerelease }) => {
      return !draft && !prerelease && /^v\d+\.\d+\.\d+$/.test(tag_name)
    })
    .sort((a, b) => b.tag_name.localeCompare(a.tag_name, 'en', { numeric: true }))

  if (!stable.length) {
    throw new Error('No stable iNote release')
  }

  // An interrupted upload must not displace a working Mac release.
  const mac = stable.find(({ tag_name, assets }) => {
    const files = new Set(
      assets.filter((a) => a.state === 'uploaded' && a.size > 0).map((a) => a.name),
    )
    const { dmg, archive } = macPackages(tag_name.slice(1))

    return [dmg, archive].every((file) => files.has(file) && files.has(file + '.sig'))
  })

  return { version: stable[0].tag_name.slice(1), macVersion: mac?.tag_name.slice(1) }
}

export async function writeManifest(output, version, base, macVersion = version) {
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

  if (files.some((file) => /\.(dmg|app\.tar\.gz)(\.sig)?$/.test(file))) {
    const { dmg, archive } = macPackages(macVersion)

    if (!files.includes(dmg) || !files.includes(archive)) {
      throw new Error('Missing universal macOS installer or update archive')
    }

    await asset('.dmg')
    const update = await asset('.app.tar.gz')

    const macPlatforms = { 'darwin-aarch64': update, 'darwin-x86_64': update }
    const macManifest = JSON.stringify(
      { version: macVersion, platforms: macPlatforms },
      null,
      2,
    )

    await writeFile(join(output, 'latest-macos.json'), macManifest + '\n')

    // Older clients use the shared manifest. Never advertise an archive under
    // a newer version than the one embedded in its Tauri signature.
    if (macVersion === version) {
      Object.assign(platforms, macPlatforms)
    }
  }

  const manifest = JSON.stringify({ version, platforms }, null, 2)

  await writeFile(join(output, 'latest.json'), manifest + '\n')
}

function downloadPackages(version, patterns, directory) {
  execFileSync(
    'gh',
    [
      'release',
      'download',
      'v' + version,
      '--dir',
      directory,
      ...patterns.flatMap((pattern) => ['--pattern', pattern]),
    ],
    { stdio: 'inherit' },
  )
}

export async function prepareRelease(
  output,
  releases,
  base,
  download = downloadPackages,
) {
  const { version, macVersion } = selectReleases(releases)

  await download(version, ['*-setup.exe*', '*.AppImage*', '*.deb*'], output)

  if (macVersion) {
    const { dmg, archive } = macPackages(macVersion)
    const files = [dmg, dmg + '.sig', archive, archive + '.sig']
    const staging = await mkdtemp(join(tmpdir(), 'inote-macos-'))

    // Keep a failed optional download out of the Windows/Linux deployment.
    try {
      await download(macVersion, files, staging)

      for (const file of [dmg, archive]) {
        const signature = await readFile(join(staging, file + '.sig'), 'utf8')

        if (!signature.trim()) {
          throw new Error('Missing signature for ' + file)
        }
      }

      for (const file of files) {
        await copyFile(join(staging, file), join(output, file))
      }
    } catch (error) {
      for (const file of files) {
        await rm(join(output, file), { force: true })
      }

      process.emitWarning('Skipping macOS packages: ' + error.message)
    } finally {
      await rm(staging, { recursive: true, force: true })
    }
  }

  await writeManifest(output, version, base, macVersion)
}

if (import.meta.main) {
  const releases = JSON.parse(await readFile(process.argv[2], 'utf8')).flat()

  await prepareRelease('site', releases, process.env.PAGES_URL)
}
