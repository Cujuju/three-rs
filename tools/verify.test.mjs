// Selection tests for verify.config.mjs. Run with: node --test tools/verify.test.mjs
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import checks, { plan } from '../verify.config.mjs';

const manifest = (/** @type {string} */ name, extra = '') => `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2021"\n${extra}`;
const WORKSPACE = {
  'Cargo.toml': manifest('core', 'autobins = false\n[workspace]\nmembers = ["text", "controls"]\n[[bin]]\nname = "viewer"\npath = "src/bin/viewer.rs"\n[[example]]\nname = "gallery"\ntest = true\n'),
  'src/lib.rs': 'pub mod math;',
  'src/math.rs': '',
  'src/bin/viewer.rs': 'include!("viewer_scenes.rs"); fn main() {}',
  'src/bin/viewer_scenes.rs': 'examples! { "../../examples/scene.rs"; }',
  'examples/scene.rs': 'fn main() {}',
  'examples/unused.rs': 'fn main() {}',
  'examples/gallery.rs': 'fn main() { read("tests/pixels.rs"); }',
  'benches/speed.rs': '',
  'tests/pixels.rs': '#[path = "../examples/scene.rs"] mod scene;',
  'tests/cli.rs': 'env!("CARGO_BIN_EXE_viewer");',
  'tests/math.rs': 'mod support;',
  'tests/shapes.rs': 'mod support; include!("shapes/samples.rs");',
  'tests/support/mod.rs': 'mod deep;',
  'tests/support/deep.rs': '',
  'tests/shapes/samples.rs': '',
  'tests/shapes/orphan.rs': '',
  'tests/fixtures/a.json': '{}',
  'tests/fixtures/README.md': '',
  'tests/gpu_only': '',
  'tools/reference.mjs': '',
  'README.md': '', 'CHANGELOG.md': '', 'docs/parity.md': '',
  'verify.config.mjs': '', 'tools/verify.test.mjs': '',
  'text/Cargo.toml': manifest('text', '[dependencies]\ncore = { path = ".." }\n'),
  'text/src/lib.rs': '',
  'text/tests/layout.rs': '',
  'controls/Cargo.toml': manifest('controls', '[dependencies]\ntext = { path = "../text" }\n'),
  'controls/src/lib.rs': '',
};

const root = mkdtempSync(path.join(tmpdir(), 'three-rs-verify-'));
test.after(() => rmSync(root, { recursive: true, force: true }));
for (const [file, source] of Object.entries(WORKSPACE)) {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), source);
}

const select = (/** @type {string[]} */ ...changed) => {
  const { reason, crates, targets } = plan(root, changed);
  return { reason, crates, targets: Object.fromEntries(targets) };
};
const only = (/** @type {string[]} */ ...flags) => ({ reason: null, crates: [], targets: flags.length ? { core: flags } : {} });

test('a changed test runs alone', () => {
  assert.deepEqual(select('tests/math.rs'), only('--test=math'));
});

test('a shared helper runs every test that includes it, through nested modules', () => {
  assert.deepEqual(select('tests/support/deep.rs'), only('--test=math', '--test=shapes'));
  assert.deepEqual(select('tests/shapes/samples.rs'), only('--test=shapes'));
});

test('an example runs the tests that compile it, the binary that lists it and the tests that launch that binary', () => {
  assert.deepEqual(select('examples/scene.rs'), only('--bin=viewer', '--example=gallery', '--test=cli', '--test=pixels'));
});

test('an example or benchmark no test compiles runs no tests', () => {
  assert.deepEqual(select('examples/unused.rs', 'benches/speed.rs'), only());
});

test('a library change runs its crate and every dependent crate in full', () => {
  assert.deepEqual(select('text/src/lib.rs', 'text/tests/layout.rs'), { reason: null, crates: ['controls', 'text'], targets: {} });
  assert.deepEqual(select('controls/src/lib.rs', 'tests/math.rs'), { reason: null, crates: ['controls'], targets: { core: ['--test=math'] } });
});

test('a change to the crate every other crate depends on runs everything', () => {
  assert.equal(select('src/math.rs').reason, 'every crate affected');
});

test('documentation runs only the generator tests that read it', () => {
  assert.deepEqual(select('README.md'), only('--example=gallery'));
  assert.deepEqual(select('docs/parity.md'), only('--example=gallery'));
  assert.deepEqual(select('CHANGELOG.md', 'tests/gpu_only', 'verify.config.mjs'), only());
});

test('falls back to everything when a change cannot be traced', () => {
  for (const file of ['Cargo.lock', 'Cargo.toml', 'text/Cargo.toml', 'rust-toolchain.toml', '.cargo/config.toml', 'build.rs',
    'tests/fixtures/a.json', 'tests/fixtures/README.md', 'tools/reference.mjs', 'tests/shapes/orphan.rs', 'tests/deleted.rs', 'docs/deleted.md']) {
    assert.ok(select('tests/math.rs', file).reason?.includes(file), file);
  }
  assert.equal(plan(root, []).reason, 'no changes');
  assert.equal(plan(root, ['tests/math.rs'], true).reason, '--full');
});

test('steps match the selection, and every build reserves the whole machine', () => {
  const commands = (/** @type {string[]} */ changed, full = false) => {
    const { steps, concurrency } = checks({ root, changed, full });
    assert.equal(concurrency, 1);
    for (const { command, resources } of steps) {
      if (['clippy', 'test'].includes(command[1])) assert.equal(resources, 'exclusive', command.join(' '));
    }
    const [format, ...rest] = steps.map(({ command }) => command.slice(1).join(' '));
    assert.match(format, /^--check --edition 2021 /);
    for (const target of ['src/lib.rs', 'tests/math.rs', 'text/src/lib.rs']) assert.ok(format.includes(path.normalize(target)), target);
    return rest;
  };
  const clippy = 'clippy --workspace --all-targets -- -D warnings';
  assert.deepEqual(commands(['CHANGELOG.md']), []);
  assert.deepEqual(commands(['examples/unused.rs']), [clippy]);
  assert.deepEqual(commands(['tests/math.rs', 'text/src/lib.rs']), [clippy,
    'test --no-fail-fast -p controls -p text', 'test --no-fail-fast -p core --test=math']);
  assert.deepEqual(commands(['tests/math.rs'], true), ['--test tools/verify.test.mjs', clippy, 'test --workspace --no-fail-fast']);
});
