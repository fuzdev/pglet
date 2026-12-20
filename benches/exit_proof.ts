/**
 * The "exit proof" — the headline real-consumer comparison.
 *
 * Drives fuz_app's `db` test matrix once per engine leg and reports how long the
 * *same* suite of database tests takes when the DB is backed by pglet (both
 * legs) versus pglite. This is the payoff measurement for the "fast test-fixture
 * engine" thesis: the micro-benches already prove pglet wins cold-start
 * decisively (`wasm_compare.ts`, ~12–15 ms vs pglite's ~1.3–1.4 s); this proves
 * it — or doesn't — on a real consumer's suite.
 *
 * ## Method (fuz_app's checkout runs as written)
 *
 * fuz_app's `--project db` runs every `*.db.test.ts` file; each DB backend is an
 * *additive* factory whose describe block is named `… (<driver>)` (pglite and pglet-wasm
 * are always on; the pglet-server and pg legs opt in via env). So a leg is isolated **by name**:
 * a separate `vitest` process per leg with `--testNamePattern '\(<driver>\)'`
 * runs only that driver's suites (identical bodies, full beforeAll/beforeEach/
 * afterAll lifecycle), on the **shared subset of files that bind all four legs**
 * (discovered below by `lib/exit_proof_discovery.ts` — the single-driver files are
 * excluded so every leg does identical work; that cuts *both* ways, since a pg-only file
 * inflates the pg leg alone). A four-leg file may bind Postgres-only suites beside its
 * four-leg ones through fuz_app's `create_describe_postgres_only`, which tags them
 * `postgres-only`: they are named `(pg)` too, so when discovery finds the helper every leg
 * also passes `--tags-filter '!postgres-only'`, and the pg leg runs the four-leg suites
 * alone. A test that skips itself at runtime on pglet carries fuz_app's `pglet-gap` tag, and
 * when a shared file uses it every leg drops that tag as well (`--tags-filter '!postgres-only
 * && !pglet-gap'`), so no leg counts a test another skips. A file mixing any other
 * single-driver suite into its four-leg ones is refused before any leg runs. Wall-time is
 * read from vitest's own Duration summary; the `tests` bucket (engine work, excluding the
 * fixed transform/import overhead) is the sum of the test files' run times, each file's
 * `beforeAll`/`afterAll` hooks included — fuz_app's `db` project runs its files one at a
 * time in one worker (`fileParallelism: false`), so the sum is serial time, the run's wall
 * less its transform/import/setup — written by a reporter of this bench's
 * (`lib/vitest_file_times.mjs`) — the cleaner engine number; total wall is what a developer
 * feels. A run that writes no such report fails its leg: no other number is read in its
 * place.
 *
 * ## Tiers — L1 and L2 never mixed
 *
 *   - **L1 (in-process):** pglet-wasm vs pglite — the apples-to-apples pair.
 *   - **L2 (out-of-process):** pglet native server (over TCP/IPC) and, if
 *     `PGLET_EXITPROOF_PG_URL` is set, real Postgres — production ceiling
 *     references, reported separately, never as an L1 peer to pglite.
 *
 * The run ends by computing the ratios the README quotes (`lib/exit_proof_ratios.ts`),
 * printed and recorded under `ratios`. One of them, pg over pglet-wasm, crosses the line on
 * purpose — the README's "faster than a real PostgreSQL server" is in-process pglet against
 * Postgres over TCP — and is marked `crosses_tiers` so it is never read as a same-tier pair.
 *
 * Watch-tier: prints by default; `--update` refreshes `exit_proof_results.json`.
 * Ratios (same run, same box) are the durable signal; absolute ms flap with the
 * box. Each leg runs `REPS` timed passes (+`WARMUP` discarded) interleaved so
 * thermal drift hits every leg evenly.
 *
 *   npm run bench:exit-proof            # print
 *   npm run bench:exit-proof:update     # ...and refresh the results JSON
 *
 * Knobs (env, read once, into `ENV`): PGLET_EXITPROOF_REPS (default 3),
 * PGLET_EXITPROOF_WARMUP (1), PGLET_EXITPROOF_LEGS (comma-separated subset; default all
 * four), PGLET_FUZ_APP_DIR (default the `fuz_app` beside this checkout),
 * PGLET_SERVER_BIN (default the built release server), PGLET_EXITPROOF_PG_URL (opt-in pg
 * leg, passed to fuz_app as `FUZ_TEST_POSTGRES_URL` — its role needs `CREATEDB`, since each
 * suite creates and drops a database of its own; the named database is created when it is
 * missing and this bench never drops it, so it may be `postgres` or any database you keep).
 * Paths are found from this file, never the working directory.
 *
 * The children's environments are explicit: each vitest run gets `PATH`, `HOME`, its
 * leg's variables (the pg leg's include the `PG*` variables and `USER`) and the report path, and
 * nothing else of this process's (`run_leg_once`); `psql` gets `PATH`, `HOME` and the `PG*`
 * variables. The pg leg takes `USER` because node-postgres, unlike libpq, takes its default
 * user name from it: without it a URL naming no user fails the leg though `psql` connected.
 *
 * The pg leg's named database holds no test state. fuz_app's pg leg treats
 * `FUZ_TEST_POSTGRES_URL` as an admin connection: `create_pg_factory` creates a database of its
 * own per `create()`, from `template0`, and drops it on `close()`, so no file sees another's DDL
 * and nothing in the named database reaches a test. The bench only makes sure that database
 * exists (`ensure_pg_database`): `cargo xtask measure` names a scratch one it never creates
 * itself, and drops it after. A pass killed before fuz_app's `close()` leaves `fuz_testing_*`
 * databases on the server; drop them by that prefix.
 */
