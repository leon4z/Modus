import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { checkDocs } from './check-docs.js';

function fixture(t, files) {
  const dir = mkdtempSync(path.join(tmpdir(), 'modus-docs-'));
  t.after(() => rmSync(dir, { force: true, recursive: true }));
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    writeFileSync(path.join(dir, file), content);
  }
  return dir;
}

test('public mirror resolves reference links, nested indexes, duplicate headings and encoded paths', t => {
  const dir = fixture(t, {
    'docs/README.md': '# Start\n[go][ref]\n\n[ref]: a%20b.md#用法-1\n\n~~~\n[x](gone.md)\n~~~',
    'docs/a b.md': '# 用法\n## 用法\n[deeper](c.md#some-title)',
    'docs/c.md': '# Some title\n`[code](absent.md)` [remote](https://example.org)',
  });
  assert.deepEqual(checkDocs(dir).errors, []);
});

test('catches stale files, anchors, images and isolated cycles even if mentioned in code', t => {
  const dir = fixture(t, {
    'docs/README.md': '# Start\n[x](./gone.md) [y](#moved) ![z](missing.png) `./a.md`',
    'docs/a.md': '# A\n[b](b.md)',
    'docs/b.md': '# B\n[a](a.md)',
  });
  const { errors } = checkDocs(dir);
  assert.equal(errors.length, 5);
  for (const pattern of [/gone\.md/, /#moved/, /missing\.png/, /a\.md: unreachable/, /b\.md: unreachable/]) {
    assert.ok(errors.some(error => pattern.test(error)), errors.join('\n'));
  }
});

test('HTML images are checked like Markdown images', t => {
  const dir = fixture(t, {
    'docs/README.md': '# Start',
    'README.md': '<div>\n\n<img src="docs/assets/icon.png" width="96" alt="">\n\n<img src="docs/assets/gone.png">\n\n</div>',
    'docs/assets/icon.png': '',
  });
  const { errors } = checkDocs(dir);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /gone\.png/);
});

test('an image cannot make a Markdown page reachable', t => {
  const dir = fixture(t, { 'docs/README.md': '# Guide\n![page](page.md)', 'docs/page.md': '# Page' });
  assert.match(checkDocs(dir).errors.join('\n'), /page\.md: unreachable/);
});

