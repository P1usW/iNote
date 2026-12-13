import { execFileSync } from 'node:child_process'
import console from 'node:console'
import { closeSync, openSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import process from 'node:process'

function run(command, args) {
  execFileSync(command, args, { stdio: 'inherit' })
}

function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8' }).trim()
}

function editVersion(path, version, ...patterns) {
  const original = readFileSync(path, 'utf8')
  let updated = original

  for (const pattern of patterns) {
    if (!pattern.test(updated)) {
      throw new Error(`Could not find the app version in ${path}.`)
    }

    updated = updated.replace(pattern, (_, prefix) => `${prefix}"${version}"`)
  }

  return { path, original, updated }
}

function release(version) {
  const tag = `v${version}`
  const tagRef = `refs/tags/${tag}`

  if (git('status', '--porcelain', '--untracked-files=normal')) {
    throw new Error('Commit or stash your changes before running the release command.')
  }

  const branchRef = git('symbolic-ref', 'HEAD')
  const manifest = 'src-tauri/Cargo.toml'
  const head = git('rev-parse', 'HEAD')
  const jsonVersion = /^( {2}"version": )"[^"]+"/m

  if (
    git('tag', '--list', tag) ||
    git('ls-remote', '--tags', '--refs', 'origin', tagRef)
  ) {
    throw new Error(`Tag ${tag} already exists locally or on origin.`)
  }

  const edits = [
    editVersion('package.json', version, jsonVersion),
    editVersion(
      'package-lock.json',
      version,
      jsonVersion,
      /("": \{\r?\n {6}"name": "inote",\r?\n {6}"version": )"[^"]+"/,
    ),
    editVersion(
      manifest,
      version,
      /(\[package\]\r?\nname = "inote"\r?\nversion = )"[^"]+"/,
    ),
    editVersion(
      'src-tauri/Cargo.lock',
      version,
      /(\[\[package\]\]\r?\nname = "inote"\r?\nversion = )"[^"]+"/,
    ),
    editVersion('src-tauri/tauri.conf.json', version, jsonVersion),
  ]

  if (edits.every(({ original, updated }) => original === updated)) {
    throw new Error(`The app version is already ${version}. Choose a new version.`)
  }

  try {
    for (const { path, updated } of edits) {
      writeFileSync(path, updated)
    }

    run(process.execPath, [process.env.npm_execpath, 'run', 'build'])
    run('cargo', ['test', '--locked', '--manifest-path', manifest])

    for (const { path, updated } of edits) {
      if (readFileSync(path, 'utf8') !== updated) {
        throw new Error(`${path} changed during release preparation.`)
      }
    }

    if (git('symbolic-ref', 'HEAD') !== branchRef || git('rev-parse', 'HEAD') !== head) {
      throw new Error(
        'The checked-out branch or commit changed during release preparation.',
      )
    }

    run('git', [
      'commit',
      '--only',
      '-m',
      `Release ${tag}`,
      '--',
      ...edits.map(({ path }) => path),
    ])
  } catch (error) {
    for (const { path, original, updated } of edits) {
      if (readFileSync(path, 'utf8') === updated) {
        writeFileSync(path, original)
      }
    }

    throw error
  }

  const commit = git('rev-parse', 'HEAD')
  const retryPush = `git push --atomic --no-follow-tags origin HEAD ${tagRef}`

  try {
    run('git', ['tag', tag, commit])
  } catch (error) {
    console.error(
      `The release commit exists. To retry tagging, run git tag ${tag} ${commit}`,
    )
    console.error(`Then run ${retryPush} from the release branch.`)
    throw error
  }

  try {
    run('git', [
      'push',
      '--atomic',
      '--no-follow-tags',
      'origin',
      `${commit}:${branchRef}`,
      `${tagRef}:${tagRef}`,
    ])
  } catch (error) {
    console.error(
      `The release commit and tag exist locally. To retry, run ${retryPush} from the release branch.`,
    )
    throw error
  }

  console.log(
    `Pushed ${tag}. Follow the Publish desktop release workflow in GitHub Actions.`,
  )
}

try {
  const [input, ...extra] = process.argv.slice(2)

  if (
    !input ||
    extra.length ||
    !/^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(input)
  ) {
    throw new Error('Usage: npm run release <X.Y.Z or vX.Y.Z>')
  }

  const lockPath = git('rev-parse', '--git-path', 'inote-release.lock')
  const lock = openSync(lockPath, 'wx')

  try {
    release(input.replace(/^v/, ''))
  } finally {
    closeSync(lock)
    unlinkSync(lockPath)
  }
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
