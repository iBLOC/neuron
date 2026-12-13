#!/usr/bin/env node
// [neuron:perf] ledger linter.
//
// The perf ledger is a plain-text file where every reading is ONE line:
//
//   [neuron:perf] surface=acestep sampler=heun steps=8 nfe=16 wall_ms=1234.5 \
//     peak_rss_mb=8123.4 quality=corr_euler:0.981234 baseline=euler:1.000000 \
//     device=cpu host=desktop-1 model=ACE-Step-v1-3.5B input=seed42-dur10
//
// The format is deliberately rigid so a line can be parsed without knowing
// anything about the run that produced it:
//
//   * every non-empty, non-comment line starts with the exact prefix
//     "[neuron:perf] " (one space);
//   * the rest of the line is a whitespace-separated list of key=value
//     tokens -- no spaces inside a value;
//   * keys come from a fixed whitelist; an unknown key is an error;
//   * the required keys are always present, and each appears at most once;
//   * numeric fields parse as finite numbers, and the integer ones as
//     integers;
//   * the quality field is <metric>:<finite float>;
//   * the baseline field (optional) is <sampler>:<finite float>;
//   * surface and sampler come from closed vocabularies.
//
// Exit codes: 0 = every line valid, 1 = at least one invalid line (each is
// reported as path:line: reason), 2 = usage error.
//
// Usage:
//   node scripts/perf-lint.mjs perf/neuron-perf.txt
//   node scripts/perf-lint.mjs --selftest     # proves the gate can fail

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

export const PREFIX = "[neuron:perf]";

export const REQUIRED_KEYS = [
  "surface",
  "sampler",
  "steps",
  "nfe",
  "wall_ms",
  "peak_rss_mb",
  "quality",
];

export const OPTIONAL_KEYS = [
  "baseline",
  "device",
  "host",
  "date",
  "model",
  "input",
  "tag",
  "status",
];

export const KNOWN_STATUS = ["ok", "diverged", "error"];

export const KNOWN_SURFACES = [
  "synthetic",
  "acestep",
  "ming3",
  "voxcpm",
  "voxcpm2",
  "moss",
];

export const KNOWN_SAMPLERS = ["euler", "heun", "midpoint", "ab2", "dpm2m"];

const INTEGER_KEYS = ["steps", "nfe"];
const NUMBER_KEYS = ["wall_ms", "peak_rss_mb"];
const TOKEN_KEYS = ["device", "host", "date", "model", "input", "tag"];

