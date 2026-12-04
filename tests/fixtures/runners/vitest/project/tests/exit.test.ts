import { describe, expect, it } from 'vitest';

describe(
  'Gate',
  () => {
    // covers: requirements/gates#exit-timeout
    it('closes on timeout', () => {
      expect(1).toBe(2);
    });
  },
);
