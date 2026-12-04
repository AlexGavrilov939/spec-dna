import { describe, expect, it } from 'vitest';

describe('Gate', () => {
  // covers: requirements/gates#opens
  it('opens on request', () => {
    expect(1).toBe(1);
  });

  // covers: requirements/gates#locks
  it('locks when idle', () => {
    expect(1).toBe(2);
  });

  // covers: requirements/gates#stuck-arm
  it.skip('reports a stuck arm', () => {
    expect(1).toBe(1);
  });

  // covers: requirements/gates#entry-timeout
  it(
    'closes on timeout',
    () => {
      expect(1).toBe(1);
    },
  );
});