function isFiniteNumber(text) {
  if (text === "" || !/^[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(text)) {
    return false;
  }
  return Number.isFinite(Number(text));
}

/**
 * A number that may be non-finite. The three sentinels are spelled out
 * (inf / -inf / nan) so a diverged run can say so instead of being hidden
 * behind a clamped number.
 */
function isNumber(text) {
  if (text === "inf" || text === "-inf" || text === "nan") {
    return true;
  }
  return isFiniteNumber(text);
}

/**
 * Lint one line.
 * @returns {string[]} the problems found (empty when the line is valid)
 */
export function lintLine(line) {
  const problems = [];
  if (line.trim() === "") return problems;
  if (line.trimStart().startsWith("#")) return problems;
  if (!line.startsWith(PREFIX + " ")) {
    problems.push(`line must start with "${PREFIX} "`);
    return problems;
  }
  const body = line.slice(PREFIX.length + 1);
  if (body.trim() === "") {
    problems.push("line has no fields");
    return problems;
  }
  const seen = new Map();
  for (const token of body.split(/\s+/)) {
    if (token === "") continue;
    const eq = token.indexOf("=");
    if (eq <= 0) {
      problems.push(`field "${token}" is not key=value`);
      continue;
    }
    const key = token.slice(0, eq);
    const value = token.slice(eq + 1);
    if (value === "") {
      problems.push(`field "${key}" has an empty value`);
      continue;
    }
    if (seen.has(key)) {
      problems.push(`duplicate key "${key}"`);
      continue;
    }
    seen.set(key, value);
    if (!REQUIRED_KEYS.includes(key) && !OPTIONAL_KEYS.includes(key)) {
      problems.push(`unknown key "${key}"`);
    }
  }
  for (const key of REQUIRED_KEYS) {
    if (!seen.has(key)) {
      problems.push(`missing required key "${key}"`);
    }
  }
  for (const key of INTEGER_KEYS) {
    const value = seen.get(key);
    if (value === undefined) continue;
    if (!/^\d+$/.test(value)) {
      problems.push(`"${key}" must be a non-negative integer (got "${value}")`);
    } else if (Number(value) < 1) {
      problems.push(`"${key}" must be >= 1 (got "${value}")`);
    }
  }
  for (const key of NUMBER_KEYS) {
    const value = seen.get(key);
    if (value === undefined) continue;
    if (!isFiniteNumber(value)) {
      problems.push(`"${key}" must be a finite number (got "${value}")`);
      continue;
    }
    if (key === "wall_ms" && Number(value) <= 0) {
      problems.push(`"${key}" must be > 0 (got "${value}")`);
    }
    if (key === "peak_rss_mb" && Number(value) < 0) {
      problems.push(`"${key}" must be >= 0 (got "${value}")`);
    }
  }
  const surface = seen.get("surface");
  if (surface !== undefined && !KNOWN_SURFACES.includes(surface)) {
    problems.push(`unknown surface "${surface}" (known: ${KNOWN_SURFACES.join(", ")})`);
  }
  const sampler = seen.get("sampler");
  if (sampler !== undefined && !KNOWN_SAMPLERS.includes(sampler)) {
    problems.push(`unknown sampler "${sampler}" (known: ${KNOWN_SAMPLERS.join(", ")})`);
  }
  const quality = seen.get("quality");
  if (quality !== undefined) {
    const parts = quality.split(":");
    if (parts.length !== 2 || !/^[a-z0-9_]+$/.test(parts[0]) || !isNumber(parts[1])) {
      problems.push(`"quality" must be <metric>:<number> (got "${quality}")`);
    }
  }
  const baseline = seen.get("baseline");
  if (baseline !== undefined) {
    const parts = baseline.split(":");
    if (
      parts.length !== 2 ||
      !KNOWN_SAMPLERS.includes(parts[0]) ||
      !isNumber(parts[1])
    ) {
      problems.push(`"baseline" must be <sampler>:<number> (got "${baseline}")`);
    }
  }
  const status = seen.get("status");
  if (status !== undefined && !KNOWN_STATUS.includes(status)) {
    problems.push(`unknown status "${status}" (known: ${KNOWN_STATUS.join(", ")})`);
  }
  for (const key of TOKEN_KEYS) {
    const value = seen.get(key);
    if (value === undefined) continue;
    if (!/^[A-Za-z0-9_.:@+~=/-]+$/.test(value)) {
      problems.push(`"${key}" has characters outside the allowed set (got "${value}")`);
    }
  }
  return problems;
}

/**
 * Lint a whole ledger.
 * @returns {{line: number, problems: string[]}[]} the failing lines
 */
export function lintLedger(text) {
  const failures = [];
  text.split(/\r?\n/).forEach((line, index) => {
    const problems = lintLine(line);
    if (problems.length > 0) {
      failures.push({ line: index + 1, problems });
    }
  });
  return failures;
}

// ---------------------------------------------------------------------------
// Self-test: the gate must be able to go red, otherwise it is decoration.
// ---------------------------------------------------------------------------
const VALID = [
  `${PREFIX} surface=synthetic sampler=euler steps=16 nfe=16 wall_ms=12.500 peak_rss_mb=48.2 quality=rel_l2:0.001234`,
  `${PREFIX} surface=acestep sampler=heun steps=8 nfe=16 wall_ms=1234.500 peak_rss_mb=8123.4 quality=corr_euler:0.981234 baseline=euler:1.000000 device=cpu host=desktop-1 model=ACE-Step-v1-3.5B input=seed42-dur10`,
  `${PREFIX} surface=ming3 sampler=ab2 steps=10 nfe=10 wall_ms=99.0 peak_rss_mb=0.0 quality=rel_l2:0.5`,
];

const INVALID = [
  ["missing prefix", "surface=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1"],
  ["missing required key", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 quality=rel_l2:0.1`],
  ["unknown key", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1 bogus=1`],
  ["duplicate key", `${PREFIX} surface=euler sampler=euler sampler=heun steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["non numeric wall_ms", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=abc peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["non integer steps", `${PREFIX} surface=euler sampler=euler steps=1.5 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["zero steps", `${PREFIX} surface=euler sampler=euler steps=0 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["negative wall_ms", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=-1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["malformed quality", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2`],
  ["unknown status", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1 status=weird`],
  ["unknown sampler", `${PREFIX} surface=euler sampler=unicorn steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["unknown surface", `${PREFIX} surface=nope sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1`],
  ["malformed baseline", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1 baseline=euler`],
  ["field without value", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:0.1 device=`],
  ["quality with a non numeric value", `${PREFIX} surface=euler sampler=euler steps=1 nfe=1 wall_ms=1.0 peak_rss_mb=1.0 quality=rel_l2:abc`],
];

export function selftest() {
  let failures = 0;
  for (const line of VALID) {
    const problems = lintLine(line);
    if (problems.length > 0) {
      failures += 1;
      console.error(`SELFTEST FAIL (valid line rejected): ${line}`);
      problems.forEach((p) => console.error(`  - ${p}`));
    }
  }
  for (const [why, line] of INVALID) {
    const problems = lintLine(line);
    if (problems.length === 0) {
      failures += 1;
      console.error(`SELFTEST FAIL (invalid line accepted): ${why}`);
    }
  }
  if (failures > 0) {
    console.error(`selftest: ${failures} case(s) failed`);
    return 1;
  }
  console.log(
    `selftest: ok (${VALID.length} valid lines accepted, ${INVALID.length} invalid lines rejected)`,
  );
  return 0;
}

function main(argv) {
  if (argv.includes("--selftest")) {
    return selftest();
  }
  const files = argv.filter((a) => !a.startsWith("--"));
  if (files.length === 0) {
    console.error("usage: node scripts/perf-lint.mjs [--selftest] <ledger>...");
    return 2;
  }
  let failed = 0;
  for (const file of files) {
    const path = resolve(file);
    let text;
    try {
      text = readFileSync(path, "utf8");
    } catch (err) {
      console.error(`${path}: cannot read (${err.message})`);
      failed += 1;
      continue;
    }
    const failures = lintLedger(text);
    if (failures.length === 0) {
      console.log(`${path}: ok`);
      continue;
    }
    failed += 1;
    for (const failure of failures) {
      console.error(`${path}:${failure.line}: ${failure.problems.join("; ")}`);
    }
    console.error(`${path}: ${failures.length} invalid line(s)`);
  }
  return failed > 0 ? 1 : 0;
}

// Entry point: compare the module URL with the script path (Windows-safe).
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exit(main(process.argv.slice(2)));
}
