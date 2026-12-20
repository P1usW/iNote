import assert from 'node:assert/strict'
import { access, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { buildLanding } from '../scripts/build-landing.mjs'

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
  assert.equal(html.match(/\/releases\/latest"/g)?.length, 3)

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

test('published downloads use the exact updater assets and leave the manifest intact', async (t) => {
  const output = await temporarySite(t)
  const files = {
    'windows-x86_64': 'iNote 3.2.1_x64-setup.exe',
    'linux-x86_64-appimage': 'iNote_3.2.1_amd64.AppImage',
    'linux-x86_64-deb': 'iNote_3.2.1_amd64.deb',
  }
  const platforms = {}

  for (const [platform, file] of Object.entries(files)) {
    const signature = 'signed-' + file + '\n'

    platforms[platform] = {
      url: 'https://example.org/iNote/' + encodeURIComponent(file),
      signature,
    }
    await writeFile(join(output, file), 'test package')
    await writeFile(join(output, file + '.sig'), signature)
  }

  const manifest = JSON.stringify({ version: '3.2.1', platforms })
  const path = join(output, 'latest.json')

  await writeFile(path, manifest)
  await buildLanding(output, true)
  const html = await readFile(join(output, 'index.html'), 'utf8')

  assert.equal(await readFile(path, 'utf8'), manifest)
  assert.match(html, /iNote v3\.2\.1/)
  assert.doesNotMatch(html, /\{\{/)

  for (const file of Object.values(files)) {
    assert.ok(html.includes('href="./' + encodeURIComponent(file) + '"'))
  }

  await writeFile(join(output, files['windows-x86_64'] + '.sig'), 'wrong')
  await assert.rejects(buildLanding(output, true), /Signature mismatch/)
})
