// Bundle the launcher translations into start.js so even load failures have localized text.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";

const root = new URL("../../crates/client/locales/", import.meta.url);
const languages = {};
for (const dir of readdirSync(root, { withFileTypes: true })) {
  if (!dir.isDirectory()) continue;
  languages[dir.name] = JSON.parse(readFileSync(new URL(dir.name + "/web.json", root), "utf8"));
}
for (const [lang, messages] of Object.entries(languages)) {
  assert.deepEqual(Object.keys(messages).sort(), Object.keys(languages.en).sort(), lang);
  assert.ok(Object.values(messages).every(text => typeof text === "string" && text.trim()), lang);
}
const source = readFileSync(new URL("start.js", import.meta.url), "utf8");
const marker = "/* WEB_LOCALES */ {}";
assert.ok(source.includes(marker));
writeFileSync(process.argv[2], source.replace(marker, () => JSON.stringify(languages)));
