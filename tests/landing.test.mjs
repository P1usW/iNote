import assert from 'node:assert/strict'
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { buildLanding } from '../scripts/build-landing.mjs'
import { writeManifest } from '../scripts/update-manifest.mjs'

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

test('a legacy release can be redeployed without offering a missing DMG', async (t) => {
  const output = await temporarySite(t)

  await packages(output, '2.0.0')
  await writeManifest(output, '2.0.0', base)
  await buildLanding(output, true)
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.doesNotMatch(html, /href="[^"]+\.dmg"/)
  assert.match(html, /<details class="mac-guide" hidden>/)
  assert.doesNotMatch(await readFile(join(output, 'latest.json'), 'utf8'), /darwin/)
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
