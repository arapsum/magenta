// The same two-file candidate is used in both review layouts.
const files = [
  { name: "app.js", first: 8, lines: [
    " const tasks = new Map()",
    " ",
    " app.get('/tasks', (c) => {",
    "-  return c.json([...tasks.values()])",
    "+  const items = [...tasks.values()]",
    "+  const limit = c.req.query('limit')",
    "+  if (limit === undefined) return c.json(items)",
    "+",
    "+  const n = Number(limit)",
    "+  if (!Number.isInteger(n) || n < 1) {",
    "+    return c.json({ error: 'Invalid limit' }, 400)",
    "+  }",
    "+",
    "+  return c.json(items.slice(0, n))",
    " })",
    " ",
    " app.get('/tasks/:id', (c) => {",
    "   const task = tasks.get(c.req.param('id'))",
    "   if (!task) return c.notFound()",
    "   return c.json(task)",
    " })"
  ] },
  { name: "app.test.js", first: 22, lines: [
    "   assert.equal(response.status, 200)",
    "   assert.deepEqual(ids, ['a', 'b', 'c'])",
    " })",
    "+",
    "+test('returns the first two tasks in order', async () => {",
    "+  const app = createSeededApp()",
    "+  const response = await app.request('/tasks?limit=2')",
    "+  const tasks = await response.json()",
    "+",
    "+  assert.equal(response.status, 200)",
    "+  assert.deepEqual(tasks.map(t => t.id), ['a', 'b'])",
    "+})",
    "+",
    "+test('rejects a zero limit', async () => {",
    "+  const app = createSeededApp()",
    "+  const response = await app.request('/tasks?limit=0')",
    "+",
    "+  assert.equal(response.status, 400)",
    "+})"
  ] }
];
const counts = files.map(({ lines }) => ({
  added: lines.filter(l => l.startsWith("+")).length,
  removed: lines.filter(l => l.startsWith("-")).length
}));
const findingLine = files[0].first + files[0].lines.findIndex(l => l.includes("Invalid limit")) - counts[0].removed;
function syntax(line) {
  return line.replaceAll("&", "&amp;").replaceAll("<", "&lt;")
    .replace(/'[^']*'|\b(?:const|return|if|undefined|async|await)\b|\b\d+\b|\b\w+(?=\()/g,
      word => {
        const type = word[0] === "'" ? "str" : /^\d/.test(word) ? "num" :
          /^(const|return|if|undefined|async|await)$/.test(word) ? "kw" : "fn";
        return `<span class="${type}">${word}</span>`;
      });
}
