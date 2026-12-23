#!/usr/bin/env node
// Check the documents developers and readers can actually reach, including in the public mirror.
import { existsSync, readdirSync, readFileSync, realpathSync, statSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { marked } from 'marked';

const mirror = existsSync(new URL('../internal/', import.meta.url))
  ? await import('../internal/scripts/public-mirror.js')
  : null;

function filesUnder(dir, suffix = '') {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile() && entry.name.endsWith(suffix))
    .map(entry => path.join(entry.parentPath, entry.name)).sort();
}

function parseDocument(file) {
  const tokens = marked.lexer(readFileSync(file, 'utf8'));
  const anchors = new Set();
  const links = [];
  marked.walkTokens(tokens, token => {
    if (token.type === 'link' || token.type === 'image') links.push(token);
    if (token.type === 'html') {
      for (const [, href] of token.text.matchAll(/<img\b[^>]*\bsrc="([^"]+)"/g)) links.push({ type: 'image', href });
    }
    if (token.type !== 'heading') return;
    const title = token.text.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1');
    const base = title.toLowerCase().replace(/[^\p{L}\p{M}\p{N}_ -]/gu, '').replaceAll(' ', '-');
    let slug = base;
    for (let n = 1; anchors.has(slug); n++) slug = base + '-' + n;
    anchors.add(slug);
  });
  return { tokens, anchors, links };
}

export function checkDocs(project) {
  const root = realpathSync(project);
  const internal = existsSync(path.join(root, 'internal'));
  const errors = [];
  const documents = new Map();
  const images = [];
  const publicAssets = new Set();
  const read = file => {
    if (!documents.has(file)) documents.set(file, parseDocument(file));
    return documents.get(file);
  };

  function checkLink(file, href, isPublic) {
    const fail = message => { errors.push(path.relative(root, file) + ': ' + message + ' ' + href); };
    if (/^file:|^[/\\]|^[A-Za-z]:[\\/]/i.test(href)) return fail('use a relative path for');
    if (/^[a-z][\w+.-]*:/i.test(href)) return;
    const [route, fragment] = href.split('#', 2);
    let target, anchor;
    try {
      const local = decodeURIComponent(route.split('?')[0]);
      target = local ? path.resolve(path.dirname(file), local) : file;
      anchor = decodeURIComponent(fragment || '').toLowerCase();
    } catch {
      return fail('malformed link');
    }
    const inside = name => name === root || name.startsWith(root + path.sep);
    if (!inside(target) || !existsSync(target) || !inside(realpathSync(target))) return fail('missing or outside project');
    const rel = path.relative(root, realpathSync(target)).replaceAll(path.sep, '/');
    if (/^(local|tmp|temp|node_modules|\.git)(\/|$)/.test(rel)) return fail('temporary or private target');
    if (isPublic && internal && mirror) {
      const routePath = path.relative(root, target).replaceAll(path.sep, '/');
      if (!mirror.isPublicPath(routePath) || !mirror.isPublicPath(rel)) return fail('private target');
    }
    if (anchor && target.endsWith('.md') && statSync(target).isFile() && !read(target).anchors.has(anchor)) {
      return fail('missing heading');
    }
    if (isPublic && rel.startsWith('docs/assets/')) publicAssets.add(rel);
    return target;
  }

  function inspect(file, isPublic) {
    const { tokens, links } = read(file);
    const rel = path.relative(root, file).replaceAll(path.sep, '/');
    if (/^(internal\/)?docs\//.test(rel) && tokens[0]?.depth !== 1) {
      errors.push(rel + ': start with a level-1 title');
    }
    if (rel.startsWith('internal/docs/runbooks/')) {
      const sections = tokens.filter(t => t.type === 'heading' && t.depth === 2).map(t => t.text);
      for (const section of ['前置条件', '步骤', '失败处理', '相关文档']) {
        if (!sections.includes(section)) errors.push(rel + ': missing section ' + section);
      }
    }
    const navigation = [];
    for (const { type, href } of links) {
      const target = checkLink(file, href, isPublic);
      if (target && type === 'link') navigation.push(target);
    }
    return navigation;
  }

  function checkCodeMap(source, page) {
    const base = path.join(root, source);
    if (!existsSync(base)) return;
    const rel = `internal/docs/designs/${page}.md`;
    const file = path.join(root, rel);
    const maps = documents.get(file)?.tokens.filter(token => {
      const link = token.type === 'table' && token.header[0].tokens[0];
      return link?.type === 'link' && path.resolve(path.dirname(file), link.href) === base;
    }) ?? [];
    if (maps.length !== 1) {
      errors.push(`${rel}: ${maps.length ? 'duplicate' : 'missing'} code map for ${source} (link the first column header to it)`);
      return;
    }
    const missing = new Set(readdirSync(base, { withFileTypes: true })
      .filter(entry => entry.isDirectory()).map(entry => entry.name));
    for (const [cell, purpose] of maps[0].rows) {
      const name = cell.text.replace(/^`(.+)`$/, '$1');
      if (!missing.delete(name)) errors.push(`${rel}: stale or duplicate row for ${source}/${name}`);
      if (!purpose?.text.trim()) errors.push(`${rel}: describe the responsibility of ${source}/${name}`);
    }
    for (const name of missing) errors.push(`${rel}: add a row for ${source}/${name}`);
  }

  for (const dir of internal ? ['docs', 'internal/docs'] : ['docs']) {
    const base = path.join(root, dir);
    const index = path.join(base, 'README.md');
    if (!existsSync(index)) {
      errors.push(dir + '/README.md: missing documentation index');
      continue;
    }
    const graph = new Map();
    for (const file of filesUnder(base)) {
      const rel = path.relative(root, file).replaceAll(path.sep, '/');
      if (/\/(?:archives?|tasks?|plans?|handoffs?)(?:\/|\.md$)/i.test(rel)) {
        errors.push(rel + ': keep task notes in PRs or commits and use Git for history');
      }
      if (/\.(?:png|jpe?g|webp|gif|avif|heic|bmp|tiff?)$/i.test(file)) images.push(rel);
      if (file.endsWith('.md')) graph.set(file, inspect(file, dir === 'docs'));
    }
    // A reference from an orphan or a code sample does not make a page discoverable.
    const reachable = new Set([index]);
    for (const file of reachable) {
      for (const link of graph.get(file) || []) if (graph.has(link)) reachable.add(link);
    }
    for (const file of graph.keys()) {
      if (!reachable.has(file)) errors.push(path.relative(root, file) + ': unreachable from ' + dir + '/README.md');
    }
  }
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith('.md')) continue;
    const isPublic = entry.name.startsWith('README') || entry.name === 'CONTRIBUTING.md';
    if (isPublic || internal) inspect(path.join(root, entry.name), isPublic);
  }
  for (const image of images) {
    if (!publicAssets.has(image)) errors.push(image + ': keep only images in docs/assets linked from public guides or READMEs');
  }
  if (internal) {
    checkCodeMap('src/lib/features', 'frontend-design-system');
    checkCodeMap('src-tauri/src/domains', 'backend');
    for (const dir of ['.agents', '.github', '.codex/skills', 'tests/scenarios']) {
      const base = path.join(root, dir);
      if (existsSync(base)) for (const file of filesUnder(base, '.md')) inspect(file, false);
    }
  }
  return { errors, count: documents.size };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { errors, count } = checkDocs(path.resolve(import.meta.dirname, '..'));
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exitCode = 1;
  } else {
    console.log('Documentation checks passed for ' + count + ' Markdown files.');
  }
}
