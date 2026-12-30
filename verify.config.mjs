// Local verification plan: the Cargo test targets a change can affect, or the whole workspace when that cannot be known.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

/** @typedef {{ name: string, kind: string[], src_path: string, test: boolean }} Target */
/** @typedef {{ name: string, edition: string, manifest_path: string, targets: Target[], dependencies: { path?: string }[] }} Package */
/** @typedef {{ name: string, command: string[], resources: 'light' | 'exclusive' }} Step */

const SELECTION_TESTS = 'tools/verify.test.mjs';
// No Cargo target reads these. tests/gpu_only only splits the CI jobs.
const NO_CARGO_INPUT = new Set(['verify.config.mjs', SELECTION_TESTS, 'tests/gpu_only']);
// The generator examples test these pages against the tree.
const GENERATOR_INPUT = /^(?:README\.md|docs\/.*\.md)$/;
// Rust sources, and documentation. Markdown in a tests directory is a fixture, because tests scan those directories.
const TRACEABLE = /\.rs$|^(?!(?:.*\/)?tests\/).*\.md$/;

/** @param {string} root @returns {Package[]} */
function workspacePackages(root) {
  const json = execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1'],
    { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  return JSON.parse(json).packages;
}

/**
 * The .rs files a target compiles or names. Any .rs string literal counts, which covers #[path], include! and macro tables.
 * @param {Target} target @param {Package} pkg @returns {Set<string>} absolute paths
 */
function sourceFiles(target, pkg) {
  const packageDir = path.dirname(pkg.manifest_path);
  const files = new Set([path.resolve(target.src_path)]);
  for (const file of files) {
    const source = readFileSync(file, 'utf8');
    const dir = path.dirname(file);
    const childDir = path.join(dir, path.basename(file, '.rs'));
    const candidates = [];
    for (const [, name] of source.matchAll(/\bmod\s+(?:r#)?(\w+)\s*;/g)) {
      for (const parent of [dir, childDir]) candidates.push(path.join(parent, `${name}.rs`), path.join(parent, name, 'mod.rs'));
    }
    for (const [, literal] of source.matchAll(/"([^"\n]+\.rs)"/g)) {
      for (const parent of [dir, childDir, packageDir]) candidates.push(path.resolve(parent, literal));
    }
    for (const [, binary] of source.matchAll(/CARGO_BIN_EXE_([\w-]+)/g)) {
      candidates.push(...pkg.targets.filter(({ kind, name }) => kind.includes('bin') && name === binary).map(({ src_path }) => src_path));
    }
    for (const candidate of candidates) if (existsSync(candidate)) files.add(path.resolve(candidate));
  }
  return files;
}

/** @param {Package[]} packages @param {string} name @returns {string[]} the package and every workspace package that depends on it */
function withDependents(packages, name) {
  const found = new Set([name]);
  for (const current of found) {
    const dir = path.dirname(/** @type {Package} */ (packages.find((pkg) => pkg.name === current)).manifest_path);
    for (const pkg of packages) {
      if (pkg.dependencies.some((dependency) => dependency.path && path.resolve(dependency.path) === path.resolve(dir))) found.add(pkg.name);
    }
  }
  return [...found];
}

/** @param {Target} target @returns {string} */
function targetFlag({ kind, name }) {
  return `--${kind[0]}=${name}`;
}

/**
 * @param {string} root @param {string[]} changed @param {boolean} [full]
 * @returns {{ reason: string | null, crates: string[], targets: Map<string, string[]> }}
 */
export function plan(root, changed, full = false) {
  const everything = (/** @type {string} */ reason) => ({ reason, crates: [], targets: new Map() });
  if (full) return everything('--full');
  if (!changed.length) return everything('no changes');
  const inputs = changed.filter((file) => !NO_CARGO_INPUT.has(file));
  for (const file of inputs) {
    if (!existsSync(path.join(root, file))) return everything(`removed ${file}`);
    // Fixtures, scripts and manifests reach tests through runtime paths, so no source shows every reader.
    if (!TRACEABLE.test(file)) return everything(`untraceable ${file}`);
  }

  const packages = workspacePackages(root);
  const compiled = packages.flatMap((pkg) => pkg.targets.map((target) => ({ pkg, target, files: sourceFiles(target, pkg) })));
  const isLibrary = (/** @type {Target} */ target) => !['bin', 'example', 'test', 'bench'].includes(target.kind[0]);
  /** @type {Set<string>} */
  const crates = new Set();
  /** @type {Set<(typeof compiled)[number]>} */
  const selected = new Set();

  for (const file of inputs) {
    if (file.endsWith('.md')) {
      if (GENERATOR_INPUT.test(file)) compiled.filter(({ target }) => target.kind[0] === 'example' && target.test).forEach((entry) => selected.add(entry));
      continue;
    }
    const users = compiled.filter(({ files }) => files.has(path.resolve(root, file)));
    if (!users.length) return everything(`untraceable ${file}`);
    for (const user of users) {
      if (isLibrary(user.target)) withDependents(packages, user.pkg.name).forEach((name) => crates.add(name));
      else if (user.target.test) selected.add(user);
    }
  }
  if (packages.every(({ name }) => crates.has(name))) return everything('every crate affected');

  /** @type {Map<string, string[]>} */
  const targets = new Map();
  for (const { pkg, target } of selected) {
    if (!crates.has(pkg.name)) targets.set(pkg.name, [...targets.get(pkg.name) ?? [], targetFlag(target)].sort());
  }
  return { reason: null, crates: [...crates].sort(), targets };
}

// Cargo uses every CPU, so a smaller reservation would overlap other projects' checks.
/** @param {string} name @param {string[]} args @returns {Step} */
function cargo(name, args) {
  return { name, command: ['cargo', ...args], resources: 'exclusive' };
}

// `cargo fmt --all` passes absolute paths, which exceed Windows' command line limit in a deep worktree.
/** @param {string} root @returns {Step[]} */
function formatSteps(root) {
  const packages = workspacePackages(root);
  return [...new Set(packages.map(({ edition }) => edition))].map((edition) => ({
    name: `format (${edition})`,
    command: ['rustfmt', '--check', '--edition', edition, ...packages.filter((pkg) => pkg.edition === edition)
      .flatMap(({ targets }) => targets.map(({ src_path }) => path.relative(root, src_path)))],
    resources: 'light',
  }));
}

/** @param {{ root: string, changed: string[], full: boolean }} context */
export default function checks({ root, changed, full }) {
  const { reason, crates, targets } = plan(root, changed, full);
  /** @type {Step[]} */
  const steps = formatSteps(root);
  if (reason || changed.some((file) => NO_CARGO_INPUT.has(file))) {
    steps.push({ name: 'selection tests', command: [process.execPath, '--test', SELECTION_TESTS], resources: 'light' });
  }
  if (reason || changed.some((file) => file.endsWith('.rs'))) {
    steps.push(cargo('clippy', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']));
  }
  if (reason) steps.push(cargo('all tests', ['test', '--workspace', '--no-fail-fast']));
  if (crates.length) steps.push(cargo(`${crates.join(', ')} tests`, ['test', '--no-fail-fast', ...crates.flatMap((name) => ['-p', name])]));
  for (const [name, flags] of targets) steps.push(cargo(`${name} affected tests`, ['test', '--no-fail-fast', '-p', name, ...flags]));

  const count = [...targets.values()].flat().length;
  const summary = reason ? `all tests (${reason})` : `${[...crates, `${count} test targets`].join(' + ')}`;
  // Cargo holds one lock per target directory, so its steps cannot overlap.
  return { steps, summary, concurrency: 1 };
}
