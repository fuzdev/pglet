/**
 * The exit-proof bench's classification of one fuz_app `*.db.test.ts` file: shared by all
 * four legs, single-driver (excluded), or refused. Pure (text in, verdict out), apart from
 * `exit_proof.ts`'s walk over fuz_app's tree, so the rules can be exercised on written
 * file texts (`src/test/exit_proof_discovery.test.ts`).
 *
 * A `*.db.test.ts` file exercises all four legs iff its suites are bound to the four-leg
 * factory set: it imports the four-leg `describe_db` (or `db_factories`) from a fixture
 * module — `db_fixture.ts` or a sibling built by `create_db_fixture.ts`
 * (`cell_db_fixture.ts`, `fact_db_fixture.ts`). Discovered, not hardcoded, so it tracks
 * fuz_app as suites are added.
 *
 * Matching the *module name* alone is not enough. A file that imports only a single
 * factory or the Postgres-only helper from a fixture module (`default_db_factory`,
 * `create_describe_postgres_only`) is single-driver and excluded: the pg-only suites need
 * connection-level concurrency pglite cannot give, and admitting one would add tests to the
 * pg leg alone.
 *
 * A four-leg file may also bind Postgres-only suites, but only through the fixture's
 * `create_describe_postgres_only` (`POSTGRES_ONLY_HELPER`), recognized by its import as
 * `db_factories` is: its suites are named `<name> (pg)` and tagged `postgres-only`, so
 * every leg passes `--tags-filter '!postgres-only'` beside its `-t` and the pg leg runs
 * the file's four-leg suites alone. Such a file is admitted with `postgres_only` set, and
 * the bench passes the filter only when some shared file has it: an older fuz_app, which
 * declares no such tag, would make vitest throw on the filter, and the helper ships with
 * the tag's declaration.
 *
 * A test that skips itself at runtime on pglet (`ctx.skip` after a `SELECT version()`
 * check) passes on the other legs and is skipped on the pglet ones, so the legs would run
 * different sets. fuz_app tags such a test `pglet-gap` (`PGLET_GAP_TAG`, imported from its
 * `db_tags.ts`), and a shared file importing that name is admitted with `pglet_gap` set;
 * every leg then drops the tag too. `leg_tags_filter` joins the negations for the tags the
 * shared files use, so each is named only when the checkout declares it.
 *
 * Any other single-driver binding in a four-leg file is refused — "shared" is a claim
 * about the tree, not about one run's legs. `create_describe_db` names each suite
 * `<name> (<factory.name>)`, so a single factory passed to it yields suites only that
 * driver's leg's `-t '\(<driver>\)'` selects — a `pg_factory` grows the pg leg,
 * `default_db_factory` (named `pglet-wasm`, as no leg here installs another default) or a
 * local `create_default_db_factory(…)` the pglet-wasm leg — and the legs no longer run
 * the same work. Excluding the file would drop its four-leg suites from every leg, and
 * admitting it is unfair, so the fix is fuz_app's: the Postgres-only suite goes through
 * the helper, and any other single-driver suite in its own file.
 *
 * The check is an allow-list over every *mention* of `create_describe_db` in a four-leg
 * file, comments and strings read as code: a mention is allowed only as a specifier
 * inside a braced `import` (not renamed away — `create_describe_db as …` is refused), or
 * as a call whose first argument is exactly the imported `db_factories`' local name.
 * Anything else is refused, naming the line — a mention in a comment, a type argument, an
 * aliased import, a value reference or one passed in an argument list, a factory set it
 * cannot see through (a local alias of `db_factories`, a `.filter(…)` of it) — loudly
 * rather than guessed at; a comment mention is a trivial rewording. A fixture-module
 * import this read cannot parse (a namespace import, a `}` inside the braces) beside a
 * four-leg name is refused too, so a four-leg file is never silently dropped as
 * single-driver. A single factory that never reaches `create_describe_db` (a `.create()`
 * inside a plain `describe`) names no `(<driver>)` suite, so no leg selects it and it is
 * not refused. The bench's `⚠ FAIRNESS` check is the backstop for what a static read of
 * one file cannot see — a `create_describe_db` reached through a helper module, a
 * hand-written `(<driver>)` name, a `postgres-only` suite tagged some other way, a
 * runtime skip on one leg without the `pglet-gap` tag.
 *
 * @module
 */

/** The fixture's Postgres-only `describe_db` builder, recognized by its import. */
export const POSTGRES_ONLY_HELPER = 'create_describe_postgres_only';

/** The vitest tag the helper's suites carry; every leg drops it when any file uses one. */
export const POSTGRES_ONLY_TAG = 'postgres-only';

/** fuz_app's name for the `pglet-gap` tag, recognized by its import from `db_tags.ts`. */
export const PGLET_GAP_TAG_NAME = 'PGLET_GAP_TAG';

/** The vitest tag on a test that skips itself on pglet; every leg drops it when any file uses one. */
export const PGLET_GAP_TAG = 'pglet-gap';

/** A braced import from fuz_app's tag module; group 1 holds the specifiers. */
const TAGS_IMPORT = /import\s*\{([^}]*)\}\s*from\s*['"][^'"]*db_tags\.ts['"]/g;

const FIXTURE_IMPORT = /import\s*\{([^}]*)\}\s*from\s*['"]([^'"]*db_fixture\.ts)['"]/g;
/** A fixture module named anywhere, parsed by `FIXTURE_IMPORT` or not. */
const FIXTURE_MODULE = /db_fixture\.ts['"]/g;
/** Any module's braced import — where a `create_describe_db` specifier may stand. */
const BRACED_IMPORT = /import\s*\{[^}]*\}\s*from\s*['"][^'"]*['"]/g;
/** The four-leg bindings; a named single factory or the Postgres-only helper is not one. */
const FOUR_LEG_BINDINGS = ['describe_db', 'db_factories'];
const FOUR_LEG_NAME = /\b(?:describe_db|db_factories)\b/;
/**
 * Every mention of `create_describe_db`; group 1 is set where it stands as a specifier
 * (`,`/`}` follows) or a call with a bare identifier first argument, group 2 is that
 * argument.
 */
