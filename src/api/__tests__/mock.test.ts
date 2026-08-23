import { describe, expect, it, beforeEach } from 'vitest';
import { mockInvoke } from '../mock';
import type { AppState } from '../../types';

describe('browser mock IPC', () => {
  beforeEach(async () => {
    await mockInvoke<AppState>('reset_to_seed');
  });

  it('provides seed data and persists todo mutations in memory', async () => {
    const initial = await mockInvoke<{ state: AppState; palettes: unknown[] }>('get_initial_data');
    const before = initial.state.categories[0].todo_items.length;

    const next = await mockInvoke<AppState>('add_todo', { text: 'Mock 新任务' });
    expect(next.categories[0].todo_items).toHaveLength(before + 1);
    expect(
      (await mockInvoke<{ state: AppState }>('get_initial_data')).state.categories[0].todo_items
    ).toHaveLength(before + 1);
    expect(initial.palettes).toHaveLength(7);
  });

  it('supports the private note setup, lock, and unlock flow', async () => {
    await mockInvoke<AppState>('set_active_category', { index: 3 });
    const setup = await mockInvoke<AppState>('set_secret_pin', { pin: '1234', text: '秘密内容' });
    expect(setup.categories[3].pin_is_set).toBe(true);
    expect(setup.categories[3].is_unlocked).toBe(true);

    const locked = await mockInvoke<AppState>('lock_secret');
    expect(locked.categories[3].is_unlocked).toBe(false);
    await expect(mockInvoke<string>('unlock_secret', { pin: '0000' })).rejects.toThrow(
      'PIN 不正确'
    );
    await expect(mockInvoke<string>('unlock_secret', { pin: '1234' })).resolves.toBe('秘密内容');
  });
});
