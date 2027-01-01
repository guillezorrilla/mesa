import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tempDir, testEnv } from '@mesa/core/testing';
import { expect, it } from 'vitest';

function publisher(version: string) {
  const cwd = tempDir('retry-');
  const dist = join(cwd, 'release/dist');
  const scripts = join(cwd, 'scripts/release');
  mkdirSync(dist, { recursive: true });
  mkdirSync(scripts, { recursive: true });
  for (const file of ['publish.sh', 'env.sh', 'assets.sh', 'install.sh'])
    copyFileSync('scripts/release/' + file, join(scripts, file));
  writeFileSync(join(scripts, 'version.sh'), `echo ${version}\n`);
  const tool = (name: string, body: string) =>
    writeFileSync(join(cwd, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  tool('security', 'exit 1');
  tool('git', 'exit 0');
  tool('xcrun', 'exit 0');
  tool('node', 'echo published');
  tool(
    'gh',
    `case "$2 $3" in
    "view beta") echo true ;;
    "view $TAG") echo "$INVENTORY" ;;
    "download $TAG")
      cd release/dist
      mkdir -p public
      echo "$SUMS" >public/SHA256SUMS
      for file in *.sig; do echo original >"public/$file"; done
      jq '(.platforms[].signature) = "original" |
        if env.BAD == "date" then .pub_date = "invalid" else . end' latest.json >public/latest.json
      if [ "$BAD" = manifest ]; then echo '{"version":"${version}"}' >public/latest.json; fi ;;
    "repos/guillezorrilla/mesa/releases/latest --jq")
      if [ "$BAD" = latest ]; then echo v1.2.2; else echo "$TAG"; fi ;;
    *) echo "$2 $3" >> "$HOME/writes" ;;
  esac`,
  );
  const files = [
    `Mesa_${version}_universal.dmg`,
    ...[
      'Mesa.app.tar.gz',
      `Mesa_${version}_linux_x86_64.gz`,
      `Mesa_${version}_linux_aarch64.gz`,
    ].flatMap((file) => [file, file + '.sig']),
  ];
  for (const file of files) writeFileSync(join(dist, file), 'invented');
  const writes = join(cwd, 'writes');
  writeFileSync(writes, '');
  const retry = (names: string[], bad = '') =>
    spawnSync('sh', ['scripts/release/publish.sh'], {
      cwd,
      encoding: 'utf8',
      env: {
        ...testEnv,
        HOME: cwd,
        PATH: `${cwd}:${testEnv.PATH}`,
        GITHUB_ACTIONS: 'true',
        GITHUB_SHA: 'a'.repeat(40),
        GITHUB_REPOSITORY: 'guillezorrilla/mesa',
        TAG: `v${version}`,
        BAD: bad,
        RELEASE_READ_TOKEN: 'invented',
        SUMS: names
          .filter((name) => name !== 'SHA256SUMS')
          .map((name) => 'a'.repeat(64) + '  ' + name)
          .join('\n'),
        INVENTORY: JSON.stringify({
          isDraft: false,
          assets: names.map((name) => ({
            name,
            size: 1,
            state: 'uploaded',
            digest: 'sha256:' + (bad === 'archive' && name === files[1] ? 'b' : 'a').repeat(64),
          })),
        }),
      },
    });
  const assets = [...files, 'Mesa_universal.dmg', 'install.sh', 'latest.json', 'SHA256SUMS'];
  return { assets, retry, writes, tool };
}

it.each(['draft', 'new'])('checks a newly created release before upload (%s)', (visible) => {
  const { assets, retry, writes, tool } = publisher('1.2.3');
  tool('sleep', 'echo wait >> "$HOME/writes"');
  tool(
    'node',
    `[ "$2" = --check ] || exit 0
    echo check >> "$HOME/reads"
    if [ "$(wc -l < "$HOME/reads")" -le 2 ]; then echo new; else echo ${visible}; fi`,
  );
  tool(
    'gh',
    `echo "$2" >> "$HOME/writes"
    if [ "$2" = upload ]; then echo "upload reached" >&2; exit 1; fi`,
  );
  const result = retry(assets);
  expect(result.status).not.toBe(0);
  const events = readFileSync(writes, 'utf8').trim().split('\n');
  if (visible === 'draft') {
    expect(result.stderr).toContain('upload reached');
    expect(events).toEqual(['create', 'wait', 'upload']);
  } else {
    expect(result.stderr).toContain('expected draft for v1.2.3, got new');
    expect(events).toEqual(['create', 'wait', 'wait', 'wait']);
  }
});

it.each(['1.2.3', '1.2.3-beta.1'])(
  'checks public assets before accepting a retry of %s',
  (version) => {
    const { assets, retry, writes } = publisher(version);
    const missing = retry(assets.slice(1));
    expect(missing.status).not.toBe(0);
    expect(missing.stderr).toContain('incomplete assets');
    expect(retry(assets, 'archive').stderr).toContain('inconsistent public checksums');
    expect(retry(assets, 'date').status).not.toBe(0);
    const broken = retry(assets, version.includes('-') ? 'manifest' : 'latest');
    expect(broken.status).not.toBe(0);
    expect(broken.stderr).toContain(
      version.includes('-') ? 'invalid public manifest' : 'not latest',
    );
    expect(readFileSync(writes, 'utf8')).toBe('');
    const complete = retry(assets);
    expect(complete.status, complete.stderr).toBe(0);
    expect(readFileSync(writes, 'utf8')).toBe(version.includes('-') ? 'upload beta\n' : '');
  },
);
