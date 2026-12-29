import assert from 'node:assert/strict'
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import process from 'node:process'
import { test } from 'node:test'
import { buildLanding } from '../scripts/build-landing.mjs'
import {
  prepareRelease,
  selectReleases,
  writeManifest,
} from '../scripts/update-manifest.mjs'

async function temporarySite(t) {
  const output = await mkdtemp(join(tmpdir(), 'inote-site-'))

  t.after(() => rm(output, { recursive: true, force: true }))

  return output
}

test('standalone preview includes the localized gallery and links to Releases', async (t) => {
  const output = await temporarySite(t)

  await buildLanding(output, false)
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.doesNotMatch(html, /\{\{/)
  assert.equal(html.match(/\/releases\/latest"/g)?.length, 4)
  assert.match(html, /Apple Silicon \/ Intel/)
  assert.match(html, /Open Anyway/)
  assert.match(html, /Всё равно открыть/)

  for (const file of [
    'landing.js',
    'style.css',
    'mark.svg',
    'note.svg',
    'calendar.svg',
    'inter-latin.woff2',
    'inter-cyrillic.woff2',
  ]) {
    await access(join(output, file))
  }

  for (const locale of ['ru-light', 'ru-dark', 'en-light', 'en-dark']) {
    for (const name of ['today', 'markdown', 'board', 'mind', 'calendar']) {
      const screenshot = await readFile(join(output, 'screens', locale, name + '.webp'))

      assert.equal(screenshot.toString('ascii', 8, 12), 'WEBP')
    }
  }
})

const base = 'https://example.org/iNote/'
const archive = 'iNote_3.2.1_universal.app.tar.gz'
const dmg = 'iNote_3.2.1_universal.dmg'

async function packages(output, version, ...extra) {
  const files = [
    `iNote ${version}_x64-setup.exe`,
    `iNote_${version}_amd64.AppImage`,
    `iNote_${version}_amd64.deb`,
    ...extra,
  ]

  for (const file of files) {
    await writeFile(join(output, file), 'test package')
    await writeFile(join(output, file + '.sig'), 'signed-' + file + '\n')
  }

  return files
}

test('Pages serves a DMG and one signed update for both Mac architectures', async (t) => {
  const output = await temporarySite(t)
  const files = await packages(output, '3.2.1', dmg, archive)
  const path = join(output, 'latest.json')

  await writeManifest(output, '3.2.1', base)
  const manifest = await readFile(path, 'utf8')
  const { platforms } = JSON.parse(manifest)

  for (const [index, platform] of [
    'windows-x86_64',
    'linux-x86_64-appimage',
    'linux-x86_64-deb',
  ].entries()) {
    assert.equal(platforms[platform].url, base + encodeURIComponent(files[index]))
  }

  for (const platform of ['darwin-aarch64', 'darwin-x86_64']) {
    assert.deepEqual(platforms[platform], {
      url: base + archive,
      signature: 'signed-' + archive + '\n',
    })
  }

  assert.ok(!manifest.includes('.dmg'))
  const mac = JSON.parse(await readFile(join(output, 'latest-macos.json'), 'utf8'))

  assert.equal(mac.version, '3.2.1')
  assert.deepEqual(mac.platforms, {
    'darwin-aarch64': platforms['darwin-aarch64'],
    'darwin-x86_64': platforms['darwin-x86_64'],
  })

  await buildLanding(output, true)
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.equal(await readFile(path, 'utf8'), manifest)
  assert.match(html, /iNote v3\.2\.1/)
  assert.doesNotMatch(html, /\{\{/)

  for (const file of files.filter((file) => file !== archive)) {
    assert.ok(html.includes('href="./' + encodeURIComponent(file) + '"'))
  }

  assert.ok(!html.includes(archive))
  await writeFile(join(output, files[0] + '.sig'), 'wrong')
  await assert.rejects(buildLanding(output, true), /Signature mismatch/)
})

test('a new release can ship without any Mac builds', async (t) => {
  const output = await temporarySite(t)

  await packages(output, '3.2.1')
  await writeManifest(output, '3.2.1', base)
  await buildLanding(output, true)
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.doesNotMatch(html, /href="[^"]+\.dmg"/)
  assert.match(html, /<details class="mac-guide" hidden>/)
  assert.doesNotMatch(await readFile(join(output, 'latest.json'), 'utf8'), /darwin/)
  await assert.rejects(access(join(output, 'latest-macos.json')), { code: 'ENOENT' })
})

test('Pages selects the newest complete stable Mac build independently of the main release', async (t) => {
  const output = await temporarySite(t)

  function release(tag) {
    const assets = [dmg, dmg + '.sig', archive, archive + '.sig'].map((name) => ({
      name: name.replace('3.2.1', tag),
      state: 'uploaded',
      size: 12,
    }))

    return { tag_name: 'v' + tag, assets }
  }

  const partial = release('3.10.0')
  const empty = release('3.9.0')
  const pending = release('3.8.0')

  partial.assets.pop()
  empty.assets[0].size = 0
  pending.assets[1].state = 'starter'
  assert.equal(selectReleases([partial, empty, pending]).macVersion, undefined)

  const releases = [
    release('3.1.0'),
    { ...release('4.0.0'), draft: true },
    partial,
    empty,
    { ...release('5.0.0'), prerelease: true },
    pending,
    release('3.2.1'),
  ]
  const { version, macVersion } = selectReleases(releases)

  assert.equal(version, '3.10.0')
  assert.equal(macVersion, '3.2.1')
  await prepareRelease(output, releases, base, async (tagVersion, patterns, dir) => {
    if (tagVersion === version) {
      await packages(dir, version)

      return
    }

    assert.equal(tagVersion, macVersion)

    for (const file of patterns) {
      const contents = file.endsWith('.sig')
        ? 'signed-' + file.slice(0, -4) + '\n'
        : 'file'

      await writeFile(join(dir, file), contents)
    }
  })
  await buildLanding(output, true)
  const main = JSON.parse(await readFile(join(output, 'latest.json'), 'utf8'))
  const mac = JSON.parse(await readFile(join(output, 'latest-macos.json'), 'utf8'))
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.equal(main.version, version)
  assert.equal(Object.keys(main.platforms).length, 3)
  assert.ok(!main.platforms['darwin-aarch64'])
  assert.equal(mac.version, macVersion)
  assert.equal(mac.platforms['darwin-aarch64'].url, base + archive)
  assert.equal(mac.platforms['darwin-x86_64'].signature, 'signed-' + archive + '\n')
  assert.match(html, /iNote v3\.10\.0/)
  assert.match(html, /macOS v3\.2\.1/)
  assert.ok(html.includes('href="./' + dmg + '"'))
})

test('a failed optional download leaves Windows and Linux available', async (t) => {
  const output = await temporarySite(t)
  const assets = [dmg, dmg + '.sig', archive, archive + '.sig'].map((name) => ({
    name,
    size: 20,
    state: 'uploaded',
  }))
  const releases = [{ tag_name: 'v3.2.1', assets }]
  const warning = t.mock.method(process, 'emitWarning', () => {})

  await prepareRelease(output, releases, base, async (version, patterns, dir) => {
    if (patterns.includes(dmg)) {
      await writeFile(join(dir, dmg), 'partial')
      throw new Error('transfer interrupted')
    }

    await packages(dir, version)
  })
  await buildLanding(output, true)
  assert.equal(warning.mock.callCount(), 1)
  assert.match(warning.mock.calls[0].arguments[0], /transfer interrupted/)
  await assert.rejects(access(join(output, dmg)), { code: 'ENOENT' })
  const main = JSON.parse(await readFile(join(output, 'latest.json'), 'utf8'))

  assert.equal(Object.keys(main.platforms).length, 3)
})

test('missing Windows or Linux packages still block the release', async (t) => {
  const output = await temporarySite(t)
  const files = await packages(output, '3.2.1')

  for (const file of files) {
    await rm(join(output, file))
    await assert.rejects(
      writeManifest(output, '3.2.1', base),
      /Expected one release asset/,
    )
    await writeFile(join(output, file), 'test package')
  }
})

test('incomplete releases and inconsistent update signatures fail before deployment', async (t) => {
  const output = await temporarySite(t)

  await packages(output, '3.2.1', dmg)
  await assert.rejects(writeManifest(output, '3.2.1', base), /Missing universal/)
  await writeFile(join(output, archive), 'test package')
  await writeFile(join(output, archive + '.sig'), ' ')
  await assert.rejects(writeManifest(output, '3.2.1', base), /Missing signature/)
  await writeFile(join(output, archive + '.sig'), 'signed')
  await writeManifest(output, '3.2.1', base)
  const path = join(output, 'latest.json')
  const metadata = JSON.parse(await readFile(path, 'utf8'))

  metadata.platforms['darwin-x86_64'].url = base + dmg
  await writeFile(path, JSON.stringify(metadata))
  await assert.rejects(buildLanding(output, true), /same signed update/)
  await writeManifest(output, '3.2.1', base)
  await writeFile(join(output, archive + '.sig'), 'changed')
  await assert.rejects(buildLanding(output, true), /Signature mismatch/)
  await writeFile(join(output, dmg + '.sig'), '')
  await assert.rejects(writeManifest(output, '3.2.1', base), /Missing signature/)
})
