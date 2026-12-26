// Purpose: Arrange a flat list of files as the rows of the shared file navigation.

/** Above this many files, folders start closed. */
const MANY_FILES = 300;

/**
 * Rows for the file list, with the main document first and folders after files.
 * @param {{ path: string }[]} files
 * @param {string} selected
 * @param {Record<string, boolean>} folded What the user closed or opened.
 */
export function fileRows(files, selected, folded) {
  /** @typedef {Map<string, Folder | null>} Folder */
  /** @type {Folder} */
  const root = new Map();
  for (const { path } of files) {
    const parts = path.split("/");
    const file = /** @type {string} */ (parts.pop());
    let folder = root;
    for (const part of parts) {
      let next = folder.get(part);
      if (!next) folder.set(part, next = new Map());
      folder = next;
    }
    folder.set(file, null);
  }
  /** @type {any[]} */
  const rows = [];
  /** @param {Folder} folder @param {string} prefix @param {number} depth */
  const walk = (folder, prefix, depth) => {
    const entries = [...folder].sort(([a, inA], [b, inB]) => Number(b === "SKILL.md") - Number(a === "SKILL.md")
      || Number(Boolean(inA)) - Number(Boolean(inB)) || a.localeCompare(b));
    for (const [name, inside] of entries) {
      const path = prefix + name;
      if (inside) {
        const expanded = !(folded[path] ?? (files.length > MANY_FILES && !selected.startsWith(`${path}/`)));
        rows.push({ id: path, path, label: name, kind: "directory", depth, expandable: true, expanded });
        if (expanded) walk(inside, `${path}/`, depth + 1);
      } else {
        rows.push({ id: path, path, label: name, kind: "file", depth, selected: path === selected });
      }
    }
  };
  walk(root, "", 0);
  return rows;
}
