import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { tempDir } from '@mesa/core/testing';
import { describe, expect, it } from 'vitest';

const template = readFileSync(fileURLToPath(new URL('install.sh', import.meta.url)), 'utf8');
const release = (says: string) => gzipSync(`#!/bin/sh\necho ${says}\n`);

/** Runs the script as published for `file`, on a machine whose downloads all give `served`. */
function install({ file = release('9.9.9'), served = file, system = 'Linux', machine = 'x86_64' } = {}) {
  const root = tempDir('install-');
  const [home, bin] = [join(root, 'home'), join(root, 'bin')];
  const folder = join(home, '.local/bin');
  for (const dir of [folder, bin]) mkdirSync(dir, { recursive: true });
  writeFileSync(join(folder, 'mesa'), 'the old one');
  writeFileSync(join(root, 'served'), served);
  const tool = (name: string, body: string) =>
    writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  tool('uname', `[ "$1" = -s ] && echo ${system} || echo ${machine}`);
  tool('curl', `echo "$*" >'${root}/asked'; while [ "$1" != -o ]; do shift; done; cp '${root}/served' "$2"`);
  tool('sudo', `touch '${root}/sudo'`);
  const sum = createHash('sha256').update(file).digest('hex');
  const script = template
    .replaceAll('@VERSION@', '9.9.9')
    .replace(machine === 'x86_64' ? '@SHA256_X86_64@' : '@SHA256_AARCH64@', sum);
  // As `curl | sh` gives it.
  const run = (input: string) =>
    spawnSync('sh', { input, encoding: 'utf8', env: { HOME: home, PATH: `${bin}:${process.env.PATH}` } });
  const ran = run(script);
  expect(readdirSync(root)).not.toContain('sudo');
  expect(readdirSync(folder)).toEqual(['mesa']);
  return { ran, run, script, root, mesa: join(folder, 'mesa') };
}

const kept = (mesa: string) => expect(readFileSync(mesa, 'utf8')).toBe('the old one');

describe('install.sh', () => {
  it.each(['x86_64', 'aarch64'])('puts the file it was published with in place on %s', (machine) => {
    const { ran, root, mesa } = install({ machine });
    expect(ran.stderr).not.toContain('not ');
    expect(ran.status).toBe(0);
    expect(readFileSync(mesa, 'utf8')).toBe('#!/bin/sh\necho 9.9.9\n');
    expect(statSync(mesa).mode & 0o777).toBe(0o755);
    const asked = readFileSync(join(root, 'asked'), 'utf8');
    expect(asked).toContain(`/releases/download/v9.9.9/Mesa_9.9.9_linux_${machine}.gz`);
    expect(asked).toContain('--proto =https --proto-redir =https');
    expect(ran.stdout).toContain(`sudo ln -s ${mesa} /usr/local/bin/mesa`);
  });

  it('stops on a file with another checksum, and leaves the mesa that was there', () => {
    const { ran, mesa } = install({ served: release('6.6.6') });
    expect(ran.status).toBe(1);
    expect(ran.stderr).toContain('is not the one this script was published with');
    kept(mesa);
  });

  it('stops where the file does not run, and off Linux', () => {
    const other = install({ file: release('9.9.8') });
    expect(other.ran.stderr).toContain('glibc 2.35');
    kept(other.mesa);
    const mac = install({ system: 'Darwin' });
    expect(mac.ran.stderr).toContain('this installs Mesa on Linux');
    kept(mac.mesa);
    expect(install({ machine: 'riscv64' }).ran.stderr).toContain('there is no Mesa for riscv64');
  });

  it('does nothing when its own download was cut short', () => {
    const { run, script, mesa } = install({ served: release('6.6.6') });
    const cut = run(script.slice(0, script.lastIndexOf('main')));
    expect([cut.stdout, cut.stderr]).toEqual(['', '']);
    kept(mesa);
  });
});
