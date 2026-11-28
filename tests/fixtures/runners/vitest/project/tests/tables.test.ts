import { describe, expect, it, test } from 'vitest';

describe.each(['north', 'south'])('lane %s', (lane) => {
  // covers: requirements/gates#lane-lamp
  it('lights the lamp', () => {
    expect(lane).toBe('north');
  });
});

describe('Counter', () => {
  describe('daily', () => {
    // covers: requirements/gates#count
    it.each([1, 2])('counts car %i', (car) => {
      expect(car).toBe(1);
    });

    // covers: requirements/gates#total
    test.each([{ cars: 1 }, { cars: 2 }])('totals $cars cars', ({ cars }) => {
      expect(cars).toBe(1);
    });
  });
});
