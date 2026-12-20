import { access, copyFile, cp, mkdir, readFile, writeFile } from 'node:fs/promises'
import { URL } from 'node:url'
import { argv, env } from 'node:process'
import { join } from 'node:path'

const repo =
  (env.GITHUB_SERVER_URL ?? 'https://github.com') +
  '/' +
  (env.GITHUB_REPOSITORY ?? 'P1usW/iNote')
const fonts = 'node_modules/@fontsource-variable/inter'

async function packageLink(output, platforms, platform) {
  if (!platforms) {
    return repo + '/releases/latest'
  }

  const { url, signature } = platforms[platform]
  const filename = decodeURIComponent(new URL(url).pathname.split('/').pop())

  if (!filename || /[/\\]/.test(filename) || !signature.trim()) {
    throw new Error('Invalid release asset for ' + platform)
  }

  await access(join(output, filename))
  const storedSignature = await readFile(join(output, filename + '.sig'), 'utf8')

  if (storedSignature !== signature) {
    throw new Error('Signature mismatch for ' + filename)
  }

  return './' + encodeURIComponent(filename)
}

export async function buildLanding(output, release) {
  const metadata = JSON.parse(
    await readFile(release ? join(output, 'latest.json') : 'package.json', 'utf8'),
  )

  if (release && !metadata.platforms) {
    throw new Error('Missing update platforms')
  }

  const values = {
    repo,
    version: metadata.version,
    download: release ? 'download' : '',
    windows: await packageLink(output, metadata.platforms, 'windows-x86_64'),
    appimage: await packageLink(output, metadata.platforms, 'linux-x86_64-appimage'),
    deb: await packageLink(output, metadata.platforms, 'linux-x86_64-deb'),
  }

  const template = await readFile('landing/index.html', 'utf8')
  const html = template.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!Object.hasOwn(values, key)) {
      throw new Error('Unknown landing placeholder ' + key)
    }

    return values[key]
  })

  await mkdir(output, { recursive: true })
  await cp('landing', output, {
    recursive: true,
    filter: (source) => !source.endsWith('index.html'),
  })
  await copyFile('src/assets/mark.svg', join(output, 'mark.svg'))

  for (const subset of ['latin', 'cyrillic']) {
    await copyFile(
      join(fonts, 'files', 'inter-' + subset + '-wght-normal.woff2'),
      join(output, 'inter-' + subset + '.woff2'),
    )
  }

  await copyFile(join(fonts, 'LICENSE'), join(output, 'Inter-LICENSE.txt'))
  await writeFile(join(output, 'index.html'), html)
}

if (import.meta.main) {
  await buildLanding('site', argv.includes('--release'))
}
