import { test } from 'node:test';
import assert from 'node:assert/strict';
import { filterHistory } from '../src/historyFilters.ts';

const now = new Date(2026, 11, 29, 12);
const entries = [
  { recorded_at: new Date(2026, 11, 29, 10).toISOString(), text: 'Hello there' },
  { recorded_at: new Date(2026, 11, 23, 8).toISOString(), text: 'hello again' },
  { recorded_at: new Date(2026, 11, 22, 8).toISOString(), text: 'Older sample' },
  { recorded_at: new Date(2026, 11, 30, 8).toISOString(), text: 'Future sample' },
];

test('search is case insensitive, trims spaces, and combines with dates', () => {
  assert.deepEqual(filterHistory(entries, ' HELLO ', 'week', now), entries.slice(0, 2));
  assert.deepEqual(filterHistory(entries, 'hello', 'today', now), entries.slice(0, 1));
  assert.deepEqual(filterHistory(entries, 'missing', 'all', now), []);
});

test('seven days includes today and six previous calendar days', () => {
  assert.deepEqual(filterHistory(entries, '', 'week', now), entries.slice(0, 2));
  assert.equal(filterHistory(entries, '', 'all', now).length, 4);
});