const DESCRIBE_DB_MENTION = /\bcreate_describe_db\b(\s*[,}]|\s*\(\s*([\w$]+)\s*[,)])?/g;

interface FixtureImport {
	/** the exported name */
	name: string;
	/** the local binding (`name as local`) */
	local: string;
}

const parse_fixture_imports = (text: string): FixtureImport[] => {
	const out: FixtureImport[] = [];
	for (const m of text.matchAll(FIXTURE_IMPORT)) {
		for (const spec of (m[1] ?? '').split(',')) {
			const [name, local] = spec
				.trim()
				.replace(/^type\s+/, '')
				.split(/\s+as\s+/)
				.map((s) => s.trim());
			if (name) out.push({name, local: local ?? name});
		}
	}
	return out;
};

/** The `[start, end)` spans of every match of `pattern` (a global regex) in `text`. */
const match_spans = (text: string, pattern: RegExp): Array<[number, number]> =>
	Array.from(text.matchAll(pattern), (m): [number, number] => [m.index, m.index + m[0].length]);

const within = (spans: Array<[number, number]>, index: number): boolean =>
	spans.some(([start, end]) => index >= start && index < end);

export type DbTestVerdict =
	/**
	 * `postgres_only`: the file also binds suites through `POSTGRES_ONLY_HELPER`;
	 * `pglet_gap`: it imports `PGLET_GAP_TAG` (`PGLET_GAP_TAG_NAME`) from `db_tags.ts`, so some
	 * test carries the tag.
	 */
	| {kind: 'shared'; postgres_only: boolean; pglet_gap: boolean}
	| {kind: 'single_driver'}
	| {kind: 'refused'; offenses: string[]};

/**
 * Classifies one `*.db.test.ts` file's text: shared by all four legs, single-driver
 * (excluded), or refused — a four-leg name beside a fixture import this read cannot parse,
 * or four-leg bindings beside a `create_describe_db` mention the allow-list does not admit.
 */
export const classify_db_test = (text: string): DbTestVerdict => {
	const lines = text.split('\n');
	const at = (index: number): string => {
		const line = text.slice(0, index).split('\n').length;
		return `line ${line}: \`${(lines[line - 1] ?? '').trim()}\``;
	};
	const offenses: string[] = [];
	if (FOUR_LEG_NAME.test(text)) {
		const parsed = match_spans(text, FIXTURE_IMPORT);
		for (const m of text.matchAll(FIXTURE_MODULE)) {
			if (within(parsed, m.index)) continue;
			offenses.push(
				`${at(m.index)} — a fixture import this read cannot parse, beside a four-leg name`,
			);
		}
	}
	const imports = parse_fixture_imports(text);
	if (!imports.some((i) => FOUR_LEG_BINDINGS.includes(i.name))) {
		return offenses.length ? {kind: 'refused', offenses} : {kind: 'single_driver'};
	}
	const factories = imports.find((i) => i.name === 'db_factories')?.local;
	const braced_imports = match_spans(text, BRACED_IMPORT);
	for (const m of text.matchAll(DESCRIBE_DB_MENTION)) {
		if (m[1] !== undefined) {
			if (m[2] === undefined ? within(braced_imports, m.index) : m[2] === factories) continue;
		}
		offenses.push(
			`${at(m.index)} — a four-leg file binds its suites through \`describe_db\` /` +
				` \`db_factories\`, and its Postgres-only ones through \`${POSTGRES_ONLY_HELPER}\`, only`,
		);
	}
	if (offenses.length) return {kind: 'refused', offenses};
	return {
		kind: 'shared',
		postgres_only: imports.some((i) => i.name === POSTGRES_ONLY_HELPER),
		pglet_gap: imports_tag_name(text, PGLET_GAP_TAG_NAME),
	};
};

/** Whether `text` imports `name` (aliased or not) from fuz_app's tag module. */
const imports_tag_name = (text: string, name: string): boolean => {
	for (const m of text.matchAll(TAGS_IMPORT)) {
		for (const spec of (m[1] ?? '').split(',')) {
			if (spec.trim().replace(/^type\s+/, '').split(/\s+as\s+/)[0]?.trim() === name) return true;
		}
	}
	return false;
};

/**
 * Every leg's `--tags-filter` value: the negation of each tag a shared file uses, joined
 * with `&&`, or `null` when none does — a filter naming a tag the checkout doesn't declare
 * makes vitest throw, so an older fuz_app gets none.
 */
export const leg_tags_filter = (uses: {postgres_only: boolean; pglet_gap: boolean}): string | null => {
	const negations = [
		...(uses.postgres_only ? [`!${POSTGRES_ONLY_TAG}`] : []),
		...(uses.pglet_gap ? [`!${PGLET_GAP_TAG}`] : []),
	];
	return negations.length ? negations.join(' && ') : null;
};

/** The hint printed under the refused files. */
export const REFUSAL_HINT =
	`hint: bind a Postgres-only suite through the fixture's \`${POSTGRES_ONLY_HELPER}\`` +
	` (an older fuz_app without it: split the suite into its own *.db.test.ts file), and` +
	` split any other single-driver suite into its own *.db.test.ts file; write a fixture` +
	` import as \`import {…} from '…db_fixture.ts'\``;
