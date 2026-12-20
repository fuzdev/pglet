import { assert, test } from 'vitest';

import {
	classify_db_test,
	leg_tags_filter,
	PGLET_GAP_TAG_NAME,
	POSTGRES_ONLY_HELPER
} from '../../benches/lib/exit_proof_discovery.ts';

const four_leg = `import { describe_db } from '../db_fixture.ts';\ndescribe_db('x', () => {});\n`;

test('a file binding only the four-leg describe_db is shared', () => {
	assert.deepEqual(classify_db_test(four_leg), {
		kind: 'shared',
		postgres_only: false,
		pglet_gap: false
	});
});

test('a create_describe_db over the imported db_factories is shared', () => {
	const text =
		`import { create_describe_db } from '#lib/testing/describe_db.ts';\n` +
		`import { db_factories as all } from '../db_fixture.ts';\n` +
		`const d = create_describe_db(all, []);\n`;
	assert.deepEqual(classify_db_test(text), {
		kind: 'shared',
		postgres_only: false,
		pglet_gap: false
	});
});

test('a four-leg file with Postgres-only suites through the helper is shared, flagged', () => {
	const text =
		`import { describe_db, ${POSTGRES_ONLY_HELPER} } from '../cell_db_fixture.ts';\n` +
		`describe_db('x', () => {});\n` +
		`const describe_pg = ${POSTGRES_ONLY_HELPER}([]);\n`;
	assert.deepEqual(classify_db_test(text), {
		kind: 'shared',
		postgres_only: true,
		pglet_gap: false
	});
});

test('a file binding only the helper or a single factory is single-driver', () => {
	for (const name of [POSTGRES_ONLY_HELPER, 'pg_factory', 'default_db_factory']) {
		assert.deepEqual(
			classify_db_test(`import { ${name} } from '../db_fixture.ts';\n`),
			{ kind: 'single_driver' },
			name
		);
	}
});

test('a four-leg file with any other single-driver binding is refused, naming the helper', () => {
	for (const binding of [
		'create_describe_db(pg_factory, [])',
		'create_describe_db(default_db_factory, [])',
		'create_describe_db(db_factories.filter(Boolean), [])'
	]) {
		const text =
			`import { create_describe_db } from '#lib/testing/describe_db.ts';\n` +
			`import { describe_db, db_factories, pg_factory, default_db_factory } from '../db_fixture.ts';\n` +
			`const d = ${binding};\n`;
		const verdict = classify_db_test(text);
		assert.strictEqual(verdict.kind, 'refused', binding);
		if (verdict.kind !== 'refused') continue;
		assert.strictEqual(verdict.offenses.length, 1, binding);
		assert.include(verdict.offenses[0], 'line 3', binding);
		assert.include(verdict.offenses[0], POSTGRES_ONLY_HELPER, binding);
	}
});

test('an unparsable fixture import beside a four-leg name is refused', () => {
	const text = `import * as fixture from '../db_fixture.ts';\nfixture.describe_db('x', () => {});\n`;
	const verdict = classify_db_test(text);
	assert.strictEqual(verdict.kind, 'refused');
});

test('the helper imported under an alias still flags postgres_only', () => {
	const text =
		`import { describe_db, ${POSTGRES_ONLY_HELPER} as describe_pg_only } from '../db_fixture.ts';\n` +
		`describe_db('x', () => {});\n` +
		`const describe_pg = describe_pg_only([]);\n`;
	assert.deepEqual(classify_db_test(text), {
		kind: 'shared',
		postgres_only: true,
		pglet_gap: false
	});
});

test('the helper beside a create_describe_db over pg_factory is refused', () => {
	const text =
		`import { create_describe_db } from '#lib/testing/describe_db.ts';\n` +
		`import { describe_db, pg_factory, ${POSTGRES_ONLY_HELPER} } from '../db_fixture.ts';\n` +
		`const describe_pg = ${POSTGRES_ONLY_HELPER}([]);\n` +
		`const describe_pg_too = create_describe_db(pg_factory, []);\n`;
	const verdict = classify_db_test(text);
	assert.strictEqual(verdict.kind, 'refused');
	if (verdict.kind !== 'refused') return;
	assert.strictEqual(verdict.offenses.length, 1);
	assert.include(verdict.offenses[0], 'line 4');
});

test('an aliased create_describe_db import is refused', () => {
	const text =
		`import { create_describe_db as x } from '#lib/testing/describe_db.ts';\n` +
		`import { describe_db, db_factories } from '../db_fixture.ts';\n` +
		`const d = x(db_factories, []);\n`;
	const verdict = classify_db_test(text);
	assert.strictEqual(verdict.kind, 'refused');
	if (verdict.kind !== 'refused') return;
	assert.include(verdict.offenses[0], 'line 1');
});

test('a shared file importing the pglet-gap tag is flagged, aliased or not', () => {
	for (const specifier of [PGLET_GAP_TAG_NAME, `${PGLET_GAP_TAG_NAME} as gap`]) {
		const text = four_leg + `import { POSTGRES_ONLY_TAG, ${specifier} } from '../db_tags.ts';\n`;
		assert.deepEqual(
			classify_db_test(text),
			{ kind: 'shared', postgres_only: false, pglet_gap: true },
			specifier
		);
	}
	// another tag from the module, or the name from another module, is not the tag
	assert.deepEqual(
		classify_db_test(four_leg + `import { POSTGRES_ONLY_TAG } from '../db_tags.ts';\n`),
		{ kind: 'shared', postgres_only: false, pglet_gap: false }
	);
	assert.deepEqual(
		classify_db_test(four_leg + `import { ${PGLET_GAP_TAG_NAME} } from './elsewhere.ts';\n`),
		{ kind: 'shared', postgres_only: false, pglet_gap: false }
	);
});

test('a file with both the helper and the pglet-gap tag is flagged for both', () => {
	const text =
		`import { describe_db, ${POSTGRES_ONLY_HELPER} } from '../db_fixture.ts';\n` +
		`import { ${PGLET_GAP_TAG_NAME} } from '../db_tags.ts';\n`;
	assert.deepEqual(classify_db_test(text), {
		kind: 'shared',
		postgres_only: true,
		pglet_gap: true
	});
});

test('the leg filter names only the tags the shared files use', () => {
	assert.strictEqual(leg_tags_filter({ postgres_only: false, pglet_gap: false }), null);
	assert.strictEqual(leg_tags_filter({ postgres_only: true, pglet_gap: false }), '!postgres-only');
	assert.strictEqual(leg_tags_filter({ postgres_only: false, pglet_gap: true }), '!pglet-gap');
	assert.strictEqual(
		leg_tags_filter({ postgres_only: true, pglet_gap: true }),
		'!postgres-only && !pglet-gap'
	);
});
