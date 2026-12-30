import { hash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import fonts from "./fonts.json" with { type: "json" };

mkdirSync("fonts", { recursive: true });
for (const [name, { url, sha256 }] of Object.entries(fonts)) {
  const path = `fonts/${name}`;
  if (existsSync(path) && hash("sha256", readFileSync(path)) === sha256) continue;

  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (hash("sha256", bytes) !== sha256) throw new Error(`${url}: SHA-256 mismatch`);
  writeFileSync(path, bytes);
}