test('private checkout checks agent links, runbooks, malformed links and mirror boundaries', {
  skip: !existsSync(new URL('../internal/', import.meta.url)),
}, t => {
  const dir = fixture(t, {
    'docs/README.md': '# Start\n[x](../internal/docs/README.md) [link](secret.md) [bad](%XX)\n'
      + '[editor](../.vscode/settings.json) [runner](../src-tauri/src/bin/scenario_runner.rs) [ok](../src/app.css)',
    '.vscode/settings.json': '{}',
    'src-tauri/src/bin/scenario_runner.rs': '',
    'src/app.css': '',
    'internal/docs/README.md': '# Internal\n[run](runbooks/test.md)',
    'internal/docs/runbooks/test.md': '# Run\n## 前置条件\n## 步骤\n## 相关文档',
    'AGENTS.md': '# Entry\n[x](missing.md) [local](file:///tmp/example.md)',
  });
  symlinkSync('../internal/docs/README.md', path.join(dir, 'docs/secret.md'));
  const { errors } = checkDocs(dir);
  assert.equal(errors.filter(error => error.includes('private target')).length, 4);
  assert.match(errors.join('\n'), /missing section 失败处理/);
  assert.match(errors.join('\n'), /AGENTS.md: .*missing.md/);
  assert.match(errors.join('\n'), /malformed link/);
  assert.match(errors.join('\n'), /file:\/\//);
});

test('rejects task and archive paths even when linked, without blocking release history or tool evidence', t => {
  const dir = fixture(t, {
    'docs/README.md': '# Guide\n[history](changelog.md) [old](archive/old.md)',
    'docs/changelog.md': '# Release history',
    'docs/archive/old.md': '# Old',
    'internal/docs/README.md': '# Index\n[notes](notes/tool/verification.md) [plan](plan.md)',
    'internal/docs/notes/tool/verification.md': '# Tool evidence',
    'internal/docs/plan.md': '# Plan',
    'internal/docs/notes/Tasks/data.json': '{}',
    'internal/docs/handoffs/log.txt': 'log',
  });
  const { errors } = checkDocs(dir);
  assert.equal(errors.length, 4);
  for (const file of ['archive/old.md', 'plan.md', 'Tasks/data.json', 'handoffs/log.txt']) {
    assert.ok(errors.some(error => error.includes(file)), errors.join('\n'));
  }
});

test('only public guides and READMEs can justify keeping images in docs/assets', t => {
  const dir = fixture(t, {
    'README.zh-CN.md': '# Modus\n![界面](docs/assets/home%20cn.png)',
    'docs/README.md': '# Guide\n![home](assets/home.png)\n`![draft](assets/draft.png)`',
    'docs/assets/home cn.png': '',
    'docs/assets/home.png': '',
    'docs/assets/draft.png': '',
    'internal/docs/README.md': '# Notes\n![draft](../../docs/assets/draft.png) ![test](shot.JPG)',
    'internal/docs/shot.JPG': '',
  });
  const { errors } = checkDocs(dir);
  assert.equal(errors.length, 2);
  assert.match(errors.join('\n'), /draft\.png/);
  assert.match(errors.join('\n'), /shot\.JPG/);
});

test('private code maps cover each direct feature and domain once', t => {
  const frontend = 'internal/docs/designs/frontend-design-system.md';
  const backend = 'internal/docs/designs/backend.md';
  const map = (source, rows) =>
    `# Map\n\n| [${source}](../../../${source}) | Owner |\n| --- | --- |\n${rows}`;
  const dir = fixture(t, {
    'docs/README.md': '# Guide',
    'internal/docs/README.md': '# Index\n[UI](designs/frontend-design-system.md) [Rust](designs/backend.md)',
    'src/lib/features/appUpdates/stores/state.js': '',
    'src-tauri/src/domains/mod.rs': '',
    'src-tauri/src/domains/app_updates/mod.rs': '',
    [frontend]: map('src/lib/features', '| `appUpdates` | UI |'),
    [backend]: map('src-tauri/src/domains', '| `app_updates` | Rust |'),
  });
  assert.deepEqual(checkDocs(dir).errors, []);

  mkdirSync(path.join(dir, 'src/lib/features/newFeature'));
  writeFileSync(path.join(dir, frontend), map('src/lib/features', '| `appUpdates` | UI |\n| `appUpdates` | Again |'));
  writeFileSync(path.join(dir, backend), map('src-tauri/src/domains', '| `old_name` | Rust |'));
  const errors = checkDocs(dir).errors.join('\n');
  assert.match(errors, /add a row.*newFeature/);
  assert.match(errors, /duplicate row.*appUpdates/);
  assert.match(errors, /stale.*old_name/);
  assert.match(errors, /add a row.*app_updates/);

  const blank = map('src/lib/features', '| `appUpdates` | UI |\n| `newFeature` | |');
  writeFileSync(path.join(dir, frontend), blank);
  assert.match(checkDocs(dir).errors.join('\n'), /responsibility.*newFeature/);
});

test('unrelated tables and examples cannot replace a code map in a private checkout', t => {
  const dir = fixture(t, {
    'docs/README.md': '# Guide',
    'src/lib/features/rules/index.js': '',
  });
  assert.deepEqual(checkDocs(dir).errors, []);
  mkdirSync(path.join(dir, 'internal/docs/designs'), { recursive: true });
  writeFileSync(path.join(dir, 'internal/docs/README.md'), '# Index\n[UI](designs/frontend-design-system.md)');
  writeFileSync(path.join(dir, 'internal/docs/designs/frontend-design-system.md'),
    '# UI\n\n| View | Use |\n| --- | --- |\n| rules | Edit |\n\n~~~\n| [src](../../../src/lib/features) | Use |\n| --- | --- |\n| rules | Edit |\n~~~');
  assert.match(checkDocs(dir).errors.join('\n'), /missing code map.*src\/lib\/features/);
});