import {spawn} from 'node:child_process';
import {mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, statSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {
	stats_cv,
	stats_mean,
	stats_median,
	stats_min_max,
	stats_percentile,
	stats_std_dev,
} from '@fuzdev/fuz_util/stats.ts';
import {
	classify_db_test,
	leg_tags_filter,
	REFUSAL_HINT,
} from './lib/exit_proof_discovery.ts';
import {exit_proof_ratios} from './lib/exit_proof_ratios.ts';
import {PGLITE, resolve_package_dir} from './lib/pglite_install.ts';
import {git_commit, package_version, write_json} from './lib/results.ts';

// --- knobs ----------------------------------------------------------------
/** Every variable this process reads, read once. */
const ENV = {
	PGLET_EXITPROOF_REPS: process.env.PGLET_EXITPROOF_REPS,
	PGLET_EXITPROOF_WARMUP: process.env.PGLET_EXITPROOF_WARMUP,
	PGLET_EXITPROOF_LEGS: process.env.PGLET_EXITPROOF_LEGS,
	PGLET_EXITPROOF_PG_URL: process.env.PGLET_EXITPROOF_PG_URL,
	PGLET_FUZ_APP_DIR: process.env.PGLET_FUZ_APP_DIR,
	PGLET_SERVER_BIN: process.env.PGLET_SERVER_BIN,
	/** Passed to the vitest and psql children, which find their programs and config by them. */
	PATH: process.env.PATH ?? '',
	HOME: process.env.HOME ?? '',
	/** The pg leg's only: node-postgres's default user name for a URL that names none. */
	USER: process.env.USER,
	/**
	 * The `PG*` variables libpq and node-postgres read (a password, a service file), passed to
	 * `psql` and the pg leg; this repo's own `PGLET_*` are not among them.
	 */
	PG: Object.fromEntries(
		Object.entries(process.env).filter(
			(entry): entry is [string, string] =>
				entry[0].startsWith('PG') && !entry[0].startsWith('PGLET_') && entry[1] !== undefined,
		),
	),
};

const num_env = (value: string | undefined, fallback: number): number => {
	const n = value == null ? NaN : Number(value);
	return Number.isFinite(n) ? n : fallback;
};

/** This checkout, found from this file. */
const REPO = fileURLToPath(new URL('../', import.meta.url));

const REPS = num_env(ENV.PGLET_EXITPROOF_REPS, 3);
const WARMUP = num_env(ENV.PGLET_EXITPROOF_WARMUP, 1);
const FUZ_APP_DIR = resolve(ENV.PGLET_FUZ_APP_DIR ?? resolve(REPO, '../fuz_app'));
const SERVER_BIN = ENV.PGLET_SERVER_BIN ?? resolve(REPO, 'target/release/pglet_server');
// The assembled npm package (`npm run build:npm`), never the raw wasm-pack `pkg/`. fuz_app
// imports `@fuzdev/pglet-wasm` by name, so the wasm leg measures this build only when fuz_app's
// install of it is a link to this directory — checked below, before the run.
const WASM_PKG = resolve(REPO, 'crates/pglet_wasm/pkg-npm');
/** The package name fuz_app imports the wasm leg's engine by. */
const PGLET_WASM = '@fuzdev/pglet-wasm';
const PG_URL = ENV.PGLET_EXITPROOF_PG_URL; // opt-in production-ceiling leg

// --- artifact / dir preflight (fail loud, never silently skip) ------------
const fail = (message: string): never => {
	console.error(`error: ${message}`);
	return process.exit(1);
};
const require_path = (path: string, hint: string): void => {
	try {
		statSync(path);
	} catch {
		console.error(`error: missing ${path}\n  ${hint}`);
		process.exit(1);
	}
};
require_path(FUZ_APP_DIR, 'set PGLET_FUZ_APP_DIR to the fuz_app checkout');
// The two pglet artifacts are checked below, once the leg filter has said which legs run: a leg
// left out needs no artifact.

// --- discover the shared (all-four-legs) test files -----------------------
// Which files bind all four legs, which are single-driver, and which are refused is
// `lib/exit_proof_discovery.ts`'s `classify_db_test`, whose module doc has the rules; here
// is the walk over fuz_app's tree.
const walk_db_tests = (dir: string, out: string[] = []): string[] => {
	for (const entry of readdirSync(dir, {withFileTypes: true})) {
		const path = `${dir}/${entry.name}`;
		if (entry.isDirectory()) walk_db_tests(path, out);
		else if (entry.name.endsWith('.db.test.ts')) out.push(path);
	}
	return out;
};

// Refuses (exit 1) when any file would make the legs run different tests — a four-leg
// file that also binds a single-driver suite other than through the Postgres-only helper —
// or carries a fixture import it cannot read, naming each — before any leg runs, whichever
// legs `PGLET_EXITPROOF_LEGS` selects and whether or not `PGLET_EXITPROOF_PG_URL` is set,
// since the shared set is a claim about fuz_app's tree, not about this run's legs. Returns
// the shared files and which of the tags they use — Postgres-only suites through the
// helper, `pglet-gap` by its import — which `leg_tags_filter` turns into the legs'
// `--tags-filter`.
const discover_shared_files = (): {files: string[]; postgres_only: boolean; pglet_gap: boolean} => {
	const root = `${FUZ_APP_DIR}/src/test`;
	const all = walk_db_tests(root).sort();
	const shared: string[] = [];
	let postgres_only = false;
	let pglet_gap = false;
	const refused: string[] = [];
	for (const abs of all) {
		const rel = abs.slice(FUZ_APP_DIR.length + 1); // relative to fuz_app cwd
		const verdict = classify_db_test(readFileSync(abs, 'utf8'));
		if (verdict.kind === 'shared') {
			shared.push(rel);
			if (verdict.postgres_only) postgres_only = true;
			if (verdict.pglet_gap) pglet_gap = true;
		} else if (verdict.kind === 'refused') {
			refused.push(`  ${rel}\n${verdict.offenses.map((o) => `    ${o}`).join('\n')}`);
		}
	}
	if (refused.length) {
		console.error(
			`error: fuz_app file(s) the shared-set discovery refuses — each would make the legs run` +
				` different tests, or its fixture import cannot be read:\n` +
				refused.join('\n') +
				`\n  ${REFUSAL_HINT}`,
		);
		process.exit(1);
	}
	return {files: shared, postgres_only, pglet_gap};
};

// Discovered now, ahead of the artifact checks and every leg, so a refusal costs nothing.
const discovery = discover_shared_files();
const shared_files = discovery.files;
/**
 * Every leg's `--tags-filter`, beside its `-t`: the Postgres-only suites a shared file binds
 * through the helper are named `(pg)` too, and only their tag tells them apart; a
 * `pglet-gap` test skips itself on the pglet legs alone, so every leg drops it. Each tag is
 * named only when discovery found a shared file using it — an older fuz_app declares
 * neither, and vitest throws on a filter naming an undeclared tag.
 */
const TAGS_FILTER = leg_tags_filter(discovery);
const TAGS_FILTER_ARGS = TAGS_FILTER === null ? [] : ['--tags-filter', TAGS_FILTER];

// --- legs -----------------------------------------------------------------
interface Leg {
	/** display + JSON key */
	name: string;
	/** L1 in-process, or L2 out-of-process (never compared across the line). */
	tier: 'L1' | 'L2';
	/** the `(driver)` describe suffix vitest filters on. */
	driver: string;
	/** leg-specific env layered onto the minimal base. */
	env: Record<string, string>;
	skip?: string;
}

// Create the database the URL names when it is missing, once, before any pass. fuz_app only
// connects through it (each suite creates and drops a database of its own — see the module
// doc), so this bench never drops or empties it, and the URL may name `postgres` or any database
// you keep. It runs outside the timed window.
const ensure_pg_database = async (): Promise<void> => {
	if (!PG_URL) return;
	const dbname = decodeURIComponent(new URL(PG_URL).pathname.slice(1));
	if (!dbname) return; // no name: libpq's default, the role's own — not this bench's to create
	const admin = new URL(PG_URL);
	admin.pathname = '/postgres';
	const psql = (sql: string) =>
		run_child('psql', [admin.toString(), '-v', 'ON_ERROR_STOP=1', '-Atc', sql], {
			env: {PATH: ENV.PATH, HOME: ENV.HOME, ...ENV.PG},
		});
	const found = await psql(
		`SELECT 1 FROM pg_database WHERE datname = '${dbname.replaceAll("'", "''")}'`,
	);
	const missing = found.code === 0 && found.stdout.trim() === '';
	const created = missing
		? await psql(`CREATE DATABASE "${dbname.replaceAll('"', '""')}"`)
		: found;
	if (created.code !== 0) {
		console.error(`error: pg-leg database check failed: ${created.stderr}`);
		process.exit(1);
	}
};

const legs: Leg[] = [
	{name: 'pglite', tier: 'L1', driver: 'pglite', env: {}},
	{name: 'pglet-wasm', tier: 'L1', driver: 'pglet-wasm', env: {}},
	{name: 'pglet-server', tier: 'L2', driver: 'pglet-server', env: {PGLET_SERVER_BIN: SERVER_BIN}},
	{
		name: 'pg',
		tier: 'L2',
		driver: 'pg',
		env: PG_URL
			? {
					...ENV.PG,
					...(ENV.USER === undefined ? {} : {USER: ENV.USER}),
					FUZ_TEST_POSTGRES_URL: PG_URL,
				}
			: {},
		skip: PG_URL ? undefined : 'PGLET_EXITPROOF_PG_URL not set',
	},
];

// Optional leg filter, comma-separated (`PGLET_EXITPROOF_LEGS=pglite,pglet-wasm,pg`): a run of
// only the legs a change touches. An unknown name is a hard error rather than a silent no-op,
// so a typo cannot quietly measure a different set than the one asked for.
const LEGS_FILTER = ENV.PGLET_EXITPROOF_LEGS;
if (LEGS_FILTER) {
	const wanted = new Set(
		LEGS_FILTER.split(',')
			.map((n) => n.trim())
			.filter(Boolean),
	);
	const unknown = [...wanted].filter((n) => !legs.some((l) => l.name === n));
	if (unknown.length) {
		console.error(
			`error: PGLET_EXITPROOF_LEGS names unknown leg(s): ${unknown.join(', ')}` +
				`\n  known legs: ${legs.map((l) => l.name).join(', ')}`,
		);
		process.exit(1);
	}
	for (const leg of legs) if (!wanted.has(leg.name)) leg.skip = 'not in PGLET_EXITPROOF_LEGS';
}
const runs_leg = (name: string): boolean => legs.some((l) => l.name === name && !l.skip);
if (runs_leg('pglet-server')) {
	require_path(SERVER_BIN, 'run `npm run matrix:artifacts` to build the release server');
}
if (runs_leg('pglet-wasm')) {
	require_path(`${WASM_PKG}/pglet_wasm_bg.wasm`, 'run `npm run build:npm` to build the adapter pkg');
	// The wasm leg loads the npm adapter (`pkg-npm`), never the raw wasm-pack `pkg` —
	// so `npm run build:npm` is what freshens it. `bench:exit-proof` chains that one
	// for exactly this reason; running this file directly measures whatever `pkg-npm`
	// happens to hold, which can be an older engine than the server binary beside it.
	require_path(`${WASM_PKG}/index.js`, 'run `npm run build:npm` — the wasm leg needs the npm adapter, not the raw wasm-pack pkg');
	// fuz_app resolves `@fuzdev/pglet-wasm` from its own install; an `npm install` there puts
	// the published package back over a link, and the leg would then measure that instead.
	const link_hint =
		`link this build into fuz_app:\n  rm -rf ${FUZ_APP_DIR}/node_modules/@fuzdev/pglet-wasm && ` +
		`ln -s ${WASM_PKG} ${FUZ_APP_DIR}/node_modules/@fuzdev/pglet-wasm`;
	const installed =
		resolve_package_dir(FUZ_APP_DIR, PGLET_WASM) ??
		fail(`no ${PGLET_WASM} resolves from ${FUZ_APP_DIR} — ${link_hint}`);
	if (realpathSync(installed) !== realpathSync(WASM_PKG)) {
		fail(`${FUZ_APP_DIR}'s ${PGLET_WASM} is ${realpathSync(installed)}, not this build — ${link_hint}`);
	}
}

// --- engine provenance ----------------------------------------------------
// What each leg ran, recorded under `engines`: the pglite leg runs fuz_app's own pglite —
// resolved from the fuz_app checkout as its suite's `@electric-sql/pglite` import is, a
// different install from `benches/`' — so the exit-proof multiples' pglite version is read
// there, never assumed to be the one the size comparison weighs and the head-to-head cold
// inits run. Read before the run, so an unresolvable one refuses now rather than after it;
// `null` for a leg not run.
const engine_version = (dir: string): string => {
	try {
		return package_version(dir);
	} catch (e) {
		return fail(e instanceof Error ? e.message : String(e));
	}
};
const FUZ_APP_PGLITE = runs_leg('pglite') ? resolve_package_dir(FUZ_APP_DIR, PGLITE) : null;
if (runs_leg('pglite') && FUZ_APP_PGLITE === null) {
	fail(`no ${PGLITE} resolves from ${FUZ_APP_DIR} — install fuz_app's dependencies`);
}
/** The pglite the pglite leg loads: fuz_app's install. */
const PGLITE_VERSION = FUZ_APP_PGLITE === null ? null : engine_version(FUZ_APP_PGLITE);
/** The npm package the pglet-wasm leg loads: this build, linked into fuz_app. */
const PGLET_WASM_VERSION = runs_leg('pglet-wasm') ? engine_version(WASM_PKG) : null;
/** The fuz_app checkout every leg runs, `-dirty` by `git_commit`'s rule for another checkout. */
const FUZ_APP_COMMIT = git_commit(FUZ_APP_DIR);

// --- one vitest run -------------------------------------------------------
interface RunResult {
	/** The run's wall time, vitest's Duration line. */
	total_ms: number;
	/**
	 * The engine bucket: the sum of the test files' run times, each file's hooks included
	 * (`lib/vitest_file_times.mjs`); `NaN` when the run wrote no report.
	 */
	tests_ms: number;
	passed: number;
	failed: number;
	files: number;
	/** vitest's exit status; non-zero fails the leg. */
	exit_code: number;
}

const ANSI = /\x1b\[[0-9;]*m/g;
/** Parse a vitest duration token like `65.15s` / `402ms` into ms. */
const dur_ms = (raw: string): number => {
	const m = /([\d.]+)\s*(ms|s)/.exec(raw);
	if (!m) return NaN;
	return m[2] === 's' ? Number(m[1]) * 1000 : Number(m[1]);
};

/** `tests_ms` from the file-times report's JSON; `NaN` when it is missing or unreadable. */
const read_tests_ms = (report_json: string | null): number => {
	if (report_json == null) return NaN;
	try {
		const tests_ms = (JSON.parse(report_json) as {tests_ms: unknown}).tests_ms;
		return typeof tests_ms === 'number' ? tests_ms : NaN;
	} catch {
		return NaN;
	}
};

const parse_summary = (out: string, report_json: string | null): Omit<RunResult, 'exit_code'> => {
	const text = out.replace(ANSI, '');
	const grab = (re: RegExp): string => re.exec(text)?.[1] ?? '';
	// Only the Duration line's total is read from the summary. Its bucket list is not: vitest 5
	// (fuz_app's) prints `Duration  4.87s (tests 49%, transform 36%, …)`, percentages of the summed
	// phases, which run in parallel workers — not a share of the wall time and not convertible to
	// one. The engine bucket comes from the file-times reporter, whatever the version.
	return {
		total_ms: dur_ms(/Duration\s+([\d.]+\s*(?:ms|s))/.exec(text)?.[1] ?? ''),
		tests_ms: read_tests_ms(report_json),
		passed: Number(grab(/Tests\s+(\d+)\s+passed/) || 0),
		failed: Number(grab(/Tests\s+.*?(\d+)\s+failed/) || 0),
		files: Number(grab(/Test Files\s+(\d+)\s+passed/) || 0),
	};
};

/** The reporter that writes each run's engine bucket (`lib/vitest_file_times.mjs`). */
const FILE_TIMES_REPORTER = fileURLToPath(new URL('./lib/vitest_file_times.mjs', import.meta.url));

/** A finished child: its exit code (`-1` for a signal) and its captured streams. */
interface ChildResult {
	code: number;
	stdout: string;
	stderr: string;
}

/**
 * Runs `program` with exactly `env`, in `cwd` when given, capturing its stdout (unless
 * `'ignore'`) and stderr.
 */
const run_child = (
	program: string,
	args: string[],
	options: {env: Record<string, string>; cwd?: string; stdout?: 'pipe' | 'ignore'},
): Promise<ChildResult> =>
	new Promise((resolve, reject) => {
		const child = spawn(program, args, {
			cwd: options.cwd,
			env: options.env,
			stdio: ['ignore', options.stdout ?? 'pipe', 'pipe'],
		});
		const stdout: Buffer[] = [];
		const stderr: Buffer[] = [];
		child.stdout?.on('data', (chunk: Buffer) => stdout.push(chunk));
		child.stderr?.on('data', (chunk: Buffer) => stderr.push(chunk));
		child.once('error', reject);
		child.once('close', (code) =>
			resolve({
				code: code ?? -1,
				stdout: Buffer.concat(stdout).toString('utf8'),
				stderr: Buffer.concat(stderr).toString('utf8'),
			}),
		);
	});

const run_leg_once = async (leg: Leg, files: string[]): Promise<{r: RunResult; out: string}> => {
	// A minimal env: PATH and HOME (the validated `env -i PATH HOME`) + the leg's vars, so a
	// pglet var never leaks into the pglite leg.
	const base: Record<string, string> = {PATH: ENV.PATH, HOME: ENV.HOME};
	// The file-times reporter, beside the dot reporter, writes the engine bucket here — outside
	// the fuz_app checkout, removed after.
	const report_dir = mkdtempSync(join(tmpdir(), 'pglet_exit_proof_'));
	const report_path = join(report_dir, 'file_times.json');
	const {code, stdout, stderr} = await run_child(
		'npx',
		[
			'vitest',
			'run',
			'--project',
			'db',
			'--reporter=dot',
			`--reporter=${FILE_TIMES_REPORTER}`,
			// A failing leg isn't comparable anyway; `--bail=1` aborts it on the first
			// failure (fast) instead of grinding through per-test timeouts. Green legs
			// have zero failures, so bail never fires — timing is unaffected.
			'--bail=1',
			...files,
			'-t',
			`\\(${leg.driver}\\)`,
			...TAGS_FILTER_ARGS,
		],
		{cwd: FUZ_APP_DIR, env: {...base, ...leg.env, PGLET_EXITPROOF_FILE_TIMES: report_path}},
	);
	const out = stdout + stderr;
	let report_json: string | null = null;
	try {
		report_json = readFileSync(report_path, 'utf8');
	} catch {
		// no report: `tests_ms` is `NaN`, and the leg fails below
	}
	rmSync(report_dir, {recursive: true, force: true});
	return {r: {...parse_summary(out, report_json || null), exit_code: code}, out};
};

// --- measure --------------------------------------------------------------
interface Summary {
	name: string;
	tier: 'L1' | 'L2';
	passed: number;
	failed: number;
	files: number;
	leg_failed: boolean;
	total: Stat;
	tests: Stat;
}
interface Stat {
	p50: number;
	p95: number;
	mean: number;
	min: number;
	max: number;
	cv: number;
}

const summarize = (xs: number[]): Stat => {
	if (xs.length === 0) return {p50: NaN, p95: NaN, mean: NaN, min: NaN, max: NaN, cv: NaN};
	const mean = stats_mean(xs);
	const {min, max} = stats_min_max(xs);
	return {
		p50: stats_median(xs),
		p95: stats_percentile(xs, 0.95),
		mean,
		min,
		max,
		cv: stats_cv(mean, stats_std_dev(xs, mean)),
	};
};

const active_legs = legs.filter((l) => !l.skip);
const skipped_legs = legs.filter((l) => l.skip);

console.log(`\npglet exit proof — fuz_app \`db\` suite wall-time, pglet (both legs) vs pglite`);
console.log(
	`\nshared files (all four legs bind these): ${shared_files.length}` +
		(TAGS_FILTER === null ? '' : `  ·  --tags-filter '${TAGS_FILTER}'`) +
		`  ·  reps=${REPS} (+${WARMUP} warmup)  ·  legs: ${active_legs.map((l) => l.name).join(', ')}` +
		(skipped_legs.length ? `  ·  skipped: ${skipped_legs.map((l) => `${l.name} (${l.skip})`).join(', ')}` : ''),
);
console.log(`server=${SERVER_BIN}\nwasm=${WASM_PKG}\nfuz_app=${FUZ_APP_DIR}`);
console.log(
	`engines: pglite ${PGLITE_VERSION ?? '—'} (fuz_app's)  ·  pglet-wasm ${PGLET_WASM_VERSION ?? '—'}` +
		`  ·  fuz_app ${FUZ_APP_COMMIT}\n`,
);

// rep-major, leg-minor: interleave so drift hits every leg evenly.
const log_err = (s: string): void => void process.stderr.write(s);
interface LegState {
	total: number[];
	tests: number[];
	last: RunResult | null;
	failed: boolean;
}
const samples: Record<string, LegState> = {};
for (const leg of active_legs) samples[leg.name] = {total: [], tests: [], last: null, failed: false};
if (active_legs.some((l) => l.name === 'pg')) await ensure_pg_database();

for (let rep = 0; rep < WARMUP + REPS; rep++) {
	const phase = rep < WARMUP ? `warmup ${rep + 1}/${WARMUP}` : `rep ${rep - WARMUP + 1}/${REPS}`;
	for (const leg of active_legs) {
		const st = samples[leg.name];
		if (st.failed) {
			log_err(`  [${phase}] ${leg.name} … skipped (leg failed earlier)\n`);
			continue;
		}
		log_err(`  [${phase}] ${leg.name} … `);
		const {r, out} = await run_leg_once(leg, shared_files);
		// A leg with any failure (or zero passes) isn't comparable — mark it and
		// stop repeating it (saves grinding a broken leg through every rep). Nor is a run
		// whose engine bucket could not be read: no other number stands in for it.
		const no_bucket = !Number.isFinite(r.tests_ms);
		const bad = r.failed > 0 || r.passed === 0 || no_bucket || r.exit_code !== 0;
		log_err(
			`${(r.total_ms / 1000).toFixed(2)}s total / ${(r.tests_ms / 1000).toFixed(2)}s tests` +
				` (${r.passed} passed${r.failed ? `, ${r.failed} FAILED` : ''})` +
				(no_bucket ? '  ⚠ no file-times report — the tests bucket was not measured' : '') +
				(r.exit_code !== 0 ? `  ⚠ vitest exited ${r.exit_code}` : '') +
				`${bad ? '  ⚠ leg failed — skipping remaining reps' : ''}\n`,
		);
		st.last = r;
		if (bad) {
			st.failed = true;
			// The parsed counters can't say *what* failed — surface the run's own
			// tail so a failed leg is diagnosable without re-running it.
			const tail = out.replace(ANSI, '').trimEnd().split('\n').slice(-30).join('\n');
			log_err(`  ── ${leg.name} failure output (tail) ──\n${tail}\n  ── end ${leg.name} tail ──\n`);
			continue;
		}
		if (rep >= WARMUP) {
			st.total.push(r.total_ms);
			st.tests.push(r.tests_ms);
		}
	}
}

const summaries: Summary[] = active_legs.map((leg) => {
	const s = samples[leg.name];
	return {
		name: leg.name,
		tier: leg.tier,
		passed: s.last?.passed ?? 0,
		failed: s.last?.failed ?? 0,
		files: s.last?.files ?? 0,
		leg_failed: s.failed || s.total.length === 0,
		total: summarize(s.total),
		tests: summarize(s.tests),
	};
});

// --- report ---------------------------------------------------------------
const s2 = (n: number): string => (Number.isFinite(n) ? (n / 1000).toFixed(2) : '—');
const pad = (s: string, n: number): string => s.padEnd(n);
const padl = (s: string, n: number): string => s.padStart(n);

// Fairness sanity: every *green* leg must run the same passed-count.
const green = summaries.filter((r) => !r.leg_failed);
const counts = new Set(green.map((r) => r.passed));
const any_failed = summaries.some((r) => r.leg_failed);
const pct = (r: Summary): string => (r.leg_failed || !Number.isFinite(r.tests.cv) ? '—' : (r.tests.cv * 100).toFixed(1) + '%');
console.log(`\nper-leg wall-time  (seconds; p50 of ${REPS} reps)`);
console.log(
	`${pad('leg', 14)}${pad('tier', 6)}${padl('total p50', 11)}${padl('tests p50', 11)}${padl('tests cv', 10)}${padl('passed', 9)}`,
);
console.log('-'.repeat(71));
for (const r of summaries) {
	console.log(
		`${pad(r.name, 14)}${pad(r.tier, 6)}${padl(s2(r.total.p50), 11)}${padl(s2(r.tests.p50), 11)}` +
			`${padl(pct(r), 10)}${padl(String(r.passed) + (r.failed ? `/${r.failed}✗` : ''), 9)}`,
	);
}

// The figures the README quotes, computed once and both printed and recorded — never a
// second, separately-divided set. A ratio over a leg that failed or was not run, or over two
// legs that passed different test counts, is `null` with its reason.
const ratios = exit_proof_ratios(summaries);
console.log(`\nratios  (× ; numerator p50 / denominator p50 — >1 = the denominator is faster)`);
console.log(`${pad('key', 31)}${pad('bucket', 8)}${padl('×', 7)}  pair`);
console.log('-'.repeat(86));
for (const [key, ratio] of Object.entries(ratios)) {
	const pair = `${ratio.numerator} / ${ratio.denominator}`;
	const value =
		ratio.value === null
			? `${padl('n/a', 7)}  ${pair} — ${ratio.null_reason}`
			: `${padl(ratio.value.toFixed(3), 7)}  ${pair}`;
	const note = ratio.crosses_tiers ? ' — crosses tiers: in-process vs over TCP, quote it labelled' : '';
	console.log(`${pad(key, 31)}${pad(ratio.bucket, 8)}${value}${note}`);
}

console.log(
	`\ncomponent split (p50, one leg): total = transform + import + tests(+env). The` +
		`\n  \`tests\` bucket is engine work (beforeAll migrations + per-test TRUNCATE +` +
		`\n  query bodies + one amortized engine boot over ${shared_files.length} files); transform+import` +
		`\n  (~${s2(summaries[0]?.total.p50 - summaries[0]?.tests.p50)}s) is fixed vitest overhead shared by every leg.`,
);
console.log(
	`\nNOTE: fuz_app shares one engine instance across the whole \`db\` run (isolate:false,` +
		`\n  fileParallelism:false), so each engine's cold boot is paid once and amortized —` +
		`\n  the per-file spin-up win pglet holds decisively (wasm_compare cold-init roughly 85–115×` +
		`\n  vs pglite, a one-shot sample that swings run to run, runtime-dependent — see` +
		`\n  wasm_compare_results.json) shows here only as its ~1/${shared_files.length} share.` +
		`\n  This suite measures steady-state throughput on a real consumer, the` +
		`\n  complement to wasm_compare's cold-start number.`,
);
if (counts.size > 1) {
	console.log(
		`\n⚠ FAIRNESS: green legs ran different passed-counts (${green.map((r) => `${r.name}:${r.passed}`).join(', ')})` +
			` — the comparison is only valid on an identical test set, so each ratio over two of them is` +
			` recorded null and this run is FATAL (exit 1 below).` +
			`\n  Two causes: a leg running extra tests is a single-driver suite discovery did not catch` +
			`\n  reaching the shared set (see \`lib/exit_proof_discovery.ts\`); a leg running fewer is a` +
			`\n  test that skips itself at runtime on that leg (a \`ctx.skip\` on a pglet check) without` +
			`\n  fuz_app's \`pglet-gap\` tag, or with it where discovery didn't see the import, which` +
			`\n  every leg would drop. Fix that rather than the ratio.`,
	);
}
if (any_failed) {
	console.log(
		`\n⚠ FAILURES: ${summaries.filter((r) => r.leg_failed).map((r) => r.name).join(', ')} could not complete the shared suite` +
			` (see passed/✗ above) — no comparable wall-time for that leg, so this run is FATAL (exit 1 below).` +
			`\n  The recorded JSON still holds whatever the other legs measured; a green L1 pair (pglite, pglet-wasm)` +
			`\n  stands on its own if that is all you needed.`,
	);
}

// --- results JSON ---------------------------------------------------------
const update = process.argv.includes('--update');
if (update) {
	const doc = {
		schema: 'exit_proof',
		note:
			'fuz_app `db` suite wall-time per engine leg, isolated by testNamePattern over the ' +
			'shared four-leg files. L1 (pglite, pglet-wasm) in-process; L2 (pglet-server, pg) ' +
			'out-of-process — never compared across the line but by a `ratios` entry marked ' +
			'`crosses_tiers`, which is quoted only labelled as in-process vs over TCP. `ratios` holds ' +
			'the figures the README quotes, each a numerator leg p50 over a denominator leg p50 in one ' +
			'bucket, `null` with a `null_reason` where either leg failed or was not run or the two ' +
			'passed different test counts. `engines` records what the legs ran: `pglite` is the ' +
			"pglite fuz_app's install resolves (not benches/'), `pglet_wasm` the npm package's " +
			'version, `fuz_app` the checkout\'s commit. Ratios are the durable signal; ' +
			'absolute seconds flap with the box. Engine boot is amortized over the file set (see ' +
			'wasm_compare_results.json for the cold-start number).',
		timestamp: new Date().toISOString(),
		git_commit: git_commit(),
		reps: REPS,
		warmup: WARMUP,
		shared_files: shared_files.length,
		results: summaries,
		ratios,
		engines: {
			pglite: PGLITE_VERSION,
			pglet_wasm: PGLET_WASM_VERSION,
			fuz_app: FUZ_APP_COMMIT,
		},
	};
	await write_json(new URL('./exit_proof_results.json', import.meta.url), doc);
	console.error(`\nwrote benches/exit_proof_results.json`);
} else {
	console.error(`\n(results not written — pass --update to refresh exit_proof_results.json)`);
}

// Fatal *after* the write: the counts are recorded in the JSON either way, and a
// 25-minute run should not have to be repeated to see what it measured. A leg that
// was asked for and could not complete is fatal too — a run whose whole purpose is
// one leg's number should not exit 0 without it, which is how the pg leg stayed
// broken across several sessions.
const fatal: string[] = [];
if (counts.size > 1) {
	fatal.push(
		`green legs ran different passed-counts (${green.map((r) => `${r.name}:${r.passed}`).join(', ')})` +
			` — the ratios over two of them are recorded null`,
	);
}
const failed_legs = summaries.filter((r) => r.leg_failed).map((r) => r.name);
if (failed_legs.length) fatal.push(`leg(s) failed to complete: ${failed_legs.join(', ')}`);
if (fatal.length) {
	console.error(`\nerror: ${fatal.join('\n       ')}`);
	// the exit code alone, not `process.exit`, which can cut short a piped stdout still
	// holding the tables above
	process.exitCode = 1;
}
